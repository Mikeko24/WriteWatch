//! Storage commands and snapshots exchanged with the UI. Only the worker owns SQLite after startup.
pub mod history;
pub mod retention;
pub mod schema;
mod worker;
use crate::{
    config::{Config, directory},
    error::Result,
    models::*,
    monitor::{collector, volumes},
    system::notifications::Alerts,
    utils::time::now,
};
use rusqlite::Connection;
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    time::Duration,
};
pub enum Command {
    Toggle,
    Query(Query),
    Settings(Config),
    Clear,
    Export(Query),
    Exit,
}
#[derive(Default, Clone)]
pub struct Health {
    pub started: i64,
    pub last: i64,
    pub lost: u64,
    pub running: bool,
    pub connecting: bool,
    pub size: u64,
    pub status: String,
    pub volumes: Vec<(String, String, u64)>,
    pub recent: u64,
    // Last 16 one-second write totals, oldest first. None marks missing data.
    pub activity: [Option<u64>; 16],
    pub complete: u64,
    pub observed: u64,
    pub icons: std::collections::HashMap<String, eframe::egui::TextureHandle>,
}
pub enum Update {
    Report(Query, Report),
    Health(Health),
    Notice(String),
    Exported(std::path::PathBuf),
}
pub struct Worker {
    pub send: SyncSender<Command>,
    pub receive: Receiver<Update>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.send.send(Command::Exit);
        while self.receive.recv().is_ok() {}
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
pub fn open() -> Result<(Connection, Config)> {
    std::fs::create_dir_all(directory())?;
    let mut db = Connection::open(directory().join("history.db"))?;
    schema::migrate(&mut db)?;
    let path = directory().join("settings.json");
    let mut cfg: Config = if path.exists() {
        serde_json::from_slice(&std::fs::read(path)?)?
    } else if schema::exists(&db, "settings")? {
        db.query_row(
            "SELECT dark,unit,excluded FROM settings WHERE id=1",
            [],
            |r| {
                Ok(Config {
                    theme: if r.get(0)? { 2 } else { 1 },
                    unit: r.get(1)?,
                    excluded: r.get(2)?,
                    ..Default::default()
                })
            },
        )
        .unwrap_or_default()
    } else {
        Config::default()
    };
    cfg.unit = cfg.unit.min(4);
    cfg.theme = cfg.theme.min(6);
    cfg.days = cfg.days.clamp(1, 3650);
    cfg.refresh = cfg.refresh.clamp(1, 5);
    Ok((db, cfg))
}
impl Worker {
    pub fn spawn(db: Connection, config: Config, ctx: eframe::egui::Context) -> Self {
        let (send, commands) = mpsc::sync_channel(32);
        let (tx, receive) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            let notify = |update| {
                let _ = tx.send(update);
                ctx.request_repaint();
            };
            if let Err(e) = worker::run(db, config, commands, &notify, &ctx) {
                notify(Update::Health(Health {
                    status: format!("Database stopped: {e}"),
                    ..Default::default()
                }));
                notify(Update::Notice(format!(
                    "Storage stopped. Check available space and restart WriteWatch. {e}"
                )))
            }
        });
        Self {
            send,
            receive,
            thread: Some(thread),
        }
    }
}
