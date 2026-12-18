use super::wide;
use windows_sys::Win32::System::Registry::*;
pub fn set(enabled: bool) -> crate::error::Result<()> {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let name = wide("WriteWatchRust");
    let exe = wide(&format!("\"{}\"", std::env::current_exe()?.display()));
    let result = unsafe {
        if enabled {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                exe.as_ptr().cast(),
                (exe.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
        }
    };
    if result != 0 && (enabled || result != 2) {
        return Err(std::io::Error::from_raw_os_error(result as i32).into());
    }
    Ok(())
}
