pub mod elevation;
pub mod notifications;
pub mod startup;
pub mod task;
pub mod tray;
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub mod icons;
