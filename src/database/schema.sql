CREATE TABLE IF NOT EXISTS activity (
    minute INTEGER NOT NULL,
    drive TEXT NOT NULL,
    app TEXT NOT NULL,
    path TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    events INTEGER NOT NULL,
    PRIMARY KEY(minute,drive,app,path)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS by_volume ON activity(drive,minute);
-- Coverage belongs to the collector, independent of the number of active files.
CREATE TABLE IF NOT EXISTS coverage (
    minute INTEGER PRIMARY KEY,
    samples INTEGER NOT NULL,
    incomplete INTEGER NOT NULL,
    lost INTEGER NOT NULL
);
PRAGMA user_version=1;
