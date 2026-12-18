use eframe::egui::*;
#[derive(Clone, Copy)]
pub struct Colors {
    pub bg: Color32,
    pub card: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub selected: Color32,
    pub blue: Color32,
    pub pink: Color32,
    pub accent: Color32,
    pub primary: Color32,
    pub motion: bool,
}
pub fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub const THEMES: [&str; 7] = [
    "Windows", "Light", "Dark", "Glacier", "Rosewood", "Graphite", "Cobalt",
];
pub const SWATCHES: [u32; 7] = [
    0x4285de, 0xe1edff, 0x333d4e, 0x7cd7ea, 0xe89baf, 0x8d949f, 0x4978dc,
];
pub fn fonts(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    if let Ok(data) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        defs.font_data
            .insert("Segoe".into(), FontData::from_owned(data).into());
        defs.families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "Segoe".into());
    }
    defs.font_data.insert(
        "Lucide".into(),
        FontData::from_static(include_bytes!("../../assets/lucide.ttf")).into(),
    );
    defs.families
        .insert(super::icons::family(), vec!["Lucide".into()]);
    ctx.set_fonts(defs);
}
pub fn apply(ctx: &Context, theme: usize, disable_animations: bool) -> Colors {
    let dark = match theme {
        0 => ctx.system_theme() != Some(Theme::Light),
        1 | 3 => false,
        _ => true,
    };
    let motion = !disable_animations && motion_enabled();
    let mut c = if dark {
        Colors {
            motion,
            primary: rgb(0x215ec8),
            bg: rgb(0x11151d),
            card: rgb(0x1d222d),
            ink: rgb(0xf3f6fc),
            muted: rgb(0xabb9ce),
            line: rgb(0x333d4e),
            selected: rgb(0x233d61),
            blue: rgb(0x80bbff),
            pink: rgb(0xff9fb6),
            accent: rgb(0x80bbff),
        }
    } else {
        Colors {
            motion,
            primary: rgb(0x215ec8),
            bg: rgb(0xf1f4fa),
            card: Color32::WHITE,
            ink: rgb(0x172339),
            muted: rgb(0x52617a),
            line: rgb(0xdde4ef),
            selected: rgb(0xe1edff),
            blue: rgb(0x215db8),
            pink: rgb(0xbc3869),
            accent: rgb(0x175ed0),
        }
    };
    match theme {
        3 => {
            c.bg = rgb(0xe3f3f7);
            c.selected = rgb(0xcceaf2);
            c.line = rgb(0xd7eef4);
            c.primary = rgb(0x056c84);
            c.accent = c.primary;
            c.blue = rgb(0x03657e)
        }
        4 => {
            c.bg = rgb(0x20171c);
            c.card = rgb(0x35262d);
            c.selected = rgb(0x5b3446);
            c.line = rgb(0x503642);
            c.muted = rgb(0xd6b9c4);
            c.primary = rgb(0xad3861);
            c.accent = rgb(0xffb1c4)
        }
        5 => {
            c.bg = rgb(0x171819);
            c.card = rgb(0x28292b);
            c.line = rgb(0x393c42);
            c.primary = rgb(0x555e74);
            c.accent = rgb(0xc5cce0);
            c.selected = rgb(0x494e59)
        }
        6 => {
            c.bg = rgb(0x091730);
            c.card = rgb(0x12294c);
            c.line = rgb(0x1a3966);
            c.primary = rgb(0x265ed2);
            c.selected = rgb(0x21487d)
        }
        _ => {}
    }
    let control = c.line;
    let contrast = high_contrast();
    if contrast {
        c.ink = if dark { Color32::WHITE } else { Color32::BLACK };
        c.muted = c.ink;
        c.line = c.ink;
    }
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = c.bg;
    v.window_fill = c.card;
    v.extreme_bg_color = c.bg;
    v.override_text_color = Some(c.ink);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c.line);
    v.widgets.inactive.weak_bg_fill = control;
    v.widgets.inactive.bg_fill = control;
    v.widgets.hovered.bg_fill = c.selected;
    v.widgets.open.bg_fill = c.selected;
    v.widgets.open.weak_bg_fill = c.selected;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, c.accent);
    if contrast {
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c.ink);
    }
    v.widgets.hovered.weak_bg_fill = c.selected;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, c.accent);
    v.widgets.active.expansion = 0.;
    v.widgets.hovered.expansion = 0.;
    v.widgets.active.bg_fill = v.widgets.inactive.bg_fill;
    v.widgets.active.weak_bg_fill = v.widgets.inactive.weak_bg_fill;
    v.widgets.active.bg_stroke = v.widgets.inactive.bg_stroke;
    v.selection.bg_fill = c.selected;
    v.selection.stroke = Stroke::new(1.0_f32, c.accent);
    for widget in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = 9.into()
    }
    ctx.style_mut(|s| {
        s.visuals = v;
        s.scroll_animation = if motion {
            Default::default()
        } else {
            style::ScrollAnimation::none()
        };
        s.animation_time = if motion { 0.12 } else { 0. };
        s.spacing.item_spacing = vec2(8., 8.);
        s.spacing.button_padding = vec2(12., 6.);
        s.spacing.interact_size.y = 30.;
        for (style, size) in [
            (TextStyle::Body, 15.),
            (TextStyle::Button, 14.),
            (TextStyle::Heading, 21.),
            (TextStyle::Small, 13.),
        ] {
            s.text_styles.insert(style, FontId::proportional(size));
        }
    });
    c
}
fn high_contrast() -> bool {
    use windows_sys::Win32::UI::{Accessibility::*, WindowsAndMessaging::*};
    let mut hc = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        dwFlags: 0,
        lpszDefaultScheme: std::ptr::null_mut(),
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            (&mut hc as *mut HIGHCONTRASTW).cast(),
            0,
        ) != 0
            && hc.dwFlags & 1 != 0
    }
}

fn motion_enabled() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let mut enabled = 1i32;
    // Windows writes one BOOL synchronously.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    enabled != 0
}
