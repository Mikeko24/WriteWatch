use super::theme::Colors;
use crate::app::App;
use eframe::egui::*;
use std::{path::Path, time::Duration};

impl App {
    pub fn show_export(&mut self, ctx: &Context, c: Colors) {
        let Some((path, start)) = &mut self.export_toast else {
            return;
        };
        let mut open = false;
        let mut dismiss = false;
        let mut focused = false;
        let area = Area::new("csv-toast".into())
            .order(Order::Foreground)
            .movable(false)
            .anchor(Align2::RIGHT_BOTTOM, [-20., -20.])
            .show(ctx, |ui| {
                Frame::popup(ui.style())
                    .fill(c.card)
                    .stroke(Stroke::new(1_f32, c.muted))
                    .inner_margin(14)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.strong("CSV saved");
                                ui.colored_label(
                                    c.muted,
                                    path.file_name().unwrap_or_default().to_string_lossy(),
                                )
                                .on_hover_text(path.display().to_string());
                            });
                            let button = ui.add(
                                Button::new(RichText::new("Open").color(Color32::WHITE))
                                    .fill(c.primary),
                            );
                            let close = ui.button("Dismiss");
                            focused = button.has_focus() || close.has_focus();
                            open = button.clicked();
                            dismiss = close.clicked();
                        });
                    });
            });
        if focused || area.response.contains_pointer() {
            *start = std::time::Instant::now();
        }
        let remaining = Duration::from_secs(10).saturating_sub(start.elapsed());
        if open && !open_csv(path) {
            self.notice = format!("Could not open {}", path.display());
        }
        if open || dismiss || remaining.is_zero() {
            self.export_toast = None;
        } else {
            ctx.request_repaint_after(remaining);
        }
    }
}

fn open_csv(path: &Path) -> bool {
    use std::{os::windows::ffi::OsStrExt, ptr::null};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // The shell borrows the terminated path and returns a status, not an owned handle.
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            windows_sys::w!("open"),
            file.as_ptr(),
            null(),
            null(),
            1,
        ) as isize
            > 32
    }
}
