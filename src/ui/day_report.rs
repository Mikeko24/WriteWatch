use crate::app::App;
use chrono::NaiveDate;
use eframe::egui::Ui;
impl App {
    pub fn day_report(&mut self, ui: &mut Ui, day: NaiveDate) {
        ui.horizontal_wrapped(|ui| {
            if crate::ui::press(ui, |ui| ui.button("All days")).clicked() {
                self.day = None;
                self.reset()
            }
            if crate::ui::press(ui, |ui| {
                ui.button(super::icons::with_label(
                    super::icons::LEFT,
                    "Previous",
                    true,
                ))
            })
            .clicked()
            {
                self.day = day.pred_opt();
                self.reset()
            }
            ui.strong(day.format("%A, %B %e, %Y").to_string());
            if crate::ui::press(ui, |ui| {
                ui.button(super::icons::with_label(super::icons::RIGHT, "Next", false))
            })
            .clicked()
            {
                self.day = day.succ_opt();
                self.reset()
            }
        });
    }
}
