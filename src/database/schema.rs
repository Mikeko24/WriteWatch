use rusqlite::Connection;
pub fn migrate(db: &mut Connection) -> rusqlite::Result<()> {
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > 1 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    if version == 0 {
        let tx = db.transaction()?;
        tx.execute_batch(include_str!("schema.sql"))?;
        if exists(&tx, "writes")? {
            // Old records lack coverage and event counts. Preserve bytes without inferring uptime.
            tx.execute_batch(
                "INSERT INTO activity
SELECT t-t%60,CASE WHEN substr(path,2,1)=':' THEN substr(path,1,2) ELSE 'Unknown' END,
app,path,sum(n),0 FROM writes GROUP BY 1,2,3,4;
DROP TABLE writes;",
            )?;
        }
        tx.commit()?
    }
    Ok(())
}

pub fn exists(db: &Connection, name: &str) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?)",
        [name],
        |r| r.get(0),
    )
}
