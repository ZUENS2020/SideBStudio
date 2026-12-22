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

pub(super) enum Entry {
    Missing,
    Deleted,
    Present(Saved),
}

impl Cache {
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let db = sql(Connection::open(dir.join("lyrics.sqlite")))?;
        sql(db.execute_batch(
            "CREATE TABLE IF NOT EXISTS versions (
            id INTEGER PRIMARY KEY, name TEXT NOT NULL, source TEXT, label TEXT,
            version TEXT, fetched INTEGER, payload BLOB);
            CREATE INDEX IF NOT EXISTS by_track ON versions(name,id DESC);
            CREATE TABLE IF NOT EXISTS supplements (
                name TEXT PRIMARY KEY, payload BLOB NOT NULL
            ) WITHOUT ROWID;",
        ))?;
        Ok(Self(db))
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

    pub fn current(&self, name: &str) -> Result<Entry> {
        let mut query = sql(self.0.prepare(
            "SELECT source,label,version,fetched,payload FROM versions
             WHERE name=?1 ORDER BY id DESC LIMIT 1",
        ))?;
        let mut rows = sql(query.query([name]))?;
        let Some(row) = sql(rows.next())? else {
            return Ok(Entry::Missing);
        };
        let Some(source) = sql(row.get::<_, Option<String>>(0))? else {
            return Ok(Entry::Deleted);
        };
        let payload = sql(row.get_ref(4))?.as_blob().map_err(io::Error::other)?;
        Ok(Entry::Present(Saved {
            key: serde_json::from_str(&source)?,
            label: sql(row.get(1))?,
            version: sql(row.get(2))?,
            fetched: sql(row.get(3))?,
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
                s.fetched,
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
    pub fn delete(&mut self, name: &str) -> Result<()> {
        let tx = sql(self.0.transaction())?;
        sql(tx.execute("DELETE FROM supplements WHERE name=?1", [name]))?;
        sql(tx.execute("DELETE FROM versions WHERE name=?1", [name]))?;
        sql(tx.execute("INSERT INTO versions(name) VALUES(?1)", [name]))?;
        sql(tx.commit())
    }
}
