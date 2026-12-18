use super::icons;
use super::{components::*, theme::*};
use crate::{
    app::App,
    config::directory,
    database::Command,
    models::Query,
    utils::{formatting::bytes, time::stamp},
};
use eframe::egui::*;
impl App {
    pub fn settings(&mut self, ui: &mut Ui, c: Colors) {
        title(ui, "Settings");
        ui.add_space(4.);
        if ui.available_width() >= 866. {
            ui.spacing_mut().item_spacing.x = 16.;
            ui.columns(2, |columns| {
                self.preferences(&mut columns[0], c);
                self.system_settings(&mut columns[1], c);
            });
        } else {
            self.preferences(ui, c);
            self.system_settings(ui, c);
        }
    }
    fn preferences(&mut self, ui: &mut Ui, c: Colors) {
        section(ui, c, icons::PALETTE, "Appearance", |ui| {
            row(ui, "Theme", |ui| {
                crate::ui::press(ui, |ui| {
                    ComboBox::from_id_salt("theme")
                        .width(148.)
                        .selected_text(THEMES.get(self.cfg.theme).copied().unwrap_or("Windows"))
                        .show_ui(ui, |ui| {
                            for (i, name) in THEMES.iter().enumerate() {
                                crate::ui::press(ui, |ui| {
                                    ui.selectable_value(&mut self.cfg.theme, i, *name)
                                });
                            }
                        })
                        .response
                });
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.), Sense::hover());
                ui.painter().circle_filled(
                    rect.center(),
                    7.,
                    rgb(SWATCHES.get(self.cfg.theme).copied().unwrap_or(SWATCHES[0])),
                );
                ui.painter()
                    .circle_stroke(rect.center(), 7., Stroke::new(1.0_f32, c.muted));
            });
            row(ui, "Display units", |ui| {
                let units = ["Automatic", "Bytes", "KB", "MB", "GB"];
                crate::ui::press(ui, |ui| {
                    ComboBox::from_id_salt("units")
                        .width(148.)
                        .selected_text(units.get(self.cfg.unit).copied().unwrap_or("Automatic"))
                        .show_ui(ui, |ui| {
                            for (i, name) in units.iter().enumerate() {
                                crate::ui::press(ui, |ui| {
                                    ui.selectable_value(&mut self.cfg.unit, i, *name)
                                });
                            }
                        })
                        .response
                });
            });
            switch(
                ui,
                Colors { motion: false, ..c },
                "Disable animations",
                &mut self.cfg.disable_animations,
            );
        });
        section(ui, c, icons::ACTIVITY, "Monitoring", |ui| {
            row(ui, "Refresh interval", |ui| {
                for n in [5, 3, 1] {
                    crate::ui::press(ui, |ui| {
                        ui.selectable_value(&mut self.cfg.refresh, n, format!("{n} s"))
                    });
                }
            });
            row(ui, "Top writers", |ui| {
                for n in [20, 10, 5] {
                    crate::ui::press(ui, |ui| {
                        ui.selectable_value(&mut self.cfg.limit, n, n.to_string())
                    });
                }
            });
            switch(ui, c, "Monitor on launch", &mut self.cfg.auto);
            ui.colored_label(c.muted, "Monitoring requires administrator approval.");
        });
        section(ui, c, icons::FILTER, "Exclusions", |ui| {
            ui.label("Processes separated by commas");
            ui.add(
                TextEdit::singleline(&mut self.cfg.excluded)
                    .margin(Margin::symmetric(10, 8))
                    .desired_width(f32::INFINITY)
                    .hint_text("example.exe, other.exe"),
            );
            ui.label("Folders separated by semicolons");
            ui.add(
                TextEdit::singleline(&mut self.cfg.folders)
                    .margin(Margin::symmetric(10, 8))
                    .desired_width(f32::INFINITY)
                    .hint_text(r"C:\Cache; D:\Build"),
            );
        });
        section(ui, c, icons::BELL, "Alerts", |ui| {
            switch(ui, c, "Windows notifications", &mut self.cfg.alerts);
            row(ui, "Writes in one second", |ui| {
                ui.add(
                    DragValue::new(&mut self.cfg.write_mb)
                        .range(1..=1000000)
                        .suffix(" MB"),
                );
            });
            row(ui, "Drive usage", |ui| {
                ui.add(
                    DragValue::new(&mut self.cfg.usage)
                        .range(1..=100)
                        .suffix("%"),
                );
            });
            row(ui, "Notification cooldown", |ui| {
                ui.add(
                    DragValue::new(&mut self.cfg.cooldown)
                        .range(1..=1440)
                        .suffix(" min"),
                );
            });
        });
    }
    fn system_settings(&mut self, ui: &mut Ui, c: Colors) {
        section(ui, c, icons::POWER, "Startup and background", |ui| {
            switch(
                ui,
                c,
                "Start WriteWatch with Windows",
                &mut self.cfg.startup,
            );
            let mut approval = self
                .approval
                .as_ref()
                .map_or(self.cfg.persistent_approval, |(target, _)| *target);
            ui.add_enabled_ui(self.approval.is_none(), |ui| {
                switch(ui, c, "Remember collector approval", &mut approval);
            });
            if self.approval.is_none() && approval != self.cfg.persistent_approval {
                self.request_approval(ui.ctx().clone(), approval);
            }
            ui.colored_label(
                c.muted,
                "Approve once to create an elevated Windows task for this account.",
            );
            ui.separator();
            switch(ui, c, "Start minimized to tray", &mut self.cfg.hidden);
            switch(ui, c, "Minimize to tray", &mut self.cfg.minimize);
            switch(ui, c, "Close to tray", &mut self.cfg.close);
            if crate::ui::press(ui, |ui| ui.button("Exit WriteWatch")).clicked() {
                self.quit(ui.ctx())
            }
        });
        section(ui, c, icons::DATABASE, "History storage", |ui| {
            row(ui, "Database and journal", |ui| {
                ui.label(bytes(self.health.size, self.cfg.unit));
            });
            row(ui, "Keep history for", |ui| {
                ui.add(
                    DragValue::new(&mut self.cfg.days)
                        .range(1..=3650)
                        .suffix(" days"),
                );
            });
            ui.add(
                Label::new(
                    RichText::new(directory().join("history.db").display().to_string())
                        .color(c.muted)
                        .small(),
                )
                .wrap(),
            );
            ui.horizontal_wrapped(|ui| {
                if crate::ui::press(ui, |ui| {
                    ui.add_enabled(!self.preview, Button::new("Export all CSV"))
                })
                .clicked()
                {
                    self.send(Command::Export(Query {
                        start: 0,
                        end: i64::MAX,
                        width: 60,
                        drives: vec![],
                        search: String::new(),
                        selected: None,
                        preview: false,
                    }))
                }
                if crate::ui::press(ui, |ui| {
                    ui.add_enabled(!self.preview, Button::new("Clear history…"))
                })
                .clicked()
                {
                    self.confirm = true
                }
            });
        });
        section(ui, c, icons::HEALTH, "Monitoring health", |ui| {
            let h = &self.health;
            let date = |t| {
                if t == 0 {
                    "Never".into()
                } else {
                    stamp(t, "%F %T")
                }
            };
            let state = if h.running {
                "Running"
            } else if h.connecting {
                "Connecting"
            } else {
                "Stopped"
            };
            for (key, value) in [
                ("Collector", state.to_owned()),
                ("Last started", date(h.started)),
                ("Last sample", date(h.last)),
                (
                    "Latest writes",
                    format!("{}/s", bytes(h.recent, self.cfg.unit)),
                ),
                ("Lost events or buffers", h.lost.to_string()),
                (
                    "Complete samples",
                    format!(
                        "{:.1}% ({} of {})",
                        100. * crate::models::share(h.complete, h.observed),
                        h.complete,
                        h.observed
                    ),
                ),
            ] {
                row(ui, key, |ui| {
                    ui.label(value);
                });
            }
            if !h.status.is_empty() {
                ui.colored_label(c.muted, &h.status);
            }
        });
    }
    pub fn confirm_clear(&mut self, ctx: &Context) {
        Modal::new(Id::new("clear-history")).show(ctx, |ui| {
            ui.set_width(350.);
            ui.heading("Clear all history?");
            ui.label(
                "All recorded file paths and statistics will be deleted. This cannot be undone.",
            );
            ui.horizontal(|ui| {
                if crate::ui::press(ui, |ui| ui.button("Cancel")).clicked() {
                    self.confirm = false
                }
                if crate::ui::press(ui, |ui| {
                    ui.add(
                        Button::new(RichText::new("Delete history").color(Color32::WHITE))
                            .fill(rgb(0xb3293e)),
                    )
                })
                .clicked()
                {
                    self.confirm = false;
                    self.send(Command::Clear);
                    self.reset()
                }
            });
        });
    }
}

