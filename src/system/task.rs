//! Opt-in, per-user Task Scheduler entry for the fixed collector executable.
use crate::error::Result;
use std::{
    hash::{Hash, Hasher},
    process::Command,
};

fn name() -> Result<String> {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    std::env::current_exe()?
        .to_string_lossy()
        .to_lowercase()
        .hash(&mut hash);
    Ok(format!("WriteWatchCollector-{:016x}", hash.finish()))
}

pub fn collector_path() -> Result<std::path::PathBuf> {
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    std::env::current_exe()?
        .to_string_lossy()
        .to_lowercase()
        .hash(&mut hash);
    Ok(
        std::path::PathBuf::from(std::env::var_os("ProgramFiles").ok_or("Missing ProgramFiles")?)
            .join("WriteWatchCollector")
            .join(format!("Collector-{:016x}.exe", hash.finish())),
    )
}

fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn run_script(script: &str) -> Result<()> {
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x08000000)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "Task Scheduler: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(())
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

pub fn configure(enabled: bool, parent: u32) -> Result<()> {
    if !unsafe { crate::system::elevation::same_user(parent) } {
        return Err("Collector task setup requires approval by the same Windows account.".into());
    }
    let name = quoted(&name()?);
    let owner = std::env::current_exe()?;
    let protected = collector_path()?;
    if enabled {
        std::fs::create_dir_all(protected.parent().ok_or("Missing collector directory")?)?;
        std::fs::copy(&owner, &protected)?;
    }
    let exe = quoted(&protected.to_string_lossy());
    let arguments = quoted(&format!(
        "--collector $(Arg0) --owner \"{}\"",
        owner.display()
    ));
    let script = if enabled {
        format!(
            r#"
$ErrorActionPreference = 'Stop'
$service = New-Object -ComObject Schedule.Service
$service.Connect()
$root = $service.GetFolder('\')
$task = $service.NewTask(0)
$task.RegistrationInfo.Description = 'WriteWatch elevated ETW collector; starts only when WriteWatch requests monitoring.'
$task.Principal.UserId = [Security.Principal.WindowsIdentity]::GetCurrent().Name
$task.Principal.LogonType = 3
$task.Principal.RunLevel = 1
$task.Settings.AllowDemandStart = $true
$task.Settings.ExecutionTimeLimit = 'PT0S'
$task.Settings.MultipleInstances = 0
$action = $task.Actions.Create(0)
$action.Path = {exe}
$action.Arguments = {arguments}
$null = $root.RegisterTaskDefinition({name}, $task, 6, $null, $null, 3, $null)
"#
        )
    } else {
        format!(
            r#"
$ErrorActionPreference = 'Stop'
$service = New-Object -ComObject Schedule.Service
$service.Connect()
$root = $service.GetFolder('\')
try {{ $root.DeleteTask({name}, 0) }} catch {{ if ($_.Exception.HResult -ne -2147024894) {{ throw }} }}
"#
        )
    };
    run_script(&script)?;
    if !enabled && protected.exists() {
        // Windows can keep the image locked until an active collection ends.
        let _ = std::fs::remove_file(protected);
    }
    Ok(())
}

// Approval belongs to one executable path. A moved portable build can
// share settings with the original without having a task of its own.
pub fn run(parent: u32) -> Result<Option<u32>> {
    let name = quoted(&name()?);
    let exe = quoted(&collector_path()?.to_string_lossy());
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$service = New-Object -ComObject Schedule.Service
$service.Connect()
try {{ $task = $service.GetFolder('\').GetTask({name}) }}
catch {{
    if ($_.Exception.HResult -eq -2147024894) {{ exit 42 }}
    throw
}}
$action = $task.Definition.Actions.Item(1)
if ($action.Path -ne {exe} -or
    $task.Definition.Principal.RunLevel -ne 1) {{ throw 'Collector task does not match WriteWatch.' }}
$running = $task.Run('{parent}')
if ($running.EnginePID -le 0) {{ throw 'Collector task did not start a process.' }}
[Console]::Out.WriteLine($running.EnginePID)
"#
    );
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x08000000)
        .output()?;
    scheduled_pid(output.status.code(), &output.stdout)
}

fn scheduled_pid(code: Option<i32>, stdout: &[u8]) -> Result<Option<u32>> {
    match code {
        Some(42) => Ok(None),
        Some(0) => {
            let pid = String::from_utf8_lossy(stdout).trim().parse::<u32>()?;
            if pid == 0 { return Err("Collector returned an invalid process ID.".into()); }
            Ok(Some(pid))
        }
        _ => Err("Windows could not start the saved collector. Turn Remember collector approval off and back on in Settings to repair it.".into()),
    }
}

#[test]
fn missing_task_uses_normal_approval_only_for_missing_registration() {
    assert_eq!(scheduled_pid(Some(42), b"").unwrap(), None);
    assert_eq!(scheduled_pid(Some(0), b"1234\r\n").unwrap(), Some(1234));
    assert!(scheduled_pid(Some(1), b"").is_err());
    assert!(scheduled_pid(Some(0), b"0").is_err());
}

pub fn request_configure(enabled: bool) -> Result<()> {
    use super::wide;
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        UI::Shell::{
            SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
        },
    };
    let exe = wide(&std::env::current_exe()?.to_string_lossy());
    let args = wide(&format!(
        "--task-setup {} {}",
        if enabled { "enable" } else { "disable" },
        std::process::id()
    ));
    let verb = wide("runas");
    unsafe {
        let mut launch: SHELLEXECUTEINFOW = std::mem::zeroed();
        launch.cbSize = std::mem::size_of_val(&launch) as u32;
        launch.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        launch.lpVerb = verb.as_ptr();
        launch.lpFile = exe.as_ptr();
        launch.lpParameters = args.as_ptr();
        if ShellExecuteExW(&mut launch) == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        WaitForSingleObject(launch.hProcess, INFINITE);
        let mut code = 1;
        let ok = GetExitCodeProcess(launch.hProcess, &mut code) != 0 && code == 0;
        CloseHandle(launch.hProcess);
        if !ok {
            return Err("Unable to configure the collector task. Use the same administrator account as WriteWatch.".into());
        }
    }
    Ok(())
}
