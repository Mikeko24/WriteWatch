use crate::{
    error::Result,
    models::*,
    monitor::volumes::drive,
    utils::time::{floor, stamp},
};
use rusqlite::{Connection, params};
use std::io::Write as IoWrite;
pub fn save(db: &mut Connection, samples: &[Sample]) -> rusqlite::Result<()> {
    let tx = db.transaction()?;
    {
        let mut coverage=tx.prepare("INSERT INTO coverage VALUES(?,1,?,?)
ON CONFLICT(minute) DO UPDATE SET samples=samples+1,incomplete=incomplete+excluded.incomplete,lost=lost+excluded.lost")?;
        let mut activity = tx.prepare(
            "INSERT INTO activity VALUES(?,?,?,?,?,?)
ON CONFLICT DO UPDATE SET bytes=bytes+excluded.bytes,events=events+excluded.events",
        )?;
        for s in samples {
            let minute = floor(s.t, 60);
            coverage.execute(params![minute, s.partial, s.lost])?;
            for w in &s.writes {
                activity.execute(params![
                    minute,
                    drive(&w.path),
                    w.app,
                    w.path,
                    w.bytes,
                    w.count
                ])?;
            }
        }
    }
    tx.commit()
}

impl Report {
    fn add(&mut self, q: &Query, t: i64, app: &str, path: &str, n: u64, count: u64) {
        if !q.accepts(app, path) {
            return;
        }
        let slot = q.bucket(t);
        let b = self.buckets.entry(slot).or_default();
        b.total += n;
        *b.writers.entry(app.into()).or_default() += n;
        self.total += n;
        if q.width >= 60 {
            *self.daily.entry(stamp(t, "%Y-%m-%d")).or_default() += n
        }
        if q.selected.is_none_or(|s| s == slot) {
            self.ranked_total += n;
            let writer = self.writers.entry(app.into()).or_default();
            writer.bytes += n;
            if writer.files.len() < 4096 || writer.files.contains_key(path) {
                let file = writer.files.entry(path.into()).or_default();
                file.0 += n;
                file.1 += count;
            } else {
                self.truncated = true
            }
        }
    }
    pub fn observe(&mut self, q: &Query, s: &Sample) {
        if !(q.start..q.end).contains(&s.t) {
            return;
        }
        let b = self.buckets.entry(q.bucket(s.t)).or_default();
        b.samples += 1;
        b.good += u64::from(!s.partial);
        b.lost += s.lost;
        for w in &s.writes {
            self.add(q, s.t, &w.app, &w.path, w.bytes, w.count)
        }
    }
}
pub fn load(db: &Connection, q: &Query) -> rusqlite::Result<Report> {
    let mut result = Report::default();
    let mut stmt = db.prepare(
        "SELECT minute,samples,incomplete,lost FROM coverage WHERE minute>=? AND minute<?",
    )?;
    let mut rows = stmt.query([q.start, q.end])?;
    while let Some(row) = rows.next()? {
        let t = row.get(0)?;
        let b = result.buckets.entry(q.bucket(t)).or_default();
        let n = row.get::<_, u64>(1)?;
        b.samples += n;
        b.good += n.saturating_sub(row.get(2)?);
        b.lost += row.get::<_, u64>(3)?;
        result.daily.entry(stamp(t, "%Y-%m-%d")).or_default();
    }
    let mut stmt = db.prepare(
        "SELECT minute,app,path,bytes,events FROM activity WHERE minute>=? AND minute<?",
    )?;
    let mut rows = stmt.query([q.start, q.end])?;
    while let Some(r) = rows.next()? {
        result.add(
            q,
            r.get(0)?,
            r.get_ref(1)?.as_str()?,
            r.get_ref(2)?.as_str()?,
            r.get(3)?,
            r.get(4)?,
        )
    }
    Ok(result)
}
pub fn export(db: &Connection, q: &Query) -> Result<String> {
    let path = crate::config::directory().join(format!(
        "DiskScope-{}.csv",
        stamp(crate::utils::time::now(), "%Y%m%d-%H%M%S")
    ));
    let mut out = std::io::BufWriter::new(std::fs::File::create_new(&path)?);
    writeln!(out, "Local minute,Drive,Process,Path,Bytes,Events")?;
    let quote = |s: &str| {
        format!(
            "\"{}{}\"",
            if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
                "'"
            } else {
                ""
            },
            s.replace('"', "\"\"")
        )
    };
    let mut stmt = db.prepare(
        "SELECT minute,drive,app,path,bytes,events FROM activity WHERE minute>=? AND minute<?",
    )?;
    let mut rows = stmt.query([q.start, q.end])?;
    while let Some(r) = rows.next()? {
        let app = r.get_ref(2)?.as_str()?;
        let path = r.get_ref(3)?.as_str()?;
        if q.accepts(app, path) {
            writeln!(
                out,
                "{},{},{},{},{},{}",
                stamp(r.get(0)?, "%F %R %z"),
                quote(r.get_ref(1)?.as_str()?),
                quote(app),
                quote(path),
                r.get::<_, u64>(4)?,
                r.get::<_, u64>(5)?
            )?
        }
    }
    out.flush()?;
    Ok(format!("Saved {}", path.display()))
}