fn section(ui: &mut Ui, c: Colors, icon: &str, name: &str, body: impl FnOnce(&mut Ui)) {
    card(ui, c, |ui| {
        ui.spacing_mut().item_spacing.x = 8.;
        ui.horizontal(|ui| {
            ui.label(icons::text(icon, 20.).color(c.accent));
            ui.heading(name);
        });
        ui.add_space(3.);
        body(ui);
    });
    ui.add_space(4.);
}
fn row(ui: &mut Ui, name: &str, body: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.with_layout(Layout::right_to_left(Align::Center), body);
    });
}
fn switch(ui: &mut Ui, c: Colors, name: &str, value: &mut bool) {
    let mut response = ui.add_sized([ui.available_width(), 32.], Button::new("").frame(false));
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, *value, name));
    let r = response.rect;
    let p = ui.painter();
    let center = r.right_center() - vec2(22., 0.);
    let track = Rect::from_center_size(center, vec2(42., 24.));
    if response.has_focus() || response.hovered() {
        p.rect_stroke(
            track.expand(2.),
            14,
            Stroke::new(1.5_f32, c.accent),
            StrokeKind::Outside,
        );
    }
    p.text(
        r.left_center(),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(15.),
        c.ink,
    );
    let id = Id::new(("settings-switch", name));
    let pressed = response.is_pointer_button_down_on() && response.hovered();
    let (travel, press, fade) = if c.motion {
        (
            spring(ui, id, *value),
            spring(ui, id.with("press"), pressed),
            ui.ctx()
                .animate_bool_with_time(id.with("fill"), *value, 0.2),
        )
    } else {
        ui.data_mut(|d| {
            d.remove::<Spring>(id);
            d.remove::<Spring>(id.with("press"));
        });
        (f32::from(*value), 0., f32::from(*value))
    };
    let off = ui.visuals().widgets.inactive.weak_bg_fill;
    p.rect_filled(track, 12, off.lerp_to_gamma(c.primary, fade));
    let x = (travel * 2. - 1.) * (9. - 1.5 * press);
    let size = vec2(18. + 1.8 * press, 18. - 1.8 * press);
    let thumb = Rect::from_center_size(center + vec2(x, 0.), size);
    p.rect_filled(thumb, 9, c.muted.lerp_to_gamma(Color32::WHITE, fade));
}

