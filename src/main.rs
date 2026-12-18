#![windows_subsystem = "windows"]
mod app;
mod config;
mod database;
mod error;
mod models;
mod monitor;
mod preview;
#[cfg(feature = "qa")]
mod qa;
mod system;
mod ui;
mod utils;
use eframe::egui::*;
fn icon() -> IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/writewatch.png"))
        .expect("embedded PNG")
}
fn main() -> std::process::ExitCode {
    if let Err(error) = run() {
        if !std::env::args()
            .any(|a| a == "--collector" || (cfg!(feature = "qa") && a == "--verify-etw"))
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
            let message = system::wide(&format!(
                "WriteWatch could not start. Check your settings and history directory.\n\n{error}"
            ));
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    message.as_ptr(),
                    system::wide("WriteWatch").as_ptr(),
                    MB_ICONERROR,
                );
            }
        }
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
fn run() -> error::Result<()> {
    #[cfg(feature = "qa")]
    if qa::lifecycle() {
        std::panic::set_hook(Box::new(|p| {
            let _ = std::fs::write("target/panic.txt", p.to_string());
        }));
    }
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--collector") {
        let parent = args.next().ok_or("Missing parent PID")?.parse()?;
        let owner = if args.next().as_deref() == Some("--owner") {
            args.next()
        } else {
            None
        };
        return monitor::collector::helper(parent, owner.as_deref());
    }
    let mut setup = std::env::args().skip(1);
    if setup.next().as_deref() == Some("--task-setup") {
        let enabled = setup.next().as_deref() == Some("enable");
        let parent = setup.next().ok_or("Missing parent PID")?.parse()?;
        return system::task::configure(enabled, parent);
    }
    #[cfg(feature = "qa")]
    if std::env::args().any(|a| a == "--verify-etw") {
        let result = qa::verify();
        std::fs::write("target/etw-check.txt", format!("{result:?}"))?;
        return result;
    }
    #[cfg(feature = "qa")]
    if let Some(file) = qa::scene() {
        let mut db = rusqlite::Connection::open_in_memory()?;
        database::schema::migrate(&mut db)?;
        let options = eframe::NativeOptions {
            viewport: ViewportBuilder::default().with_inner_size(if file.contains("compact") {
                [760., 570.]
            } else {
                [1170., 860.]
            }),
            ..Default::default()
        };
        eframe::run_native(
            "WriteWatch QA",
            options,
            Box::new(move |cc| {
                let mut app = app::App::new(cc.egui_ctx.clone(), db, Default::default());
                qa::prepare(&mut app, &file);
                Ok(Box::new(app))
            }),
        )
        .map_err(|e| e.to_string())?;
        return Ok(());
    }
    if !system::tray::single_instance() {
        return Ok(());
    }
    #[cfg(feature = "qa")]
    let (db, cfg) = if qa::lifecycle() {
        let mut db = rusqlite::Connection::open_in_memory()?;
        database::schema::migrate(&mut db)?;
        (
            db,
            config::Config {
                auto: true,
                ..Default::default()
            },
        )
    } else {
        database::open()?
    };
    #[cfg(not(feature = "qa"))]
    let (db, cfg) = database::open()?;
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1170., 860.])
            .with_min_inner_size([760., 570.])
            .with_icon(icon()),
        ..Default::default()
    };
    eframe::run_native(
        "WriteWatch",
        opts,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc.egui_ctx.clone(), db, cfg)))),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
#[cfg(test)]
#[path = "../tests/regression.rs"]
mod regression;
