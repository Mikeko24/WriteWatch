use super::{components::title, icons, theme::Colors};
use crate::{app::App, database::Command, utils::formatting::bytes};
use eframe::egui::*;
impl App {
    pub fn history(&mut self, ui: &mut Ui, c: Colors) {
        ui.horizontal(|ui| {
            title(
                ui,
                if self.day.is_some() {
                    "Day report"
                } else {
                    "History"
                },
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let widgets = &mut ui.visuals_mut().widgets;
                widgets.inactive.weak_bg_fill = c.card;
                widgets.inactive.bg_stroke = Stroke::new(1_f32, c.muted);
                widgets.active.bg_stroke = Stroke::new(2_f32, c.accent);
                ui.spacing_mut().interact_size.y = 34.;
                if crate::ui::press(ui, |ui| {
                    ui.add_enabled(
                        !self.preview && self.filter().is_some(),
                        Button::new("Export CSV"),
                    )
                })
                .clicked()
                    && let Some(q) = self.filter()
                {
                    self.send(Command::Export(q))
                }
                self.drive_picker(ui);
                let calendar = crate::ui::press(ui, |ui| {
                    ui.add_sized([40., 34.], Button::new(icons::text(icons::CALENDAR, 20.)))
                });
                calendar.widget_info(|| {
                    WidgetInfo::labeled(WidgetType::Button, true, "Choose history dates")
                });
                if calendar.on_hover_text("Choose history dates").clicked() {
                    self.open_calendar();
                }
            });
        });
        if let Some(day) = self.day {
            self.day_report(ui, day)
        }
        let search = ui
            .scope(|ui| {
                let v = ui.visuals_mut();
                v.extreme_bg_color = c.card;
                v.widgets.inactive.bg_stroke = Stroke::new(1_f32, c.muted);
                ui.add(
                    TextEdit::singleline(&mut self.search)
                        .margin(Margin::symmetric(12, 8))
                        .hint_text(RichText::new("Search processes and file paths").color(c.muted))
                        .desired_width(f32::INFINITY),
                )
            })
            .inner;
        if search.changed() {
            self.reset()
        }
        if self.filter().is_none() {
            ui.label("Enter valid dates in order, up to 3,650 days apart.");
            return;
        }
        if self.day.is_none() {
            let days: Vec<_> = self.report.daily.iter().rev().collect();
            let mut selected = None;
            if !days.is_empty() {
                let peak = days.iter().map(|(_, n)| **n).max().unwrap_or(0).max(1);
                Frame::new()
                    .fill(c.card)
                    .corner_radius(16)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.add_space(4.);
                            ui.heading("Daily totals");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(26.);
                                ui.colored_label(c.muted, "File writes");
                            });
                        });
                        ui.spacing_mut().item_spacing.y = 2.;
                        crate::ui::vertical_scroll()
                            .id_salt("days")
                            .max_height(174.)
                            .show_rows(ui, 42., days.len(), |ui, range| {
                                for i in range {
                                    let (day, n) = days[i];
                                    if daily_row(
                                        ui,
                                        c,
                                        day,
                                        &bytes(*n, self.cfg.unit),
                                        *n as f32 / peak as f32,
                                    ) {
                                        selected = day.parse().ok();
                                    }
                                }
                            });
                    });
            }
            if selected.is_some() {
                self.day = selected;
                self.reset()
            }
        }
        self.activity(ui, c);
    }
}

fn daily_row(ui: &mut Ui, c: Colors, day: &str, amount: &str, ratio: f32) -> bool {
    let date = day
        .parse::<chrono::NaiveDate>()
        .map(|d| d.format("%a, %b %-d, %Y").to_string())
        .unwrap_or_else(|_| day.into());
    let response = crate::ui::press(ui, |ui| {
        let response = ui.add_sized([ui.available_width(), 42.], Button::new("").frame(false));
        response.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Button,
                true,
                format!("{date}, {amount}, open day report"),
            )
        });
        let r = response.rect;
        let p = ui.painter_at(r);
        if response.hovered() || response.has_focus() {
            p.rect_filled(r, 8, c.selected);
        }
        let font = FontId::proportional(15.);
        let left = p.text(
            r.left_center() + vec2(8., 0.),
            Align2::LEFT_CENTER,
            date,
            font.clone(),
            c.ink,
        );
        let right = p.text(
            r.right_center() - vec2(34., 0.),
            Align2::RIGHT_CENTER,
            amount,
            font,
            c.ink,
        );
        icons::paint(
            &p,
            r.right_center() - vec2(13., 0.),
            icons::RIGHT,
            16.,
            c.muted,
        );
        let track = Rect::from_min_max(
            pos2(r.left() + 174., r.center().y - 3.),
            pos2(r.right() - 166., r.center().y + 3.),
        );
        if track.width() > 48.
            && track.left() > left.right() + 8.
            && track.right() < right.left() - 8.
        {
            p.rect_filled(track, 3, c.line);
            if ratio > 0. {
                p.rect_filled(
                    Rect::from_min_size(track.min, vec2((track.width() * ratio).max(2.), 6.)),
                    3,
                    c.blue,
                );
            }
        }
        response
    });
    response.on_hover_text("Open day report").clicked()
}