#[derive(Clone, Copy)]
struct Spring {
    position: f32,
    velocity: f32,
}

impl Spring {
    // Exact damped spring solution for mass 4, stiffness 800, damping 80.
    fn advance(&mut self, target: f32, seconds: f32) {
        let phase = 10. * seconds;
        let (sin, cos) = phase.sin_cos();
        let decay = (-phase).exp();
        let offset = self.position - target;
        self.position = target + decay * (offset * cos + (offset + self.velocity / 10.) * sin);
        self.velocity = decay * (self.velocity * cos - (self.velocity + 20. * offset) * sin);
    }
}

fn spring(ui: &Ui, id: Id, on: bool) -> f32 {
    let target = f32::from(on);
    let dt = ui.input(|i| i.stable_dt.min(0.033)) * 0.78;
    let mut state = ui.data(|d| d.get_temp::<Spring>(id)).unwrap_or(Spring {
        position: target,
        velocity: 0.,
    });
    state.advance(target, dt);
    if (state.position - target).abs() < 0.001 && state.velocity.abs() < 0.02 {
        state = Spring {
            position: target,
            velocity: 0.,
        };
    } else {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, state));
    state.position
}

#[test]
fn switch_spring_reverses_and_settles() {
    let mut s = Spring {
        position: 0.,
        velocity: 0.,
    };
    s.advance(1., 0.1);
    assert!((0.48..0.5).contains(&s.position));
    s.advance(0., 0.01);
    assert!(s.velocity > 0.);
    s.advance(0., 0.8);
    assert!(s.position.abs() < 0.001);
}

#[test]
fn switch_moves_across_rendered_frames() {
    let ctx = Context::default();
    let mut positions = vec![];
    for frame in 0..50 {
        let input = RawInput {
            time: Some(frame as f64 / 60.),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            let mut c = apply(ctx, 4, false);
            c.motion = true;
            CentralPanel::default().show(ctx, |ui| {
                let mut on = frame > 0;
                switch(ui, c, "Test switch", &mut on);
            });
        });
        let thumb = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Rect(r) if (r.rect.width() - 18.).abs() < 0.1 => Some(r.rect.center().x),
                _ => None,
            })
            .unwrap();
        positions.push(thumb);
    }
    assert!(positions[1] < positions[6] && positions[6] < positions[12]);
    assert!((positions[49] - positions[0] - 18.).abs() < 0.1);
}
