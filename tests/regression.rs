use crate::{
    app::{App, Page},
    config::Config,
    database::{history, retention, schema},
    models::*,
    monitor::{aggregation::Pending, process, volumes},
    utils::{formatting::bytes, time::floor},
};
use eframe::egui::*;
use rusqlite::Connection;
fn window() -> Query {
    Query {
        start: 120,
        end: 240,
        width: 60,
        drives: vec![],
        selected: None,
        search: String::new(),
        preview: false,
    }
}
fn sample() -> Sample {
    let mut queue = Pending::default();
    for n in [100, 200] {
        queue.record(125, 10, "Editor".into(), r"C:\Data\file".into(), n)
    }
    queue.take(125)
}
#[test]
fn decimal_units() {
    assert_eq!(bytes(999, 0), "999 B");
    assert_eq!(bytes(1_000_000, 0), "1.000 MB");
    assert_eq!(bytes(1, 4), "<0.001 GB");
}
#[test]
fn buckets_are_half_open() {
    let q = window();
    assert_eq!(q.bucket(179), 120);
    assert_eq!(q.bucket(180), 180);
    assert_eq!(floor(239, 60), 180);
}
#[test]
fn aggregation_preserves_event_count() {
    let s = sample();
    assert_eq!(s.writes.len(), 1);
    assert_eq!(s.writes[0].count, 2);
    assert_eq!(s.writes[0].bytes, 300);
}
#[test]
fn unknown_pids_are_unattributed() {
    for pid in [0, 4, u32::MAX] {
        assert_eq!(process::name(pid), process::UNKNOWN)
    }
}
#[test]
fn device_prefix_does_not_match_other_volumes() {
    let map = vec![(r"\Device\HarddiskVolume1\".into(), r"C:\".into())];
    assert_eq!(
        volumes::resolve(r"\Device\HarddiskVolume1\log".into(), &map),
        r"C:\log"
    );
    assert_eq!(
        volumes::drive(&volumes::resolve(
            r"\Device\HarddiskVolume10\log".into(),
            &map
        )),
        "Unknown"
    );
}
#[test]
fn shares_use_full_denominator() {
    assert_eq!(share(25, 100), 0.25);
    assert_eq!(share(0, 0), 0.)
}
#[test]
fn folder_boundaries_and_process_names() {
    let c = Config {
        excluded: "app.exe, test.exe".into(),
        folders: r"C:\cache".into(),
        ..Default::default()
    };
    assert!(c.excludes("App.exe", ""));
    assert!(c.excludes("x", r"c:\Cache\data"));
    assert!(!c.excludes("x", r"C:\cache2\data"))
}
#[test]
fn old_rows_migrate_once_without_inferred_coverage() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE writes(t,app,path,n); INSERT INTO writes VALUES(125,'Editor','C:\\path',5),(128,'Editor','C:\\path',7)").unwrap();
    for _ in 0..2 {
        schema::migrate(&mut db).unwrap();
    }
    let r = history::load(&db, &window()).unwrap();
    assert_eq!(r.total, 12);
    assert_eq!(r.coverage(&window()), 0.);
}
#[test]
fn persisted_rows_follow_filters_and_retention() {
    let path = std::env::temp_dir().join(format!("WriteWatch-{}-test.db", std::process::id()));
    let mut db = Connection::open(&path).unwrap();
    schema::migrate(&mut db).unwrap();
    history::save(&mut db, &[sample()]).unwrap();
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    let mut q = window();
    q.search = "DATA".into();
    assert_eq!(history::load(&db, &q).unwrap().total, 300);
    q.drives.push("D:".into());
    assert_eq!(history::load(&db, &q).unwrap().total, 0);
    retention::purge(&mut db, 180).unwrap();
    assert_eq!(history::load(&db, &window()).unwrap().total, 0);
    drop(db);
    std::fs::remove_file(path).unwrap()
}
#[test]
fn partial_and_missing_samples_are_distinct() {
    let mut s = sample();
    s.partial = true;
    s.lost = 2;
    let mut r = Report::default();
    r.observe(&window(), &s);
    assert_eq!(r.coverage(&window()), 0.);
    assert_eq!(r.buckets[&120].lost, 2);
    assert!(!r.buckets.contains_key(&180));
}
#[test]
fn preview_has_no_storage_side_effects() {
    let mut db = Connection::open_in_memory().unwrap();
    schema::migrate(&mut db).unwrap();
    let mut q = window();
    q.preview = true;
    assert!(crate::preview::report(&q).total > 0);
    assert_eq!(history::load(&db, &window()).unwrap().total, 0)
}
#[test]
fn live_refresh_keeps_dashboard_in_place() {
    let ctx = Context::default();
    let mut db = Connection::open_in_memory().unwrap();
    schema::migrate(&mut db).unwrap();
    let mut app = App::new(
        ctx.clone(),
        db,
        Config {
            auto: false,
            ..Default::default()
        },
    );
    app.preview = true;
    app.query = app.filter();
    app.report = crate::preview::report(app.query.as_ref().unwrap());
    for size in [vec2(760., 570.), vec2(1170., 860.)] {
        for theme in [1, 2] {
            app.cfg.theme = theme;
            let mut positions = |offset| {
                let mut next = app.query.clone().unwrap();
                next.start += offset;
                next.end += offset;
                app.requested = Some(next);
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    ..Default::default()
                };
                ctx.run(input, |ctx| {
                    let colors = crate::ui::theme::apply(ctx, theme, false);
                    CentralPanel::default().show(ctx, |ui| {
                        // Measure the writers heading even below the scroll viewport.
                        ui.set_clip_rect(Rect::EVERYTHING);
                        app.dashboard(ui, colors);
                    });
                })
                .shapes
                .into_iter()
                .filter_map(|s| {
                    if let Shape::Text(t) = s.shape
                        && matches!(t.galley.text(), "Observed file writes" | "Top writers")
                    {
                        return Some(t.pos);
                    }
                    None
                })
                .collect::<Vec<_>>()
            };
            positions(0);
            let ready = positions(0);
            assert_eq!(ready.len(), 2);
            assert_eq!(ready, positions(1));
        }
    }
}

