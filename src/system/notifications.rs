use crate::{config::Config, database::Health, utils::time::now};
use windows_sys::{Win32::UI::Shell::*, core::GUID};
// Windows binds an unsigned notification icon to its executable path. Give an installed
// copy and a portable copy separate, stable identities, including during QA.
pub fn tray_id() -> u128 {
    let path = std::env::current_exe().unwrap_or_default();
    let hash = path
        .to_string_lossy()
        .to_lowercase()
        .bytes()
        .fold(0xcbf29ce484222325u64, |state, byte| {
            (state ^ u64::from(byte)).wrapping_mul(0x100000001b3)
        });
    0x968cad52_592f_42a7_8000_000000000000 | u128::from(hash & 0x3fff_ffff_ffff_ffff)
}
#[derive(Default)]
pub struct Alerts {
    last: i64,
}
impl Alerts {
    pub fn check(&mut self, cfg: &Config, h: &Health) {
        if !cfg.alerts || now() - self.last < (cfg.cooldown.min(1440) * 60) as i64 {
            return;
        }
        let message = if h.recent >= cfg.write_mb.saturating_mul(1_000_000) {
            format!("{} MB written in one second", h.recent / 1_000_000)
        } else if let Some((letter, _, used)) = h.volumes.iter().find(|v| v.2 >= cfg.usage) {
            format!("{letter} is {used}% full")
        } else {
            return;
        };
        let mut icon = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            uFlags: NIF_INFO | NIF_GUID,
            guidItem: GUID::from_u128(tray_id()),
            dwInfoFlags: NIIF_INFO,
            ..unsafe { std::mem::zeroed() }
        };
        for (dst, ch) in icon.szInfo.iter_mut().zip(message.encode_utf16()) {
            *dst = ch
        }
        for (dst, ch) in icon.szInfoTitle.iter_mut().zip("WriteWatch".encode_utf16()) {
            *dst = ch
        }
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &icon);
        }
        self.last = now()
    }
}
