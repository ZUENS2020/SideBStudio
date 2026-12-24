//! Opened only by lyrics jobs. Listing reads provenance, never lyric payloads.
use super::Saved;
use crate::plugins::capabilities::SourceKey;
use rusqlite::{Connection, params};
use std::{io, path::Path};

pub struct Cache(Connection);
type Result<T> = io::Result<T>;
fn sql<T>(v: rusqlite::Result<T>) -> Result<T> {
    v.map_err(io::Error::other)
}

impl Cache {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let mut db = sql(Connection::open(dir.join("lyrics.sqlite")))?;
        let schema: u32 = sql(db.pragma_query_value(None, "user_version", |row| row.get(0)))?;
        if schema == 0 {
            let tx = sql(db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate))?;
            sql(tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS versions (
            id INTEGER PRIMARY KEY, name TEXT NOT NULL, source TEXT, label TEXT,
            version TEXT, fetched INTEGER, payload BLOB);
            CREATE INDEX IF NOT EXISTS by_track ON versions(name,id DESC);
            CREATE TABLE IF NOT EXISTS supplements (
                name TEXT PRIMARY KEY, payload BLOB NOT NULL
            ) WITHOUT ROWID;
            CREATE TABLE IF NOT EXISTS paused (
                name TEXT PRIMARY KEY, legacy INTEGER NOT NULL CHECK(legacy IN (0,1))
            ) WITHOUT ROWID;
            INSERT OR IGNORE INTO paused(name,legacy)
                SELECT name,1 FROM versions
                WHERE source IS NULL AND payload IS NULL
                AND id IN (SELECT MAX(id) FROM versions GROUP BY name);
            DELETE FROM versions WHERE source IS NULL AND payload IS NULL;
            PRAGMA user_version=1;",
            ))?;
            sql(tx.commit())?;
        }
        Ok(Self(db))
    }

    pub fn pauses(&self) -> Result<Vec<(String, bool)>> {
        let mut q = sql(self
            .0
            .prepare("SELECT name,legacy FROM paused ORDER BY name"))?;
        let rows = sql(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))))?;
        sql(rows.collect())
    }

    pub fn paused(&self, name: &str) -> Result<bool> {
        sql(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM paused WHERE name=?1)",
            [name],
            |r| r.get(0),
        ))
    }
    pub fn state(&self, name: &str) -> Result<(bool, bool)> {
        sql(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM paused WHERE name=?1), EXISTS(SELECT 1 FROM versions WHERE name=?1)",
            [name], |r| Ok((r.get(0)?,r.get(1)?))))
    }

    pub fn set_paused(&self, name: &str, pause: bool) -> Result<()> {
        let statement = if pause {
            "INSERT OR REPLACE INTO paused(name, legacy) VALUES(?1,0)"
        } else {
            "DELETE FROM paused WHERE name=?1"
        };
        sql(self.0.execute(statement, [name]))?;
        Ok(())
    }

    pub fn resume_all(&self) -> Result<usize> {
        sql(self.0.execute("DELETE FROM paused", []))
    }

    pub fn origins(&self) -> Result<std::collections::HashMap<String, (SourceKey, String)>> {
        let mut q = sql(self.0.prepare(
            "SELECT name, source, label FROM versions
            WHERE id IN (SELECT max(id) FROM versions GROUP BY name) AND source IS NOT NULL",
        ))?;
        let mut map = std::collections::HashMap::new();
        let mut rows = sql(q.query([]))?;
        while let Some(r) = sql(rows.next())? {
            let raw: String = sql(r.get(1))?;
            if let Ok(key) = serde_json::from_str(&raw) {
                map.insert(sql(r.get(0))?, (key, sql(r.get(2))?));
            }
        }
        Ok(map)
    }

    pub fn current(&self, name: &str) -> Result<Option<Saved>> {
        let mut query = sql(self.0.prepare(
            "SELECT source,label,version,fetched,payload FROM versions
             WHERE name=?1 ORDER BY id DESC LIMIT 1",
        ))?;
        let mut rows = sql(query.query([name]))?;
        let Some(row) = sql(rows.next())? else {
            return Ok(None);
        };
        let source = sql(row.get::<_, String>(0))?;
        let payload = sql(row.get_ref(4))?.as_blob().map_err(io::Error::other)?;
        Ok(Some(Saved {
            key: serde_json::from_str(&source)?,
            label: sql(row.get(1))?,
            version: sql(row.get(2))?,
            fetched: u64::try_from(sql(row.get::<_, i64>(3))?).map_err(io::Error::other)?,
            bundle: serde_json::from_slice(payload)?,
        }))
    }
    // Keep provider attribution separate. Replacing or deleting the primary
    // invalidates any translation associated with its previous timeline.
    pub fn supplement(&self, name: &str) -> Result<Option<Saved>> {
        let mut q = sql(self
            .0
            .prepare("SELECT payload FROM supplements WHERE name=?1"))?;
        let mut rows = sql(q.query([name]))?;
        let Some(row) = sql(rows.next())? else {
            return Ok(None);
        };
        let payload = sql(row.get_ref(0))?.as_blob().map_err(io::Error::other)?;
        Ok(Some(serde_json::from_slice(payload)?))
    }

    pub fn put_supplement(&self, name: &str, saved: &Saved) -> Result<()> {
        sql(self.0.execute(
            "INSERT OR REPLACE INTO supplements(name,payload) VALUES(?1,?2)",
            params![name, serde_json::to_vec(saved)?],
        ))?;
        Ok(())
    }

    pub fn put(&mut self, name: &str, s: &Saved) -> Result<()> {
        let tx = sql(self.0.transaction())?;
        sql(tx.execute("DELETE FROM supplements WHERE name=?1", [name]))?;
        sql(tx.execute(
            "INSERT INTO versions(name,source,label,version,fetched,payload) VALUES(?,?,?,?,?,?)",
            params![
                name,
                serde_json::to_string(&s.key)?,
                s.label,
                s.version,
                i64::try_from(s.fetched).map_err(io::Error::other)?,
                serde_json::to_vec(&s.bundle)?
            ],
        ))?;
        sql(tx.execute(
            "DELETE FROM versions WHERE name=?1 AND id NOT IN
            (SELECT id FROM versions WHERE name=?1 ORDER BY id DESC LIMIT 3)",
            [name],
        ))?;
        sql(tx.commit())
    }
    pub fn clear(&mut self, name: &str) -> Result<()> {
        let tx = sql(self.0.transaction())?;
        sql(tx.execute("DELETE FROM supplements WHERE name=?1", [name]))?;
        sql(tx.execute("DELETE FROM versions WHERE name=?1", [name]))?;
        sql(tx.commit())
    }
}

