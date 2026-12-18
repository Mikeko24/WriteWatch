use windows_sys::Win32::Storage::FileSystem::*;
pub fn drive(path: &str) -> &str {
    if path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic() {
        &path[..2]
    } else {
        "Unknown"
    }
}
pub fn resolve(path: String, map: &[(String, String)]) -> String {
    for (prefix, letter) in map {
        if let Some(rest) = path.strip_prefix(prefix) {
            return format!("{letter}{rest}");
        }
    }
    path.strip_prefix(r"\??\").unwrap_or(&path).to_string()
}
pub fn devices() -> Vec<(String, String)> {
    let mut map = Vec::new();
    for c in 'A'..='Z' {
        let mut buf = [0; 1024];
        if unsafe { QueryDosDeviceW([c as u16, 58, 0].as_ptr(), buf.as_mut_ptr(), 1024) } > 0 {
            map.push((decode(&buf) + "\\", format!("{c}:\\")))
        }
    }
    map
}
fn decode(buf: &[u16]) -> String {
    String::from_utf16_lossy(buf.split(|&v| v == 0).next().unwrap_or_default())
}
pub fn list() -> Vec<(String, String, u64)> {
    let mut out = vec![];
    for c in 'A'..='Z' {
        let root = [c as u16, 58, 92, 0];
        let mut label = [0; 256];
        let (mut size, mut free) = (0, 0);
        unsafe {
            if !matches!(GetDriveTypeW(root.as_ptr()), 2 | 3) {
                continue;
            }
            GetVolumeInformationW(
                root.as_ptr(),
                label.as_mut_ptr(),
                256,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            );
            GetDiskFreeSpaceExW(root.as_ptr(), std::ptr::null_mut(), &mut size, &mut free);
        }
        out.push((
            format!("{c}:"),
            decode(&label),
            (size - free) * 100 / size.max(1),
        ))
    }
    out
}
