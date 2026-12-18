use super::{
    components::{bar, card},
    theme::Colors,
};
use crate::{
    app::App,
    models::*,
    monitor::volumes::drive,
    utils::{formatting::bytes, time::stamp},
};
use eframe::egui::*;
impl App {
    pub fn summary(&self, q: &Query) -> String {
        let start = q.selected.unwrap_or(q.start);
        let end = q.selected.map_or(q.end, |s| s + q.width);
        let mut s = format!(
            "WriteWatch {} | {} | {} – {}\nObserved logical writes: {}\n",
            if q.preview { "(sample data)" } else { "" },
            if q.drives.is_empty() {
                "All drives".into()
            } else {
                q.drives.join(", ")
            },
            stamp(start, "%F %T"),
            stamp(end, "%F %T"),
            bytes(self.report.ranked_total, self.cfg.unit)
        );
        for (name, w) in self.report.ranking() {
            s.push_str(&format!(
                "{}  {}  {:.1}%\n",
                name,
                bytes(w.bytes, self.cfg.unit),
                100. * share(w.bytes, self.report.ranked_total)
            ))
        }
        s
    }
    pub fn writers(&mut self, ui: &mut Ui, c: Colors, q: &Query) {
        card(ui, c, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Top writers");
                if let Some(t) = q.selected
                    && crate::ui::press(ui, |ui| {
                        ui.button(super::icons::with_label(
                            super::icons::CLOSE,
                            &stamp(t, "%b %d %T"),
                            false,
                        ))
                    })
                    .clicked()
                {
                    self.select(t)
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if crate::ui::press(ui, |ui| ui.button("Copy summary")).clicked() {
                        ui.ctx().copy_text(self.summary(q));
                        self.notice = "Summary copied".into()
                    }
                });
            });
            if self.report.writers.is_empty() {
                ui.colored_label(c.muted, "No writes recorded for this selection.");
            }
            if self.report.truncated {
                ui.label(
                    "File details limited to 4,096 paths per process. Totals include all paths.",
                );
            }
            for (name, w) in self.report.ranking().into_iter().take(self.cfg.limit) {
                let open = self.expanded.contains(name);
                let ratio = share(w.bytes, self.report.ranked_total);
                let width = ui.available_width();
                ui.horizontal(|ui| {
                    let response = crate::ui::press(ui, |ui| {
                        let response =
                            ui.add_sized([width * 0.36, 32.], Button::new("").frame(false));
                        response.widget_info(|| {
                            WidgetInfo::selected(WidgetType::SelectableLabel, true, open, name)
                        });
                        let r = response.rect;
                        let p = ui.painter_at(r);
                        if response.hovered() {
                            p.rect_filled(r, 8, c.selected);
                        }
                        let center = r.left_center() + vec2(10., 0.);
                        super::icons::paint(
                            &p,
                            center,
                            if open {
                                super::icons::DOWN
                            } else {
                                super::icons::RIGHT
                            },
                            16.,
                            c.muted,
                        );
                        let badge = center + vec2(24., 0.);
                        if !self.preview
                            && let Some(icon) = self.health.icons.get(name)
                        {
                            p.image(
                                icon.id(),
                                Rect::from_center_size(badge, Vec2::splat(23.)),
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                Color32::WHITE,
                            );
                        } else {
                            p.rect_filled(
                                Rect::from_center_size(badge, Vec2::splat(23.)),
                                6,
                                c.selected,
                            );
                            p.text(
                                badge,
                                Align2::CENTER_CENTER,
                                name.chars().next().unwrap_or('?').to_ascii_uppercase(),
                                FontId::proportional(13.),
                                c.accent,
                            );
                        }
                        p.text(
                            badge + vec2(20., 0.),
                            Align2::LEFT_CENTER,
                            name,
                            FontId::proportional(15.),
                            c.ink,
                        );
                        response
                    });
                    if response.on_hover_text(name).clicked() && !self.expanded.remove(name) {
                        self.expanded.insert(name.clone());
                    }
                    bar(ui, (width * 0.64 - 235.).max(40.), ratio, c);
                    ui.add_sized([66., 28.], Label::new(format!("{:.1}%", ratio * 100.)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(bytes(w.bytes, self.cfg.unit)).strong());
                    });
                });
                if open {
                    let mut files: Vec<_> = w.files.iter().collect();
                    files
                        .sort_by_key(|(p, v)| (std::cmp::Reverse(v.1), std::cmp::Reverse(v.0), *p));
                    crate::ui::vertical_scroll()
                        .id_salt(name)
                        .max_height(182.)
                        .show_rows(ui, 32., files.len(), |ui, range| {
                            for i in range {
                                let (path, (n, count)) = files[i];
                                ui.horizontal(|ui| {
                                    ui.add_space(16.);
                                    ui.colored_label(c.muted, drive(path));
                                    ui.add_sized(
                                        [(width - 365.).max(120.), 30.],
                                        Label::new(if path.is_empty() {
                                            "Path unavailable"
                                        } else {
                                            path
                                        })
                                        .truncate()
                                        .halign(Align::Min),
                                    )
                                    .on_hover_text(format!("{path}\n{count} writes"));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if crate::ui::press(ui, |ui| {
                                            ui.add_enabled(
                                                !self.preview && drive(path) != "Unknown",
                                                Button::new("Folder"),
                                            )
                                        })
                                        .clicked()
                                            && let Some(folder) =
                                                std::path::Path::new(path).parent()
                                            && let Err(e) =
                                                std::process::Command::new("explorer.exe")
                                                    .arg(folder)
                                                    .spawn()
                                        {
                                            self.notice = e.to_string()
                                        }
                                        if crate::ui::press(ui, |ui| {
                                            ui.add_enabled(!path.is_empty(), Button::new("Copy"))
                                        })
                                        .clicked()
                                        {
                                            ui.ctx().copy_text(path.clone())
                                        }
                                        ui.label(bytes(*n, self.cfg.unit));
                                    });
                                });
                            }
                        });
                }
            }
        });
    }
}
