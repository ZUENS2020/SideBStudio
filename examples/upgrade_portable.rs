//! Copy a portable 0.5 or 0.6 library to a *fresh* Windows portable release.
//! No services, old executables, plug-in payloads or grants are copied.
use rusqlite::{Connection, OpenFlags, params};
use side_b::{
    deck::Session,
    media::{Result, Track},
    plugins::Store,
};
use std::{env, fs, path::Path};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let old = args.next().ok_or("pass the old release directory")?;
    let fresh = args.next().ok_or("pass the new release directory")?;
    if args.next().is_some() {
        return Err("expected two directory arguments".into());
    }
    upgrade(Path::new(&old), Path::new(&fresh))
}
fn upgrade(old: &Path, fresh: &Path) -> Result<()> {
    for root in [old, fresh] {
        if !root.join("portable.flag").is_file() || !root.join("sideb.catalog.json").is_file() {
            return Err("Not a portable release".into());
        }
    }
    let dest = fresh.join("Data");
    if dest.try_exists()? {
        return Err("Destination already has a profile. Nothing changed.".into());
    }
    let source = old.join("Data");
    let mut from = Connection::open_with_flags(
        source.join("library.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    let snapshot = from.transaction()?;
    let read = |k: &str| {
        snapshot.query_row("select v from kv where k=?1", [k], |r| {
            r.get::<_, String>(0)
        })
    };
    let tracks = read("tracks")?;
    let session = read("session")?;
    let count = serde_json::from_str::<Vec<Track>>(&tracks)?.len();
    let state = serde_json::from_str::<Session>(&session)?;
    snapshot.commit()?;
    let staging = fresh.join(format!("profile-import-{}", std::process::id()));
    fs::create_dir(&staging)?;
    let mut db = Connection::open(staging.join("library.sqlite"))?;
    let tx = db.transaction()?;
    tx.execute_batch("create table kv(k text primary key,v text not null)")?;
    tx.execute(
        "insert into kv values ('tracks',?1),('session',?2)",
        params![tracks, session],
    )?;
    tx.commit()?;
    drop(db);
    let previous = Store::at(source.join("Plugins"), old.join("sideb.catalog.json"));
    let next = Store::at(staging.join("Plugins"), fresh.join("sideb.catalog.json"));
    // Never auto-enable a new UI extension, online provider or changed script.
    for p in previous.installed() {
        let id = &p.info.id;
        if !matches!(
            id.as_str(),
            "ncm"
                | "converter"
                | "lyrics"
                | "cloudmusic"
                | "translation"
                | "javascript"
                | "effects"
                | "scripts"
                | "find-artist"
                | "lines-json"
                | "local-karaoke"
        ) {
            continue;
        }
        if !p.problem.is_empty() {
            eprintln!("skipped {id}: {}", p.problem);
            continue;
        }
        let package = fresh.join("Plugins").join(format!("{id}.sbp"));
        if !package.is_file() {
            continue;
        }
        let m = next.inspect(&package)?;
        if m.id != *id
            || m.kind != p.info.kind
            || !m.domains.is_empty()
            || (m.script() && m.files != p.info.files)
        {
            continue;
        }
        if next.install(&package)? != m {
            return Err("package changed during install".into());
        }
        if p.enabled {
            next.enable(id, true)?;
        }
        println!("{} enabled={}", id, p.enabled);
    }
    for p in next.list() {
        if p.enabled && !p.active() || !p.grants().is_empty() {
            return Err("dependency or grant check failed".into());
        }
    }
    if dest.try_exists()? {
        return Err("destination changed during the import".into());
    }
    fs::rename(staging, dest)?;
    println!(
        "Restored {count} tracks, {} queue positions, {} playlists. No online grants.",
        state.queue.len(),
        state.lists.len()
    );
    Ok(())
}
