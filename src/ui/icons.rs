//! Glyphs from lucide-static 0.468.0 (assets/lucide-LICENSE.txt).
use eframe::egui::*;

pub const ACTIVITY: &str = "\u{e038}";
pub const BELL: &str = "\u{e05d}";
pub const DATABASE: &str = "\u{e0b1}";
pub const FILTER: &str = "\u{e464}";
pub const PALETTE: &str = "\u{e1dc}";
pub const POWER: &str = "\u{e143}";
pub const HEALTH: &str = "\u{e1fe}";
pub const CALENDAR: &str = "\u{e2b8}";
pub const CHART: &str = "\u{e2a2}";
pub const HISTORY: &str = "\u{e1f4}";
pub const SETTINGS: &str = "\u{e157}";
pub const DOWN: &str = "\u{e071}";
pub const LEFT: &str = "\u{e072}";
pub const RIGHT: &str = "\u{e073}";
pub const CLOSE: &str = "\u{e1b1}";

pub fn family() -> FontFamily {
    FontFamily::Name("Lucide".into())
}
pub fn text(icon: &str, size: f32) -> RichText {
    RichText::new(icon).font(FontId::new(size, family()))
}
pub fn paint(p: &Painter, center: Pos2, icon: &str, size: f32, color: Color32) {
    p.text(
        center,
        Align2::CENTER_CENTER,
        icon,
        FontId::new(size, family()),
        color,
    );
}
pub fn with_label(icon: &str, label: &str, first: bool) -> WidgetText {
    let icon = text(icon, 15.);
    let label = RichText::new(label);
    let parts = if first { [icon, label] } else { [label, icon] };
    let mut job = text::LayoutJob::default();
    for (index, part) in parts.into_iter().enumerate() {
        part.append_to(
            &mut job,
            &Style::default(),
            FontSelection::Default,
            Align::Center,
        );
        job.sections.last_mut().unwrap().leading_space = index as f32 * 5.;
    }
    job.into()
}
