use super::theme::Colors;
use crate::app::App;
use chrono::{Datelike, Local, NaiveDate};
use eframe::egui::*;

#[derive(Clone, Copy)]
enum View {
    Days,
    Months,
    Years,
}

pub struct Calendar {
    year: i32,
    month: u32,
    view: View,
    opened: Option<f64>,
}

impl App {
    pub fn open_calendar(&mut self) {
        let d = self
            .day
            .or_else(|| self.to.parse().ok())
            .unwrap_or_else(|| Local::now().date_naive());
        self.calendar = Some(Calendar {
            year: d.year().clamp(1, 9999),
            month: d.month(),
            view: View::Days,
            opened: None,
        });
    }
    pub fn show_calendar(&mut self, ctx: &Context, c: Colors) {
        let Some(cal) = &mut self.calendar else {
            return;
        };
        let now = ctx.input(|i| i.time);
        let t = if c.motion {
            ((now - *cal.opened.get_or_insert(now)) / 0.18).clamp(0., 1.) as f32
        } else {
            1.
        };
        if t < 1. {
            ctx.request_repaint();
        }
        let ease = 1. - (1. - t).powi(3);
        let id = Id::new("history-calendar");
        let today = Local::now().date_naive();
        let mut pick = None;
        let mut cancel = false;
        let response = Modal::new(id)
            .area(
                Modal::default_area(id).anchor(Align2::CENTER_CENTER, vec2(0., 14. * (1. - ease))),
            )
            // egui has no compositor-level background blur. A soft neutral veil
            // gives the modal the same frosted separation while preserving the
            // page silhouette and keeping the calendar itself sharp.
            .backdrop_color(Color32::from_rgba_premultiplied(
                22,
                28,
                40,
                (142. * ease) as u8,
            ))
            .frame(
                Frame::popup(&ctx.style())
                    .fill(c.card)
                    .inner_margin(18)
                    .corner_radius(16),
            )
            .show(ctx, |ui| {
                ui.set_width(332.);
                ui.spacing_mut().item_spacing = vec2(4., 4.);
                ui.spacing_mut().button_padding = vec2(4., 3.);
                let heading = crate::ui::press(ui, |ui| {
                    ui.add(
                        Button::new(RichText::new("Choose a date").heading())
                            .frame(false)
                            .sense(Sense::click()),
                    )
                });
                if cal.opened.is_none() {
                    heading.request_focus();
                }
                ui.add_space(6.);
                cal.header(ui);
                ui.add_space(4.);
                ui.allocate_ui(vec2(332., 260.), |ui| match cal.view {
                    View::Days => pick = cal.days(ui, c, self.day, today),
                    View::Months | View::Years => cal.periods(ui, c),
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if crate::ui::press(ui, |ui| ui.add_sized([82., 34.], Button::new("Today")))
                        .clicked()
                    {
                        pick = Some(today);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        cancel = crate::ui::press(ui, |ui| {
                            ui.add_sized([82., 34.], Button::new("Cancel"))
                        })
                        .clicked();
                    });
                });
            });
        if let Some(day) = pick {
            self.calendar = None;
            self.day = Some(day);
            self.reset();
        } else if cancel || response.should_close() {
            self.calendar = None;
        }
    }
}

