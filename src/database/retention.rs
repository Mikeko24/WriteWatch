use rusqlite::Connection;
pub fn purge(db: &mut Connection, before: i64) -> rusqlite::Result<()> {
    let tx = db.transaction()?;
    tx.execute("DELETE FROM activity WHERE minute<?", [before])?;
    tx.execute("DELETE FROM coverage WHERE minute<?", [before])?;
    tx.commit()
}
