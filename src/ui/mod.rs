pub mod calendar;
mod chart;
mod components;
mod dashboard;
mod day_report;
mod history;
mod icons;
pub mod reveal;
mod settings;
mod sidebar;
pub mod theme;
mod toast;
use crate::app::{App, Page};
use eframe::egui::*;
fn vertical_scroll() -> ScrollArea {
    ScrollArea::vertical().scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
}

impl App {
    pub fn render(&mut self, ctx: &Context) {
        let before = self.cfg.theme;
        #[cfg(feature = "qa")]
        let before = if crate::qa::scene().is_some_and(|s| s.contains("reveal"))
            && ctx.cumulative_pass_nr() <= 4
        {
            1
        } else {
            before
        };
        let colors = theme::apply(ctx, before, self.cfg.disable_animations);
        self.sidebar(ctx, colors);
        let progress = page_progress(ctx, self.page, colors.motion);
        let lift = 12. * (1. - progress);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(colors.bg)
                    .inner_margin(Margin::symmetric(24, 16)),
            )
            .show(ctx, |ui| {
                self.toolbar(ui, colors);
                ui.add_space(8.);
                if !self.notice.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        if crate::ui::press(ui, |ui| ui.small_button("Dismiss")).clicked() {
                            self.notice.clear()
                        }
                        ui.label(&self.notice);
                    });
                }
                crate::ui::vertical_scroll()
                    .id_salt(self.page)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_opacity(0.25 + 0.75 * progress);
                        ui.add_space(4. + lift);
                        match self.page {
                            Page::Dashboard => self.dashboard(ui, colors),
                            Page::History => self.history(ui, colors),
                            Page::Settings => self.settings(ui, colors),
                        }
                        ui.add_space(16. - lift);
                    });
            });
        self.show_export(ctx, colors);
        if self.confirm {
            self.confirm_clear(ctx)
        } else {
            self.show_calendar(ctx, colors)
        }
        self.reveal.paint(
            ctx,
            before != self.cfg.theme,
            colors.motion && !self.cfg.disable_animations,
        );
    }
}
mod writers;

// Keep navigation and the toolbar fixed. Trade top and bottom padding so
// the scroll extent and hit targets follow the visible content throughout.
fn page_progress(ctx: &Context, page: Page, motion: bool) -> f32 {
    let id = Id::new("page-entry");
    let now = ctx.input(|i| i.time);
    let (previous, mut start) = ctx
        .data(|d| d.get_temp::<(Page, Option<f64>)>(id))
        .unwrap_or((page, None));
    if !motion {
        start = None;
    } else if previous != page {
        start = Some(now);
    }
    let t = start.map_or(1., |s| ((now - s) / 0.22).clamp(0., 1.) as f32);
    if t < 1. {
        ctx.request_repaint();
    } else {
        start = None;
    }
    ctx.data_mut(|d| d.insert_temp(id, (page, start)));
    1. - (1. - t).powi(3)
}

#[test]
fn navigation_only_animates_page_changes() {
    let ctx = Context::default();
    assert_eq!(page_progress(&ctx, Page::Dashboard, true), 1.);
    assert_eq!(page_progress(&ctx, Page::History, true), 0.);
    let _ = ctx.run(
        RawInput {
            time: Some(0.11),
            ..Default::default()
        },
        |ctx| {
            assert!((page_progress(ctx, Page::History, true) - 0.875).abs() < 0.001);
            assert_eq!(page_progress(ctx, Page::History, false), 1.);
            assert_eq!(page_progress(ctx, Page::Settings, false), 1.);
            assert_eq!(page_progress(ctx, Page::Settings, true), 1.);
            assert!(!theme::apply(ctx, 4, true).motion);
            assert_eq!(ctx.style().animation_time, 0.);
        },
    );
}

// Scale only the painted button. Its layout and pointer target stay fixed.
fn press(ui: &mut Ui, draw: impl FnOnce(&mut Ui) -> Response) -> Response {
    use emath::TSTransform;
    let layer = ui.layer_id();
    let start = ui.ctx().graphics_mut(|g| g.entry(layer).next_idx());
    let r = draw(ui);
    if ui.style().animation_time == 0. {
        return r;
    }
    let id = r.id.with("press-time");
    let now = ui.input(|i| i.time);
    let down = r.is_pointer_button_down_on();
    let mut since = ui.data(|d| d.get_temp::<f64>(id));
    if (down && since.is_none()) || r.clicked() {
        let t = if r.clicked() { now - 0.06 } else { now };
        ui.data_mut(|d| d.insert_temp(id, t));
        since = Some(t);
    }
    if let Some(t) = since {
        let elapsed = (now - t) as f32;
        if elapsed >= 0.18 && !down {
            ui.data_mut(|d| d.remove::<f64>(id));
        } else {
            let amount = if down || elapsed < 0.06 {
                (elapsed / 0.06).min(1.)
            } else {
                ((0.18 - elapsed) / 0.12).powi(2)
            };
            let shrink = amount * 0.08;
            let transform = TSTransform::new(r.rect.center().to_vec2() * shrink, 1. - shrink);
            ui.ctx().graphics_mut(|g| {
                let list = g.entry(layer);
                list.transform_range(start, list.next_idx(), transform);
            });
            if !down || elapsed < 0.06 {
                ui.ctx().request_repaint();
            }
        }
    }
    r
}

#[test]
fn quick_click_scales_paint_and_preserves_hit_area() {
    let ctx = Context::default();
    theme::apply(&ctx, 4, false);
    ctx.style_mut(|style| style.animation_time = 0.12);
    let mut widths = Vec::new();
    let mut center = Pos2::ZERO;
    for time in [0., 0.016, 0.032, 0.092, 0.18] {
        let mut input = RawInput {
            time: Some(time),
            ..Default::default()
        };
        if time == 0.016 || time == 0.032 {
            input.events.push(Event::PointerMoved(center));
            input.events.push(Event::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed: time == 0.016,
                modifiers: Modifiers::NONE,
            });
        }
        let output = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let r = press(ui, |ui| {
                    ui.add_sized([100., 32.], Button::new("Test").fill(Color32::GOLD))
                });
                center = r.rect.center();
                assert_eq!(r.rect.width(), 100.);
            });
        });
        widths.push(
            output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Rect(r) if r.fill == Color32::GOLD => Some(r.rect.width()),
                    _ => None,
                })
                .unwrap(),
        );
    }
    assert!(widths[2] < widths[3] && widths[3] < widths[4]);
    assert_eq!(widths[0], widths[4]);
}
