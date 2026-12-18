use super::icons;
use super::theme::*;
use crate::app::{App, Page};
use eframe::egui::*;
impl App {
    pub fn sidebar(&mut self, ctx: &Context, c: Colors) {
        let rail = ctx.screen_rect().width() < 940.;
        SidePanel::left("navigation")
            .exact_width(if rail { 68. } else { 204. })
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(c.card).inner_margin(12))
            .show(ctx, |ui| {
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    ui.add_space(3.);
                    ui.image((self.logo.id(), Vec2::splat(36.)));
                    if !rail {
                        ui.label(RichText::new("WriteWatch").size(21.).strong());
                    }
                });
                ui.add_space(22.);
                for (page, label) in [
                    (Page::Dashboard, "Dashboard"),
                    (Page::History, "History"),
                    (Page::Settings, "Settings"),
                ] {
                    let active = self.page == page;
                    let response = crate::ui::press(ui, |ui| {
                        let response = ui.add_sized(
                            [ui.available_width(), 42.],
                            Button::new("").fill(if active {
                                c.selected
                            } else {
                                Color32::TRANSPARENT
                            }),
                        );
                        response.widget_info(|| {
                            WidgetInfo::selected(WidgetType::SelectableLabel, true, active, label)
                        });
                        let r = response.rect;
                        if response.hovered() && !active {
                            ui.painter().rect_filled(r, 9, c.line);
                        }
                        let color = if active { c.accent } else { c.ink };
                        let icon = match page {
                            Page::Dashboard => icons::CHART,
                            Page::History => icons::HISTORY,
                            Page::Settings => icons::SETTINGS,
                        };
                        icons::paint(
                            ui.painter(),
                            pos2(r.left() + 21., r.center().y),
                            icon,
                            20.,
                            color,
                        );
                        if !rail {
                            ui.painter().text(
                                pos2(r.left() + 44., r.center().y),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(15.),
                                color,
                            );
                        }
                        response
                    });
                    if response.on_hover_text(label).clicked() {
                        self.navigate(page)
                    }
                }
            });
    }
    pub fn toolbar(&mut self, ui: &mut Ui, c: Colors) {
        let h = &self.health;
        let label = if self.preview {
            "Sample data"
        } else if h.connecting {
            "Waiting for Windows"
        } else if self.pausing {
            "Pausing…"
        } else if h.running {
            "Monitoring"
        } else if h.started > 0 {
            "Paused"
        } else {
            "Monitoring off"
        };
        let action = if self.pausing {
            "Pausing…"
        } else if h.running {
            "Pause monitoring"
        } else if h.started > 0 {
            "Resume monitoring"
        } else {
            "Start monitoring"
        };
        let enabled = !h.connecting && !h.running;
        ui.horizontal(|ui| {
            if self.health.running && !self.preview && !self.pausing {
                activity_graph(ui, c, &self.health.activity, self.cfg.unit);
            } else {
                let (r, _) = ui.allocate_exact_size(vec2(64., 24.), Sense::hover());
                icons::paint(
                    ui.painter(),
                    r.center(),
                    icons::ACTIVITY,
                    21.,
                    if self.preview { c.blue } else { c.muted },
                );
            }
            ui.label(label);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.preview
                    && crate::ui::press(ui, |ui| {
                        ui.add_enabled(
                            !self.health.connecting && !self.pausing,
                            Button::new(RichText::new(action).color(Color32::WHITE))
                                .fill(c.primary),
                        )
                    })
                    .clicked()
                {
                    self.toggle()
                }
                if crate::ui::press(ui, |ui| {
                    ui.add_enabled(
                        enabled,
                        Button::new(if self.preview {
                            "Exit preview"
                        } else {
                            "Preview"
                        }),
                    )
                })
                .on_disabled_hover_text("Pause monitoring to preview sample data")
                .clicked()
                {
                    self.preview = !self.preview;
                    self.drives.clear();
                    self.range = if self.preview { 1 } else { 0 };
                    self.navigate(Page::Dashboard)
                }
            });
        });
    }
}

fn activity_graph(ui: &mut Ui, c: Colors, samples: &[Option<u64>; 16], unit: usize) {
    let (r, response) = ui.allocate_exact_size(vec2(64., 24.), Sense::hover());
    let peak = samples.iter().flatten().copied().max().unwrap_or(0).max(1);
    let color = if ui.visuals().dark_mode {
        rgb(0x51dba7)
    } else {
        rgb(0x00795b)
    };
    let motion = c.motion;
    let painter = ui.painter_at(r);
    for (i, sample) in samples.iter().enumerate() {
        let x = r.left() + 2. + 4. * i as f32;
        let Some(n) = sample else {
            painter.circle_filled(pos2(x, r.center().y), 1., c.muted);
            continue;
        };
        let target = 2. + 18. * (*n as f32 / peak as f32);
        let height = if motion {
            ui.ctx()
                .animate_value_with_time(response.id.with(i), target, 0.24)
        } else {
            target
        };
        painter.rect_filled(
            Rect::from_center_size(pos2(x, r.bottom() - 2. - height / 2.), vec2(2.8, height)),
            2,
            color,
        );
    }
    response.on_hover_text(match samples.last().copied().flatten() {
        Some(n) => format!(
            "Last 16 seconds across all drives · Latest {}/s",
            crate::utils::formatting::bytes(n, unit)
        ),
        None => "Waiting for the first write sample".into(),
    });
}
