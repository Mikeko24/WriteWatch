use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::*};
pub const UNKNOWN: &str = "System / unattributed";
pub fn image(pid: u32) -> Option<String> {
    if pid <= 4 || pid == u32::MAX {
        return None;
    }
    // A limited query handle avoids requesting access to process memory.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0; 32768];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(handle);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..n as usize]))
    }
}
pub fn name(pid: u32) -> String {
    image(pid)
        .and_then(|p| p.rsplit('\\').next().map(str::to_owned))
        .unwrap_or_else(|| UNKNOWN.into())
}
