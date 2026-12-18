//! The helper sends samples and treats any incoming byte as a stop request.
use super::wide;
use crate::error::Result;
use std::{
    fs::{File, OpenOptions},
    os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle},
    },
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{Pipes::*, Threading::*},
    UI::Shell::*,
};
fn pipe(pid: u32) -> String {
    format!(r"\\.\pipe\WriteWatchRust-{pid}")
}
pub fn connect(parent: u32, owner: Option<&str>) -> Result<File> {
    let current = std::env::current_exe()?;
    let expected = owner.unwrap_or_else(|| current.to_str().unwrap_or_default());
    let started = Instant::now();
    let file = loop {
        match OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION)
            .open(pipe(parent))
        {
            Ok(file) => break file,
            Err(error) if started.elapsed() < Duration::from_secs(10) => {
                let _ = error;
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(error) => return Err(error.into()),
        }
    };
    let mut server = 0;
    unsafe {
        if GetNamedPipeServerProcessId(file.as_raw_handle(), &mut server) == 0
            || server != parent
            || crate::monitor::process::image(parent)
                .is_none_or(|image| !image.eq_ignore_ascii_case(expected))
            || !same_user(parent)
        {
            return Err("Unexpected pipe owner".into());
        }
    }
    Ok(file)
}
pub(crate) unsafe fn same_user(pid: u32) -> bool {
    use windows_sys::Win32::Security::*;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut tokens = [null_mut(); 2];
        let mut users = [[0usize; 128]; 2];
        let mut size = 0;
        let ok = [process, GetCurrentProcess()]
            .iter()
            .enumerate()
            .all(|(i, h)| {
                OpenProcessToken(*h, TOKEN_QUERY, &mut tokens[i]) != 0
                    && GetTokenInformation(
                        tokens[i],
                        TokenUser,
                        users[i].as_mut_ptr().cast(),
                        std::mem::size_of_val(&users[i]) as u32,
                        &mut size,
                    ) != 0
            });
        CloseHandle(process);
        for h in tokens {
            if !h.is_null() {
                CloseHandle(h);
            }
        }
        let sid = |i: usize| (*(users[i].as_ptr().cast::<TOKEN_USER>())).User.Sid;
        ok && EqualSid(sid(0), sid(1)) != 0
    }
}
pub fn launch(persistent_approval: bool) -> Result<File> {
    let pid = std::process::id();
    let name = wide(&pipe(pid));
    let exe = wide(&std::env::current_exe()?.to_string_lossy());
    let args = wide(&format!("--collector {pid}"));
    let verb = wide("runas");
    unsafe {
        let handle = CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            65536,
            0,
            std::ptr::null(),
        );
        if handle == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error().into());
        }
        let file = File::from_raw_handle(handle);
        let scheduled_pid = if persistent_approval {
            crate::system::task::run(pid)?
        } else {
            None
        };
        let mut process = null_mut();
        let child = if let Some(pid) = scheduled_pid {
            pid
        } else {
            let mut launch: SHELLEXECUTEINFOW = std::mem::zeroed();
            launch.cbSize = std::mem::size_of_val(&launch) as u32;
            launch.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
            launch.lpVerb = verb.as_ptr();
            launch.lpFile = exe.as_ptr();
            launch.lpParameters = args.as_ptr();
            if ShellExecuteExW(&mut launch) == 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            process = launch.hProcess;
            GetProcessId(process)
        };
        let start = Instant::now();
        let mut client = 0;
        while start.elapsed() < Duration::from_secs(10) {
            let connected = ConnectNamedPipe(handle, null_mut()) != 0 || match GetLastError() {
                ERROR_PIPE_CONNECTED => true,
                ERROR_PIPE_LISTENING => false,
                ERROR_NO_DATA => return Err("Collector exited before startup completed. Check for an existing WriteWatch ETW session or restart Windows to clear a leftover trace.".into()),
                code => return Err(std::io::Error::from_raw_os_error(code as i32).into()),
            };
            // PIPE_NOWAIT can report success when it starts listening.
            // Only a nonzero client PID is evidence of a peer.
            client = 0;
            if connected && GetNamedPipeClientProcessId(handle, &mut client) != 0 && client != 0 {
                break;
            }
            client = 0;
            if process.is_null() {
                // An unelevated app may lack SYNCHRONIZE on the elevated task.
                std::thread::sleep(Duration::from_millis(40));
            } else if WaitForSingleObject(process, 40) != WAIT_TIMEOUT {
                break;
            }
        }
        if !process.is_null() {
            CloseHandle(process);
        }
        let trusted_client = crate::system::task::collector_path().unwrap_or_default();
        if client == 0
            || child != client
            || (scheduled_pid.is_some()
                && (crate::monitor::process::image(client).is_none_or(|path| {
                    !path.eq_ignore_ascii_case(&trusted_client.to_string_lossy())
                }) || !same_user(client)))
        {
            return Err(format!("Collector did not connect (helper PID {child}, pipe client PID {client}). Check that the saved collector task is current and uses this Windows account.").into());
        }
        if SetNamedPipeHandleState(handle, &PIPE_WAIT, std::ptr::null(), std::ptr::null()) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(file)
    }
}
