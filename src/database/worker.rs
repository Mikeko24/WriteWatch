//! Serialize collection, retention and reports so a query sees either pending or committed samples exactly once.
use super::*;
pub(super) fn run(
    db: Connection,
    cfg: Config,
    commands: Receiver<Command>,
    notify: &impl Fn(Update),
    ctx: &eframe::egui::Context,
) -> Result<()> {
    run_session(db, cfg, commands, notify, ctx, None)
}

fn run_session(
    mut db: Connection,
    mut cfg: Config,
    commands: Receiver<Command>,
    notify: &impl Fn(Update),
    ctx: &eframe::egui::Context,
    mut source: Option<collector::Session>,
) -> Result<()> {
    let mut health = Health {
        status: "SQLite connected".into(),
        ..Default::default()
    };
    let mut alerts = Alerts::default();
    let mut checked = std::collections::HashSet::new();
    let mut paused = false;
    let mut pending = Vec::new();
    let mut rolling = VecDeque::new();
    let mut maintenance = 0;
    let mut last_health = 0;
    let own_folder = directory().to_string_lossy().to_lowercase() + r"\";
    loop {
        let command = commands.recv_timeout(Duration::from_millis(if source.is_some() {
            180
        } else {
            1500
        }));
        let exit = matches!(
            command,
            Ok(Command::Exit) | Err(mpsc::RecvTimeoutError::Disconnected)
        );
        let mut refresh = false;
        let stopping =
            source.is_some() && !paused && (exit || matches!(command, Ok(Command::Toggle)));
        if let Some(session) = &mut source {
            if stopping && let Err(e) = session.command(1) {
                notify(Update::Notice(e.to_string()));
            }
            if exit && paused {
                let _ = session.command(3);
            }
            let rx = &session.samples;
            loop {
                let next = if stopping {
                    rx.recv_timeout(Duration::from_secs(4))
                        .map_err(|_| TryRecvError::Disconnected)
                } else {
                    rx.try_recv()
                };
                match next {
                    Ok(Ok(mut s)) => {
                        health.connecting = false;
                        health.running = true;
                        if s.t == 0 {
                            health.started = now();
                            health.activity.fill(None);
                            health.recent = 0;
                            health.lost = 0;
                            health.observed = 0;
                            health.complete = 0;
                            refresh = true;
                            continue;
                        }
                        if s.t == -1 {
                            health.lost += s.lost;
                            paused = true;
                            health.running = false;
                            health.connecting = false;
                            refresh = true;
                            break;
                        }
                        s.writes.retain(|w: &Write| {
                            !cfg.excludes(&w.app, &w.path)
                                && !w.path.to_lowercase().starts_with(&own_folder)
                        });
                        let elapsed = (s.t - health.last).clamp(1, 16) as usize;
                        health.activity.rotate_left(elapsed);
                        health.activity[16 - elapsed..].fill(None);
                        health.last = s.t;
                        health.observed += 1;
                        health.complete += u64::from(!s.partial);
                        cache_icons(ctx, &mut health, &mut checked, &s);
                        health.lost += s.lost;
                        health.recent = s.writes.iter().map(|w| w.bytes).sum();
                        health.activity[15] = Some(health.recent);
                        alerts.check(&cfg, &health);
                        rolling.push_back(s.clone());
                        if rolling.len() > 60 {
                            rolling.pop_front();
                        }
                        pending.push(s);
                    }
                    Err(TryRecvError::Empty) => break,
                    err => {
                        health.running = false;
                        health.connecting = false;
                        source = None;
                        paused = false;
                        refresh = true;
                        if !exit {
                            notify(Update::Notice(match err {
                                Ok(Err(e)) => e,
                                _ if stopping => {
                                    "Pause was not confirmed. Tail samples may be missing.".into()
                                }
                                _ => "Collector stopped unexpectedly".into(),
                            }));
                        }
                        break;
                    }
                }
            }
        }
        if !pending.is_empty()
            && (pending.len() >= 10
                || exit
                || matches!(command, Ok(Command::Toggle | Command::Export(_))))
        {
            history::save(&mut db, &pending)?;
            pending.clear();
        }
        if exit {
            break;
        }
        match command {
            Ok(Command::Toggle) => {
                if stopping {
                    // This toggle was already consumed by the drain above.
                    health.running = false;
                    health.connecting = false;
                } else if source.is_none() {
                    source = Some(collector::start(cfg.persistent_approval));
                    paused = false;
                    health.connecting = true;
                } else if paused && let Some(session) = &mut source {
                    if let Err(e) = session.command(2) {
                        notify(Update::Notice(e.to_string()));
                        source = None;
                    } else {
                        paused = false;
                        health.connecting = true;
                    }
                }
                refresh = true
            }
            Ok(Command::Settings(c)) => {
                if c.days != cfg.days {
                    maintenance = 0
                }
                cfg = c;
                if let Err(e) = cfg.save() {
                    notify(Update::Notice(e.to_string()))
                }
            }
            Ok(Command::Clear) => {
                retention::purge(&mut db, i64::MAX)?;
                pending.clear();
                rolling.clear();
                notify(Update::Notice("History cleared".into()));
                refresh = true
            }
            Ok(Command::Export(q)) => notify(match history::export(&db, &q) {
                Ok(path) => Update::Exported(path),
                Err(e) => Update::Notice(e.to_string()),
            }),
            Ok(Command::Query(q)) => {
                let mut report = if q.preview {
                    crate::preview::report(&q)
                } else if q.width < 60 {
                    Report::default()
                } else {
                    history::load(&db, &q)?
                };
                if !q.preview {
                    if q.width < 60 {
                        for s in &rolling {
                            report.observe(&q, s)
                        }
                    } else {
                        for s in &pending {
                            report.observe(&q, s)
                        }
                    }
                }
                notify(Update::Report(q, report))
            }
            _ => {}
        }
        if now() - maintenance >= 60 {
            maintenance = now();
            retention::purge(&mut db, now() - cfg.days * 86400)?;
            health.volumes = volumes::list();
            health.size = ["history.db", "history.db-wal", "history.db-shm"]
                .iter()
                .filter_map(|f| directory().join(f).metadata().ok())
                .map(|m| m.len())
                .sum();
            refresh = true;
        }
        if refresh || (source.is_some() && !paused && now() - last_health >= cfg.refresh as i64) {
            last_health = now();
            notify(Update::Health(health.clone()))
        }
    }
    Ok(())
}

