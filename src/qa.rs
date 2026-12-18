//! Optional release checks. The screenshot path uses an in-memory database.
use crate::{
    app::{App, Page},
    error::Result,
    monitor::collector,
};
pub fn scene() -> Option<String> {
    std::env::var("WRITEWATCH_SCREENSHOT").ok()
}
pub fn prepare(app: &mut App, file: &str) {
    app.cfg.theme = crate::ui::theme::THEMES
        .iter()
        .position(|name| file.contains(&name.to_lowercase()))
        .unwrap_or(2);
    app.preview = !file.contains("empty") && !file.contains("dialog");
    app.range = 1;
    if file.contains("history") {
        app.page = Page::History;
        if file.contains("toast") {
            app.export_toast = Some((
                "WriteWatch-20261218-130825.csv".into(),
                std::time::Instant::now(),
            ));
        }
        if file.contains("calendar") {
            app.open_calendar();
        }
    }
    if file.contains("settings") || file.contains("dialog") {
        app.page = Page::Settings
    }
    if file.contains("expanded") {
        app.expanded.insert("msedge.exe".into());
    }
    app.confirm = file.contains("dialog");
    let q = app.filter().unwrap();
    if app.preview {
        app.report = crate::preview::report(&q)
    }
    app.query = Some(q);
}
pub fn verify() -> Result<()> {
    use std::{os::windows::process::CommandExt, process::Command, time::Duration};
    let mut rx = collector::start(std::env::args().any(|arg| arg == "--saved-task"));
    let ready = rx.samples.recv_timeout(Duration::from_secs(40))??;
    assert_eq!(ready.t, 0);
    let path = std::env::temp_dir().join(format!("WriteWatch-test-{}.bin", std::process::id()));
    const WRITE_FIXTURE: &str = r#"
        $file=[IO.File]::Open($env:WRITEWATCH_TEST,'CreateNew','Write')
        try {
            $file.Write([byte[]]::new(1048576),0,1048576)
            $file.Flush($true)
        } finally {
            $file.Dispose()
        }
        Start-Sleep 5
    "#;
    let mut child = Command::new("powershell.exe")
        .creation_flags(0x08000000)
        .env("WRITEWATCH_TEST", &path)
        .args(["-NoProfile", "-Command", WRITE_FIXTURE])
        .spawn()?;
    let mut bytes = 0;
    let mut diagnostics = Vec::new();
    for _ in 0..8 {
        let sample = rx.samples.recv_timeout(Duration::from_secs(8))??;
        for w in sample.writes {
            if w.pid == child.id() && w.bytes >= 1048576 {
                diagnostics.push(format!("{} {} {}", w.app, w.path, w.bytes))
            }
            if w.pid == child.id()
                && w.path.eq_ignore_ascii_case(&path.to_string_lossy())
                && w.app.eq_ignore_ascii_case("powershell.exe")
            {
                bytes += w.bytes
            }
        }
    }
    rx.command(1)?;
    while let Ok(Ok(sample)) = rx.samples.recv_timeout(Duration::from_secs(5)) {
        if sample.t == -1 {
            break;
        }
    }
    drop(rx);
    if child.wait()?.success() {
        std::fs::remove_file(&path)?;
    }
    if bytes != 1048576 {
        return Err(format!(
            "Expected 1048576 bytes from powershell.exe at {}, matched {bytes} {diagnostics:?}",
            path.display()
        )
        .into());
    }
    Ok(())
}
pub fn lifecycle() -> bool {
    std::env::args().any(|a| a == "--verify-lifecycle")
}
pub fn check_state(app: &mut App, ctx: &eframe::egui::Context) {
    use std::{
        io::Write,
        sync::atomic::{AtomicUsize, Ordering},
        time::Duration,
    };
    static STAGE: AtomicUsize = AtomicUsize::new(0);
    if !lifecycle() {
        return;
    }
    ctx.request_repaint_after(Duration::from_millis(500));
    let stage = STAGE.load(Ordering::Relaxed);
    let h = &app.health;
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("target/lifecycle.log")
        .unwrap();
    let _ = writeln!(
        log,
        "{} stage={stage} running={} last={} lost={} minimized={:?} {}",
        crate::utils::time::now(),
        h.running,
        h.last,
        h.lost,
        ctx.input(|i| i.viewport().minimized),
        app.notice
    );
    if stage == 4 {
        let _ = writeln!(
            log,
            "total={} buckets={}",
            app.report.total,
            app.report.buckets.len()
        );
    }
    let elapsed = h.last - h.started;
    match stage {
        0 if h.running && elapsed >= 9 => {
            STAGE.store(1, Ordering::Relaxed);
            app.toggle()
        }
        1 if !h.connecting && !h.running => {
            STAGE.store(2, Ordering::Relaxed);
            app.toggle()
        }
        2 if h.running && elapsed >= 2 => {
            STAGE.store(3, Ordering::Relaxed);
            app.toggle()
        }
        3 if !h.running => {
            app.range = 1;
            app.reset();
            STAGE.store(4, Ordering::Relaxed);
        }
        4 if app.report.writers.values().any(|w| {
            w.files
                .iter()
                .any(|(p, v)| p.ends_with("WriteWatch-lifecycle-test.bin") && v.0 >= 1048576)
        }) =>
        {
            let _ = writeln!(log, "PASS persisted bytes {}", app.report.total);
            app.quit(ctx)
        }
        _ => {}
    }
}

pub fn screenshot(ctx: &eframe::egui::Context) {
    use eframe::egui::*;
    let Some(file) = scene() else { return };
    ctx.request_repaint();
    if ctx.cumulative_pass_nr() == 6 {
        ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
    }
    ctx.input(|i| {
        for event in &i.events {
            if let Event::Screenshot { image, .. } = event {
                let rgba: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                image::save_buffer(
                    &file,
                    &rgba,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
                std::process::exit(0)
            }
        }
    });
}
