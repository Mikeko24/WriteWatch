//! Resolve icons only for a matching live PID. Never open a path from historical data.
use crate::monitor::process;
use eframe::egui::ColorImage;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{Shell::ExtractIconExW, WindowsAndMessaging::*},
};

pub fn load(pid: u32, app: &str) -> Option<ColorImage> {
    let path = process::image(pid)?;
    if !path.ends_with(&format!(r"\{app}")) || path.get(1..3) != Some(r":\") {
        return None;
    }
    let mut icon = null_mut();
    // The bitmap has a top-down, 32-bit BGRA layout. Keep the DIB alive until pixels are copied.
    unsafe {
        if ExtractIconExW(super::wide(&path).as_ptr(), 0, &mut icon, null_mut(), 1) != 1
            || icon.is_null()
        {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = 32;
        info.bmiHeader.biHeight = -32;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut result = None;
        if !bitmap.is_null() && !dc.is_null() && !bits.is_null() {
            let old = SelectObject(dc, bitmap);
            std::ptr::write_bytes(bits.cast::<u8>(), 0, 4096);
            if DrawIconEx(dc, 0, 0, icon, 32, 32, 0, null_mut(), DI_NORMAL) != 0 {
                GdiFlush();
                let pixels = std::slice::from_raw_parts_mut(bits.cast::<u8>(), 4096);
                for pixel in pixels.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2)
                }
                if pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0) {
                    result = Some(ColorImage::from_rgba_premultiplied([32, 32], pixels));
                }
            }
            SelectObject(dc, old);
        }
        DeleteObject(bitmap);
        DeleteDC(dc);
        DestroyIcon(icon);
        result
    }
}