fn cache_icons(
    ctx: &eframe::egui::Context,
    health: &mut Health,
    checked: &mut std::collections::HashSet<u32>,
    sample: &Sample,
) {
    for w in &sample.writes {
        if checked.len() >= 512 || health.icons.len() >= 128 {
            break;
        }
        if !health.icons.contains_key(&w.app)
            && checked.insert(w.pid)
            && let Some(image) = crate::system::icons::load(w.pid, &w.app)
        {
            health.icons.insert(
                w.app.clone(),
                ctx.load_texture(&w.app, image, eframe::egui::TextureOptions::LINEAR),
            );
        }
    }
}

#[test]
fn pause_waits_for_explicit_resume() {
    use std::io::Read;
    let mut db = Connection::open_in_memory().unwrap();
    schema::migrate(&mut db).unwrap();
    let (session, mut pipe, samples) = collector::simulated_session();
    let (tx, commands) = mpsc::channel();
    samples.send(Ok(Sample::default())).unwrap();
    samples
        .send(Ok(Sample {
            t: -1,
            ..Default::default()
        }))
        .unwrap();
    for cmd in [Command::Toggle, Command::Toggle, Command::Exit] {
        tx.send(cmd).unwrap();
    }
    let states = std::cell::RefCell::new(Vec::new());
    run_session(
        db,
        Config::default(),
        commands,
        &|u| {
            if let Update::Health(h) = u {
                if h.connecting {
                    samples
                        .send(Ok(Sample {
                            t: -1,
                            ..Default::default()
                        }))
                        .unwrap();
                }
                states.borrow_mut().push((h.running, h.connecting));
            }
        },
        &Default::default(),
        Some(session),
    )
    .unwrap();
    let mut bytes = Vec::new();
    pipe.read_to_end(&mut bytes).unwrap();
    assert_eq!(states.into_inner(), [(false, false), (false, true)]);
    assert_eq!(bytes, [1, 2, 1]);
}