#[test]
fn render_all_pages_at_three_scales() {
    let ctx = Context::default();
    let mut db = Connection::open_in_memory().unwrap();
    schema::migrate(&mut db).unwrap();
    let mut app = App::new(ctx.clone(), db, Config::default());
    app.preview = true;
    app.expanded.insert("msedge.exe".into());
    for scale in [1., 1.25, 1.5] {
        ctx.set_pixels_per_point(scale);
        for size in [vec2(760., 570.), vec2(1170., 860.)] {
            for theme in [1, 2] {
                app.cfg.theme = theme;
                for page in [Page::Dashboard, Page::History, Page::Settings] {
                    app.page = page;
                    app.query = app.filter();
                    app.report = crate::preview::report(app.query.as_ref().unwrap());
                    let out = ctx.run(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ctx| app.render(ctx),
                    );
                    assert!(!out.shapes.is_empty());
                }
            }
        }
    }
}

#[test]
fn selected_interval_keeps_the_full_chart_and_limits_the_ranking() {
    let mut query = window();
    query.selected = Some(180);
    let mut report = Report::default();
    let mut event = sample();
    report.observe(&query, &event);
    event.t = 180;
    event.writes[0].app = "Other".into();
    report.observe(&query, &event);
    assert_eq!(report.total, 600);
    assert_eq!(report.ranked_total, 300);
    assert_eq!(report.ranking()[0].0, "Other");
}

#[test]
fn queue_overflow_marks_the_sample_incomplete() {
    let mut pending = Pending::default();
    for i in 0..9 {
        pending.record(i, 10, "Writer".into(), "file".into(), 1)
    }
    let first = pending.take(0);
    assert_eq!(first.lost, 1);
    assert!(first.partial);
}

#[test]
fn configuration_round_trips_without_touching_user_files() {
    assert!(
        !serde_json::from_str::<Config>("{}")
            .unwrap()
            .disable_animations
    );
    let config = Config {
        disable_animations: true,
        auto: true,
        days: 90,
        theme: 4,
        ..Config::default()
    };
    let encoded = serde_json::to_vec(&config).unwrap();
    assert!(serde_json::from_slice::<Config>(&encoded).unwrap() == config);
}

#[test]
fn future_schema_is_rejected() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch("PRAGMA user_version=999;").unwrap();
    assert!(schema::migrate(&mut db).is_err());
}

#[test]
fn monitoring_graph_updates_without_moving_toolbar() {
    let ctx = Context::default();
    let mut db = Connection::open_in_memory().unwrap();
    schema::migrate(&mut db).unwrap();
    let mut app = App::new(ctx.clone(), db, Config::default());
    app.health.running = true;
    let mut frame = |time, sample| {
        app.health.activity[15] = Some(sample);
        let input = RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 570.))),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            let c = crate::ui::theme::apply(ctx, 2, false);
            CentralPanel::default().show(ctx, |ui| app.toolbar(ui, c));
        });
        let mut labels = Vec::new();
        let mut height = 0.;
        for shape in out.shapes {
            match shape.shape {
                Shape::Text(t) => labels.push(t.pos),
                Shape::Rect(r) if (r.rect.width() - 2.8).abs() < 0.01 => height = r.rect.height(),
                _ => {}
            }
        }
        (labels, height)
    };
    frame(0., 0);
    let (idle, low) = frame(0.5, 0);
    frame(1., 1024);
    let (active, high) = frame(1.5, 1024);
    assert!(idle.len() >= 3);
    assert_eq!(idle, active);
    assert!(high > low);
}
