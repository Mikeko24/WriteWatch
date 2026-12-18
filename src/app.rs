use crate::{
    config::Config,
    database::{Command, Health, Update, Worker},
    models::*,
    system::tray::{Action, Tray},
    ui::theme,
    utils::time::*,
};
use chrono::{Days, Local, NaiveDate};
use eframe::egui::*;
use std::collections::HashSet;
#[derive(Clone, Copy, PartialEq, Hash)]
pub enum Page {
    Dashboard,
    History,
    Settings,
}
pub const RANGES: [(&str, i64, i64); 4] = [
    ("Last minute", 60, 1),
    ("Last hour", 3600, 60),
    ("24 hours", 86400, 1800),
    ("7 days", 604800, 10800),
];
pub struct App {
    pub reveal: crate::ui::reveal::Reveal,
    pub cfg: Config,
    pub page: Page,
    pub health: Health,
    pub notice: String,
    pub export_toast: Option<(std::path::PathBuf, std::time::Instant)>,
    pub preview: bool,
    pub range: usize,
    pub drives: Vec<String>,
    pub search: String,
    pub from: String,
    pub to: String,
    pub day: Option<NaiveDate>,
    pub calendar: Option<crate::ui::calendar::Calendar>,
    pub selected: Option<i64>,
    pub expanded: HashSet<String>,
    pub confirm: bool,
    pub report: Report,
    pub query: Option<Query>,
    pub logo: TextureHandle,
    worker: Worker,
    tray: Option<Tray>,
    pub requested: Option<Query>,
    pub pausing: bool,
    pub approval: Option<(bool, std::sync::mpsc::Receiver<Result<(), String>>)>,
    hide: bool,
    was_minimized: bool,
    exit: bool,
    anchor: i64,
}
impl App {
    pub fn new(ctx: Context, db: rusqlite::Connection, cfg: Config) -> Self {
        theme::fonts(&ctx);
        let data = crate::icon();
        let logo = ctx.load_texture(
            "WriteWatch",
            ColorImage::from_rgba_unmultiplied(
                [data.width as usize, data.height as usize],
                &data.rgba,
            ),
            TextureOptions::LINEAR,
        );
        let mut notice = String::new();
        let tray = if cfg!(test) {
            None
        } else {
            Tray::new(ctx.clone())
                .map_err(|e| notice = format!("Tray unavailable. {e}"))
                .ok()
        };
        let hide = cfg.hidden && tray.is_some();
        let worker = Worker::spawn(db, cfg.clone(), ctx);
        if cfg.auto {
            let _ = worker.send.send(Command::Toggle);
        }
        let today = Local::now().date_naive();
        Self {
            reveal: Default::default(),
            cfg,
            worker,
            tray,
            notice,
            export_toast: None,
            hide,
            was_minimized: false,
            logo,
            exit: false,
            anchor: now(),
            page: Page::Dashboard,
            health: Default::default(),
            preview: false,
            range: 0,
            drives: vec![],
            search: String::new(),
            from: (today - Days::new(6)).to_string(),
            to: today.to_string(),
            day: None,
            calendar: None,
            selected: None,
            expanded: Default::default(),
            confirm: false,
            report: Default::default(),
            query: None,
            requested: None,
            pausing: false,
            approval: None,
        }
    }
    pub fn send(&mut self, cmd: Command) {
        if self.worker.send.try_send(cmd).is_err() {
            self.notice = "Storage worker unavailable or busy. Retry or restart WriteWatch.".into();
            self.requested = None
        }
    }
    pub fn reset(&mut self) {
        self.selected = None;
        self.requested = None;
        self.anchor = now()
    }
    pub fn navigate(&mut self, page: Page) {
        self.page = page;
        self.calendar = None;
        self.reset()
    }
    pub fn toggle(&mut self) {
        if !self.pausing && !self.health.connecting && !self.preview {
            self.notice.clear();
            let was_running = self.health.running;
            self.send(Command::Toggle);
            if was_running && self.notice.is_empty() {
                self.pausing = true;
            }
        }
    }
    pub fn quit(&mut self, ctx: &Context) {
        self.exit = true;
        ctx.send_viewport_cmd(ViewportCommand::Close)
    }
    pub fn filter(&self) -> Option<Query> {
        let history = self.page == Page::History;
        let (start, end, width) = if history {
            let (a, b) = if let Some(d) = self.day {
                (d, d)
            } else {
                (
                    self.from.parse::<NaiveDate>().ok()?,
                    self.to.parse::<NaiveDate>().ok()?,
                )
            };
            if b < a || b.signed_duration_since(a).num_days() > 3650 {
                return None;
            }
            let start = midnight(a);
            let end = midnight(b.succ_opt()?);
            (start, end, (((end - start) / 48 / 60).max(1)) * 60)
        } else {
            let (_, span, width) = RANGES[self.range];
            let current = if self.preview || self.selected.is_some() {
                self.anchor
            } else if self.range == 0 && self.health.running && self.health.last > 0 {
                self.health.last + 1
            } else {
                now()
            };
            let end = if self.range == 0 {
                current
            } else {
                floor(current, 60) + 60
            };
            (end - span, end, width)
        };
        Some(Query {
            start,
            end,
            width,
            drives: self.drives.clone(),
            search: if history {
                self.search.clone()
            } else {
                String::new()
            },
            selected: self.selected,
            preview: self.preview,
        })
    }
    pub fn select(&mut self, t: i64) {
        if let Some(q) = &self.query {
            self.anchor = q.end - 1;
        }
        self.selected = if self.selected == Some(t) {
            None
        } else {
            Some(t)
        }
    }
    pub fn request_approval(&mut self, ctx: Context, enabled: bool) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.approval = Some((enabled, rx));
        std::thread::spawn(move || {
            let result = crate::system::task::request_configure(enabled).map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }

    fn poll(&mut self, ctx: &Context) {
        if let Some((enabled, rx)) = &self.approval {
            use std::sync::mpsc::TryRecvError;
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {}
                result => {
                    match result {
                        Ok(Ok(())) => {
                            self.cfg.persistent_approval = *enabled;
                            self.send(Command::Settings(self.cfg.clone()));
                        }
                        Ok(Err(e)) => self.notice = e,
                        Err(_) => self.notice = "Approval setup interrupted".into(),
                    }
                    self.approval = None;
                }
            }
        }
        while let Ok(update) = self.worker.receive.try_recv() {
            match update {
                Update::Health(h) => {
                    if !h.running {
                        self.pausing = false;
                    }
                    if let Some(tray) = &self.tray
                        && h.running != self.health.running
                    {
                        tray.status(h.running)
                    }
                    if h.last != self.health.last
                        && self.page != Page::Settings
                        && !self.preview
                        && self.selected.is_none()
                    {
                        self.requested = None
                    }
                    self.health = h
                }
                Update::Exported(path) => {
                    self.export_toast = Some((path, std::time::Instant::now()))
                }
                Update::Notice(s) => {
                    self.notice = s;
                    self.requested = self.filter();
                    self.pausing = false;
                }
                Update::Report(q, r) => {
                    if self.requested.as_ref() == Some(&q) {
                        self.query = Some(q);
                        self.report = r
                    }
                }
            }
        }
        while let Some(action) = self
            .tray
            .as_ref()
            .and_then(|tray| tray.events.try_recv().ok())
        {
            match action {
                Action::Exit => self.quit(ctx),
                Action::Toggle => {
                    if self.preview {
                        self.preview = false;
                        self.reset()
                    }
                    self.toggle()
                }
                other => {
                    match other {
                        Action::History => self.navigate(Page::History),
                        Action::Settings => self.navigate(Page::Settings),
                        _ => {}
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
            }
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        #[cfg(feature = "qa")]
        crate::qa::check_state(self, ctx);
        #[cfg(feature = "qa")]
        crate::qa::screenshot(ctx);
        let (close, minimized) = ctx.input(|i| {
            (
                i.viewport().close_requested(),
                i.viewport().minimized == Some(true),
            )
        });
        if self.tray.is_some() && !self.exit {
            if close && self.cfg.close {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.hide = true
            }
            if minimized && !self.was_minimized && self.cfg.minimize {
                self.hide = true
            }
            if self.hide {
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                self.hide = false;
            }
        }
        self.was_minimized = minimized;
        if minimized && !close && !self.exit {
            return;
        }
        let original = self.cfg.clone();
        self.render(ctx);
        if self.cfg.disable_animations != original.disable_animations {
            ctx.clear_animations();
        }
        if self.cfg != original {
            if self.cfg.startup != original.startup
                && let Err(e) = crate::system::startup::set(self.cfg.startup)
            {
                self.cfg.startup = original.startup;
                self.notice = e.to_string()
            }
            self.send(Command::Settings(self.cfg.clone()));
            ctx.request_repaint()
        }
        if self.page != Page::Settings
            && let Some(q) = self.filter()
            && self.requested.as_ref() != Some(&q)
        {
            self.requested = Some(q.clone());
            self.send(Command::Query(q))
        }
    }
}