#[test]
fn legacy_deletions_are_visible_and_idempotent_without_discarding_real_versions() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("lyrics.sqlite");
    let old = Connection::open(&path).unwrap();
    old.execute_batch(
        "CREATE TABLE versions(id INTEGER PRIMARY KEY, name TEXT NOT NULL,
        source TEXT,label TEXT,version TEXT,fetched INTEGER,payload BLOB);
        INSERT INTO versions(name) VALUES('kept.lrc');
        INSERT INTO versions(name,source,payload) VALUES('kept.lrc','source',x'010203');",
    )
    .unwrap();
    for i in 0..44 {
        old.execute(
            "INSERT INTO versions(name) VALUES(?1)",
            [format!("song{i}.lrc")],
        )
        .unwrap();
    }
    drop(old);
    let db = Cache::open(tmp.path()).unwrap();
    let paused = db.pauses().unwrap();
    assert_eq!(paused.len(), 44);
    assert!(paused.iter().all(|(_, legacy)| *legacy));
    assert!(!db.paused("kept.lrc").unwrap());
    db.set_paused("song0.lrc", true).unwrap();
    db.set_paused("song1.lrc", false).unwrap();
    drop(db);
    let db = Cache::open(tmp.path()).unwrap();
    assert_eq!(
        db.pauses().unwrap().iter().filter(|(_, old)| *old).count(),
        42
    );
    assert_eq!(db.resume_all().unwrap(), 43);
    drop(db);
    let db = Cache::open(tmp.path()).unwrap();
    assert!(db.pauses().unwrap().is_empty());
    assert_eq!(
        db.0.query_row("SELECT count(*) FROM versions", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.0.query_row("SELECT hex(payload) FROM versions", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "010203"
    );
    assert_eq!(
        db.0.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
}
