use super::theme::Colors;
use crate::app::App;
use eframe::egui::*;
pub fn card(ui: &mut Ui, c: Colors, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(c.card)
        .corner_radius(16)
        .inner_margin(20)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui);
        });
}
pub fn title(ui: &mut Ui, name: &str) {
    ui.label(RichText::new(name).size(30.).strong());
}
pub fn bar(ui: &mut Ui, width: f32, ratio: f32, c: Colors) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 6.), Sense::hover());
    ui.painter().rect_filled(r, 3, c.line);
    if ratio > 0. {
        ui.painter().rect_filled(
            Rect::from_min_size(r.min, vec2((width * ratio).max(2.), 6.)),
            3,
            c.blue,
        );
    }
}
impl App {
    pub fn drive_picker(&mut self, ui: &mut Ui) {
        let before = self.drives.clone();
        let label = if self.drives.is_empty() {
            "All drives".into()
        } else if self.drives.len() > 2 {
            format!("{} drives", self.drives.len())
        } else {
            self.drives.join("  ")
        };
        let button = crate::ui::press(ui, |ui| ui.button(label));
        let popup = button.id.with("drive-list");
        if button.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        #[cfg(feature = "qa")]
        if crate::qa::scene().is_some_and(|s| s.contains("drive-menu")) {
            ui.memory_mut(|m| m.open_popup(popup));
        }
        // egui anchors popups on the left. Align the wider list to the
        // button's right edge and leave enough space for the shadow.
        let mut anchor = button.clone();
        anchor.rect.min.x = (button.rect.right() - 218.).max(ui.ctx().screen_rect().left() + 16.);
        anchor.rect.max.y += 6.;
        let height =
            (ui.ctx().screen_rect().bottom() - anchor.rect.bottom() - 36.).clamp(64., 360.);
        popup_below_widget(
            ui,
            popup,
            &anchor,
            PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_max_width(ui.available_width());
                ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                super::vertical_scroll().max_height(height).show(ui, |ui| {
                    if crate::ui::press(ui, |ui| {
                        ui.selectable_label(self.drives.is_empty(), "All drives")
                    })
                    .clicked()
                    {
                        self.drives.clear()
                    }
                    let mut drives = if self.preview {
                        vec![
                            ("C:".into(), "Windows".into(), 0),
                            ("D:".into(), "Projects".into(), 0),
                        ]
                    } else {
                        self.health.volumes.clone()
                    };
                    drives.push(("Unknown".into(), String::new(), 0));
                    for (letter, name, _) in drives {
                        let mut selected = self.drives.contains(&letter);
                        if ui
                            .checkbox(&mut selected, format!("{letter}  {name}"))
                            .changed()
                        {
                            if selected {
                                self.drives.push(letter)
                            } else {
                                self.drives.retain(|d| d != &letter)
                            }
                        }
                    }
                });
            },
        );
        if self.drives != before {
            self.reset()
        }
    }
}
