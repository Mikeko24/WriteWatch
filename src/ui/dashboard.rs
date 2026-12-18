use super::{chart, components::*, theme::Colors};
use crate::{
    app::{App, RANGES},
    utils::formatting::bytes,
};
use eframe::egui::*;
impl App {
    pub fn dashboard(&mut self, ui: &mut Ui, c: Colors) {
        ui.horizontal(|ui| {
            title(ui, "Write activity");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.drive_picker(ui)
            });
        });
        ui.horizontal_wrapped(|ui| {
            for (i, (name, _, _)) in RANGES.iter().enumerate() {
                if crate::ui::press(ui, |ui| ui.selectable_value(&mut self.range, i, *name))
                    .changed()
                {
                    self.reset()
                }
            }
        });
        ui.add_space(4.);
        self.activity(ui, c);
    }
    pub fn activity(&mut self, ui: &mut Ui, c: Colors) {
        // Keep the last complete report in place while the next one loads.
        let Some(q) = self.query.clone() else {
            ui.label("Activity will appear here when the first report is ready.");
            return;
        };
        let unit = self.cfg.unit;
        let coverage = self.report.coverage(&q);
        let peak = self.report.buckets.values().map(|b| b.total).max();
        let samples = self.report.buckets.values().map(|b| b.samples).sum::<u64>();
        let mut clicked = None;
        card(ui, c, |ui| {
            ui.horizontal(|ui| {
                let width = ui.available_width();
                ui.allocate_ui_with_layout(
                    vec2(width * 0.38, 72.),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_min_width(width * 0.38);
                        ui.colored_label(c.muted, "Observed file writes");
                        let total = if samples == 0 && peak.is_none() {
                            "—".into()
                        } else {
                            bytes(self.report.total, unit)
                        };
                        ui.label(
                            RichText::new(&total)
                                .size(if total.len() > 12 || width < 700. {
                                    26.
                                } else {
                                    36.
                                })
                                .strong(),
                        );
                    },
                );
                ui.allocate_ui_with_layout(
                    vec2(width * 0.34, 70.),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.colored_label(
                            c.muted,
                            format!(
                                "Average    {}",
                                if let Some(rate) = self.report.total.checked_div(samples) {
                                    format!("{}/s", bytes(rate, unit))
                                } else {
                                    "—".into()
                                }
                            ),
                        );
                        ui.set_min_width(width * 0.34);
                        ui.label(format!(
                            "Peak    {}",
                            peak.map_or("—".into(), |n| bytes(n, unit))
                        ));
                    },
                );
                ui.vertical(|ui| {
                    ui.label(format!("Coverage   {:.1}%", 100. * coverage));
                    bar(ui, ui.available_width().min(175.), coverage, c)
                });
            });
            clicked = chart::draw(ui, c, &q, &self.report, unit);
            ui.horizontal_wrapped(|ui| {
                legend(ui, c.blue, false, "Total writes");
                ui.add_space(8.);
                legend(ui, c.pink, true, "Top writer");
                if coverage < 1. {
                    ui.add_space(8.);
                    ui.colored_label(
                        c.muted,
                        "Gaps indicate missing samples. Partial intervals may undercount.",
                    );
                }
            });
        });
        if let Some(t) = clicked {
            self.select(t)
        }
        ui.add_space(4.);
        self.writers(ui, c, &q);
        ui.colored_label(
            c.muted,
            "Logical file writes observed by Windows ETW. Physical SSD writes and wear can differ.",
        );
    }
}

fn legend(ui: &mut Ui, color: Color32, dashed: bool, label: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(24., 16.), Sense::hover());
    let points = [r.left_center(), r.right_center()];
    let stroke = Stroke::new(2.0_f32, color);
    if dashed {
        ui.painter()
            .extend(Shape::dashed_line(&points, stroke, 5., 3.));
    } else {
        ui.painter().line_segment(points, stroke);
    }
    ui.colored_label(color, label);
}