impl Calendar {
    fn first(&self) -> NaiveDate {
        NaiveDate::from_ymd_opt(self.year, self.month, 1).unwrap()
    }
    fn base(&self) -> i32 {
        self.year / 12 * 12
    }
    fn step(&self, dir: i32) -> Option<(i32, u32)> {
        let stride = match self.view {
            View::Days => 1,
            View::Months => 12,
            View::Years => 144,
        };
        let n = self.year * 12 + self.month as i32 - 1 + dir * stride;
        let year = n.div_euclid(12);
        if matches!(self.view, View::Years) && (0..=9999).contains(&(self.base() + dir * 12)) {
            return Some((year.clamp(1, 9999), self.month));
        }
        (1..=9999)
            .contains(&year)
            .then_some((year, n.rem_euclid(12) as u32 + 1))
    }
    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            self.arrow(ui, -1, super::icons::LEFT, "Previous");
            match self.view {
                View::Days => {
                    if crate::ui::press(ui, |ui| {
                        ui.add_sized(
                            [144., 36.],
                            Button::new(self.first().format("%B").to_string()),
                        )
                    })
                    .clicked()
                    {
                        self.view = View::Months;
                    }
                    if crate::ui::press(ui, |ui| {
                        ui.add_sized([96., 36.], Button::new(self.year.to_string()))
                    })
                    .clicked()
                    {
                        self.view = View::Years;
                    }
                }
                View::Months => {
                    if crate::ui::press(ui, |ui| {
                        ui.add_sized([244., 36.], Button::new(self.year.to_string()))
                    })
                    .clicked()
                    {
                        self.view = View::Years;
                    }
                }
                View::Years => {
                    ui.add_sized(
                        [244., 36.],
                        Label::new(format!(
                            "{} – {}",
                            self.base().max(1),
                            (self.base() + 11).min(9999)
                        )),
                    );
                }
            }
            self.arrow(ui, 1, super::icons::RIGHT, "Next");
        });
    }
    fn arrow(&mut self, ui: &mut Ui, dir: i32, symbol: &str, label: &str) {
        let next = self.step(dir);
        let response = crate::ui::press(ui, |ui| {
            ui.add_enabled(
                next.is_some(),
                Button::new(super::icons::text(symbol, 18.)).min_size(vec2(40., 36.)),
            )
        });
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, next.is_some(), label));
        if response.on_hover_text(label).clicked()
            && let Some((y, m)) = next
        {
            self.year = y;
            self.month = m;
        }
    }
    fn periods(&mut self, ui: &mut Ui, c: Colors) {
        let years = matches!(self.view, View::Years);
        let base = self.base();
        for row in 0..4 {
            ui.horizontal(|ui| {
                for i in row * 3..row * 3 + 3 {
                    let y = base + i;
                    let m = i as u32 + 1;
                    let (label, active) = if years {
                        (y.to_string(), y == self.year)
                    } else {
                        (
                            self.first().with_month(m).unwrap().format("%b").to_string(),
                            m == self.month,
                        )
                    };
                    if years && !(1..=9999).contains(&y) {
                        ui.allocate_space(vec2(108., 61.));
                        continue;
                    }
                    if cell(ui, c, label, active, vec2(108., 61.)).clicked() {
                        if years {
                            self.year = y;
                            self.view = View::Months;
                        } else {
                            self.month = m;
                            self.view = View::Days;
                        }
                    }
                }
            });
        }
    }
    fn days(
        &self,
        ui: &mut Ui,
        c: Colors,
        selected: Option<NaiveDate>,
        today: NaiveDate,
    ) -> Option<NaiveDate> {
        let first = self.first();
        let offset = first.weekday().num_days_from_sunday();
        let mut pick = None;
        ui.horizontal(|ui| {
            for name in ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] {
                ui.add_sized(
                    [44., 24.],
                    Label::new(RichText::new(name).small().color(c.muted)),
                );
            }
        });
        for row in 0..6 {
            ui.horizontal(|ui| {
                for index in row * 7..row * 7 + 7 {
                    let size = vec2(44., 34.);
                    let Some(d) = (index + 1u32)
                        .checked_sub(offset)
                        .and_then(|n| first.with_day(n))
                    else {
                        ui.allocate_space(size);
                        continue;
                    };
                    let r = cell(ui, c, d.day().to_string(), Some(d) == selected, size);
                    if d == today {
                        ui.painter().rect_stroke(
                            r.rect,
                            9,
                            Stroke::new(1.5_f32, c.accent),
                            StrokeKind::Inside,
                        );
                    }
                    if r.on_hover_text(d.format("%A, %B %e, %Y").to_string())
                        .clicked()
                    {
                        pick = Some(d);
                    }
                }
            });
        }
        pick
    }
}
fn cell(ui: &mut Ui, c: Colors, label: String, active: bool, size: Vec2) -> Response {
    let button = Button::new(RichText::new(label).color(if active { c.accent } else { c.ink }));
    crate::ui::press(ui, |ui| {
        ui.add_sized(
            size,
            if active {
                button.fill(c.selected)
            } else {
                button.frame(false)
            },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_navigation() {
        let mut cal = Calendar {
            year: 2023,
            month: 12,
            view: View::Days,
            opened: None,
        };
        assert_eq!(cal.step(1), Some((2024, 1)));
        (cal.year, cal.month) = cal.step(1).unwrap();
        assert_eq!(cal.step(-1), Some((2023, 12)));
        cal.month = 2;
        assert!(cal.first().with_day(29).is_some());
        cal.view = View::Months;
        (cal.year, cal.month) = cal.step(1).unwrap();
        assert!(cal.first().with_day(29).is_none());
        cal.view = View::Years;
        assert_eq!(cal.step(-1), Some((2013, 2)));
    }
}
