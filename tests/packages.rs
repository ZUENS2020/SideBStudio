//! Exercise an actual local release, not a mocked service. The driver creates
//! an isolated home and a synthetic library, and supplies the catalog path.
use side_b::plugins::Kind;
use side_b::{
    deck::{self, Deck},
    lyrics,
    media::{self, Result},
    plugins::{self, Store},
    scripts,
};
use std::{env, fs, path::Path};

#[test]
#[ignore = "requires matching packages built by tools/bundles.py"]
fn installed_packages() -> Result<()> {
    let home = env::var("SIDEB_HOME")?;
    let dir = Path::new(&home);
    assert!(dir.join("test-only").is_file() && !dir.join("Plugins").exists());
    let store = Store::local();
    let packages = store.catalog.parent().unwrap().join("Plugins");
    assert!(plugins::current().is_empty());
    let root = env::var("SIDEB_FIXTURES")?;
    let test = Path::new(&root).join("Test 夜行.wav");
    let name = test.to_str().unwrap();
    assert!(test.is_file());
    assert!(lyrics::load(name, None).cues.is_empty());
    let before = media::files(&root);
    assert!(
        !before
            .iter()
            .any(|p| p.ends_with(".opus") || p.ends_with(".ncm"))
    );
    let mut ids = vec![];
    for e in fs::read_dir(&packages)? {
        let p = e?.path();
        if p.extension().is_some_and(|x| x == "sbp") {
            ids.push(store.install(&p)?.id);
        }
    }
    assert!(ids.len() >= 10);
    assert!(plugins::refresh().iter().all(|p| !p.enabled));
    assert_eq!(before.len(), media::files(&root).len());
    for id in &ids {
        store.enable(id, true)?;
    }
    for p in plugins::refresh().iter() {
        assert!(p.active(), "{}: {}", p.info.name, p.problem);
    }
    let set = |id: &str, active: bool| -> Result<()> {
        store.enable(id, active)?;
        plugins::refresh();
        Ok(())
    };
    let tracks = media::files(&root);
    assert!(!tracks.is_empty());
    for path in &tracks {
        let ext = media::extension(path.as_ref());
        let t = media::track(path);
        println!("{} · {:.3}s", ext, t.seconds);
        assert!(t.seconds > 7.1, "missing duration: {}", ext);
        media::check(path).unwrap_or_else(|e| panic!("failed {ext}: {e}"));
    }
    let mut d = Deck::load(rusqlite::Connection::open_in_memory()?);
    d.install(deck::scan(vec![root.clone()], vec![]));
    let index = d
        .tracks
        .iter()
        .position(|t| Path::new(&t.path) == test)
        .unwrap();
    d.focus = index;
    let local = lyrics::load(name, None);
    assert_eq!(local.cues[0].text, "夜行");
    assert_eq!(local.cues[0].secondary, "Night");
    set("translation", false)?;
    assert!(!lyrics::load(name, None).bilingual());
    set("translation", true)?;
    let read = |file: &str| lyrics::load(Path::new(&root).join(file).to_str().unwrap(), None);
    let exported = read("Cloud.wav");
    assert_eq!(exported.cues[0].text, "早安");
    assert_eq!(exported.cues[0].words.len(), 2);
    assert_eq!(exported.cues[0].secondary, "Morning");
    set("cloudmusic", false)?;
    assert!(read("Cloud.wav").cues.is_empty());
    set("cloudmusic", true)?;
    assert_eq!(read("Script.wav").cues[0].secondary, "Walk");
    assert_eq!(read("Pattern.wav").cues[0].text, "自由");
    set("local-karaoke", false)?;
    assert!(read("Pattern.wav").cues.is_empty());
    set("local-karaoke", true)?;
    // Exercise fallback, grant, cancellation, disk cache and precedence.
    // The synthetic provider returns two cues without constructing a request.
    if ids.iter().any(|id| id == "qa-timed") {
        let lookup = media::Track {
            title: "Morning".into(),
            artist: "Dawn".into(),
            album: "Flight".into(),
            seconds: 15.,
            path: Path::new(&root)
                .join("星の旅.wav")
                .to_string_lossy()
                .into_owned(),
            ..Default::default()
        };
        let fetch = |token| lyrics::resolve(&lookup, None, "", Some(token));
        assert!(fetch(lyrics::invalidate()).0.cues.is_empty());
        assert!(!dir.join("LyricCache").exists());
        store.permit("qa-timed", "example.org", true)?;
        let old = lyrics::invalidate();
        let current = lyrics::invalidate();
        assert!(fetch(old).0.cues.is_empty());
        let (sheet, note) = fetch(current);
        assert!(
            !sheet.plain && sheet.cues.len() == 2 && note.starts_with("QA timed"),
            "{note}"
        );
        assert_eq!(sheet.cues[0].text, "Daybreak");
        let page =
            || lyrics::cache_files(vec![(0, lyrics::cache_metadata(&lookup).unwrap())]).unwrap();
        let row = page().rows.remove(0);
        assert!(row.retry && row.origin.contains("QA timed"));
        let action = |action| {
            lyrics::manage_cache(
                Some(&row.name),
                Some(&lookup),
                action,
                lyrics::current_request(),
            )
        };
        action(lyrics::CacheAction::Refresh).unwrap();
        store.permit("qa-timed", "other.example.org", true)?;
        let alternate = page()
            .sources
            .into_iter()
            .find(|s| s.label.contains("Alternative"))
            .unwrap();
        action(lyrics::CacheAction::Choose(alternate.key)).unwrap();
        assert_eq!(fetch(lyrics::invalidate()).0.cues[0].text, "Alternate");
        store.permit("qa-timed", "other.example.org", false)?;
        assert!(!page().rows[0].retry);
        assert!(action(lyrics::CacheAction::Refresh).is_err());
        assert_eq!(fetch(lyrics::invalidate()).0.cues[0].text, "Alternate");
        action(lyrics::CacheAction::Choose(page().sources.remove(0).key)).unwrap();
        store.permit("qa-timed", "example.org", false)?;
        let (reuse, source) = fetch(lyrics::invalidate());
        assert_eq!(reuse.cues.len(), 2);
        assert!(source.contains("已缓存"));
        let folder = dir.join("exports");
        fs::create_dir_all(folder.join("歌手"))?;
        fs::write(
            folder.join("歌手").join("Dawn - Morning.lrc"),
            "[00:00.05]本地时间轴",
        )?;
        let got = lyrics::resolve(
            &lookup,
            None,
            folder.to_str().unwrap(),
            Some(lyrics::invalidate()),
        );
        assert_eq!(got.0.cues[0].text, "本地时间轴");
        assert_eq!(got.1, "本地 · 逐行");
        // Real JS and translation workers with synthetic data. The plugin
        // receives only metadata. The callback publishes the original first.
        let domain = "translation.example.org";
        store.permit("qa-timed", domain, true)?;
        let mut previews = 0;
        let (supplemented, label) = lyrics::resolve_progressive(
            &lookup,
            None,
            "",
            Some(lyrics::invalidate()),
            |sheet, _| {
                assert!(!sheet.bilingual());
                assert_eq!(sheet.cues[0].text, "Daybreak");
                previews += 1;
            },
        );
        assert_eq!(previews, 1);
        assert_eq!(supplemented.cues[0].secondary, "黎明");
        assert_eq!(supplemented.cues[1].secondary, "日出");
        assert_eq!(supplemented.cues[0].start, reuse.cues[0].start);
        assert!(label.contains("QA translations"));
        assert_eq!(page().rows[0].origin, row.origin);
        store.permit("qa-timed", domain, false)?;
        assert!(fetch(lyrics::invalidate()).0.bilingual());
        let file = folder.join("歌手").join("Dawn - Morning.lrc");
        fs::write(&file, "[00:00.90]Daybreak\n[00:02.10]Sunrise")?;
        let from_file = || {
            lyrics::resolve(
                &lookup,
                None,
                folder.to_str().unwrap(),
                Some(lyrics::invalidate()),
            )
            .0
        };
        let local = from_file();
        assert!(local.bilingual());
        assert!((local.cues[0].start - 0.9).abs() < 0.001);
        assert_eq!(
            fs::read_to_string(&file)?,
            "[00:00.90]Daybreak\n[00:02.10]Sunrise"
        );
        let user_file = lyrics::cache_directory()
            .join(&row.name)
            .with_extension("t.lrc");
        fs::write(&user_file, "[00:00.90]手工译文")?;
        assert_eq!(from_file().cues[0].secondary, "手工译文");
        fs::remove_file(&user_file)?;
        set("translation", false)?;
        assert!(!from_file().bilingual());
        set("translation", true)?;
        store.permit("qa-timed", domain, true)?;
        let manual = file.to_string_lossy().into_owned();
        let (bound, _) = lyrics::resolve_progressive(
            &lookup,
            Some(&manual),
            "",
            Some(lyrics::invalidate()),
            |_, _| panic!("manual binding sent online"),
        );
        assert!(!bound.bilingual());
        action(lyrics::CacheAction::Pause).unwrap();
        assert_eq!(page().paused.len(), 1);
        assert!(fetch(lyrics::invalidate()).0.bilingual());
        // Hold the provider lane open for a different album. Its network
        // latency must not hold up a cached and paused song.
        let mut waiting = lookup.clone();
        waiting.album = "Another album".into();
        let token = lyrics::invalidate();
        let mut checked = false;
        lyrics::resolve_progressive(
            &waiting,
            None,
            folder.to_str().unwrap(),
            Some(token),
            |_, _| {
                let cached = lookup.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                let reader = std::thread::spawn(move || {
                    let result = lyrics::resolve(&cached, None, "", Some(token));
                    let _ = tx.send(result.0.bilingual());
                });
                assert!(rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap());
                reader.join().unwrap();
                checked = true;
                lyrics::invalidate();
            },
        );
        assert!(checked);
        action(lyrics::CacheAction::Clear).unwrap();
        assert!(page().rows.is_empty());
        assert_eq!(page().paused.len(), 1);
        assert!(!from_file().bilingual());
        store.permit("qa-timed", "example.org", true)?;
        assert!(fetch(lyrics::invalidate()).0.cues.is_empty());
        action(lyrics::CacheAction::Fetch).unwrap();
        assert_eq!(page().paused.len(), 1);
        action(lyrics::CacheAction::Clear).unwrap();
        action(lyrics::CacheAction::Resume).unwrap();
        assert!(page().paused.is_empty());
        assert!(!fetch(lyrics::invalidate()).0.cues.is_empty());
        action(lyrics::CacheAction::Clear).unwrap();
        assert!(page().rows.is_empty());
        let stale = lyrics::invalidate();
        lyrics::invalidate();
        assert!(
            lyrics::manage_cache(None, Some(&lookup), lyrics::CacheAction::Fetch, stale).is_err()
        );
        // Cancel at the point where the local timeline becomes visible, just
        // before the external worker is called. Late results must never stick.
        for interrupt in ["clear", "pause", "switch", "revoke", "disable"] {
            let mut called = false;
            let (local, _) = lyrics::resolve_progressive(
                &lookup,
                None,
                folder.to_str().unwrap(),
                Some(lyrics::invalidate()),
                |_, _| {
                    called = true;
                    match interrupt {
                        "clear" => action(lyrics::CacheAction::Clear).unwrap(),
                        "pause" => action(lyrics::CacheAction::Pause).unwrap(),
                        "switch" => {
                            lyrics::invalidate();
                        }
                        "revoke" => store.permit("qa-timed", domain, false).unwrap(),
                        _ => set("qa-timed", false).unwrap(),
                    }
                },
            );
            assert!(called, "{interrupt}");
            assert!(!local.bilingual(), "{interrupt}");
            assert!(page().rows.is_empty(), "{interrupt}");
            match interrupt {
                "pause" => action(lyrics::CacheAction::Resume).unwrap(),
                "revoke" => store.permit("qa-timed", domain, true)?,
                "disable" => set("qa-timed", true)?,
                _ => {}
            }
        }
        assert!(!fetch(lyrics::invalidate()).0.cues.is_empty());
        store.permit("qa-timed", domain, false)?;
        set("qa-timed", false)?;
        assert!(fetch(lyrics::invalidate()).0.cues.is_empty());
    }
    let cmd = scripts::available()
        .into_iter()
        .find(|n| n.ends_with("find-artist"))
        .unwrap();
    let request = r#"{"track":{"artist":"夜風"},"api":2}"#;
    let reply = scripts::run(&cmd, request)?;
    assert_eq!(reply.search.as_deref(), Some("artist:夜風"));
    set("javascript", false)?;
    assert!(scripts::run(&cmd, request).is_err());
    assert!(read("Script.wav").cues.is_empty());
    set("javascript", true)?;
    if let Some(domain) = plugins::current()
        .iter()
        .find(|p| p.info.id == "domain-example")
    {
        assert!(domain.grants().is_empty());
        let name = scripts::available()
            .into_iter()
            .find(|n| n.ends_with("domain-example"))
            .unwrap();
        assert!(scripts::run(&name, request)?.message.contains("授权"));
        assert!(
            store
                .permit("domain-example", "unlisted.example.org", true)
                .is_err()
        );
        store.permit("domain-example", "example.org", true)?;
        assert!(domain.grants().contains("example.org"));
        store.permit("domain-example", "example.org", false)?;
        assert!(domain.grants().is_empty());
        store.permit("domain-example", "example.org", true)?;
        store.install(&packages.join("domain-example.sbp"))?;
        assert!(domain.grants().is_empty());
    }
    assert!(!ids.iter().any(|id| id == "scripts"));
    for script in ["artist.py", "flat.py", "warm.js"] {
        assert!(scripts::run(script, request).is_err());
    }
    set("converter", false)?;
    assert!(media::files(&root).iter().all(|p| !p.ends_with(".opus")));
    set("converter", true)?;
    assert!(serde_json::from_str::<Kind>(r#""frontend""#).is_err());
    for id in ["lyrics", "javascript", "cloudmusic"] {
        set(id, false)?;
    }
    assert!(!lyrics::enabled());
    assert!(plugins::by_kind(Kind::Decoder).is_some());
    for id in ["lyrics", "javascript", "cloudmusic"] {
        set(id, true)?;
    }
    let real = env::var("SIDEB_REAL_LIBRARY").ok();
    if let Some(real) = real {
        let files = media::files(&real);
        let mut decoded = 0;
        let mut images = 0;
        let mut ncm = 0;
        for path in &files {
            media::check(path)?;
            decoded += 1;
            if media::cover(path).is_some() {
                images += 1;
            }
            if media::extension(path.as_ref()) == "ncm" {
                ncm += 1;
            }
        }
        println!("Actual library: {decoded} files with audio + seek, {ncm} NCM, {images} with art");
        assert_eq!(decoded, files.len());
        let base = deck::scan(vec![real.clone()], vec![]);
        let mut ordered = files;
        ordered.sort();
        assert_eq!(
            base.iter().map(|t| &t.path).collect::<Vec<_>>(),
            ordered.iter().collect::<Vec<_>>()
        );
        let Some(id) = base
            .iter()
            .position(|t| media::extension(t.path.as_ref()) == "ncm")
        else {
            return Ok(());
        };
        let bad = dir.join("corrupt.ncm");
        fs::write(&bad, b"fixture")?;
        let mut mixed = vec![
            media::tags(&base[id].path, |_| false),
            media::tags(bad.to_str().unwrap(), |_| false),
        ];
        for t in base
            .iter()
            .filter(|t| media::extension(t.path.as_ref()) == "ncm")
        {
            let single = media::track(&t.path);
            assert_eq!(
                (&t.title, &t.artist, &t.album, t.seconds),
                (&single.title, &single.artist, &single.album, single.seconds)
            );
            mixed.push(media::tags(&t.path, |_| false));
        }
        let order = (0..mixed.len()).collect::<Vec<_>>();
        media::enrich(&mut mixed, &order, || false);
        assert_eq!(mixed[0].title, base[id].title);
        assert_eq!(mixed[1].title, "corrupt");
        assert_eq!(mixed[2], mixed[0]);
        assert_eq!(
            mixed.last().unwrap().title,
            base.iter()
                .rev()
                .find(|t| media::extension(t.path.as_ref()) == "ncm")
                .unwrap()
                .title
        );
        println!(
            "Batch metadata and order checked against {ncm} single-file reads with an invalid file in the middle"
        );
        d.install(base);
        d.focus = id;
        d.edit("保留", false);
        set("ncm", false)?;
        d.install(deck::scan(vec![real.clone()], d.tracks.local.clone()));
        d.select("保留");
        assert!(d.view.is_empty());
        set("ncm", true)?;
        d.install(deck::scan(vec![real], d.tracks.local.clone()));
        assert_eq!(d.view, [id]);
    }
    println!("Enabled packages: {}", ids.len());
    Ok(())
}

#[test]
#[ignore = "requires officially signed packages"]
fn publisher_signature() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let dir = dir.path();
    let store = Store::local();
    let packages = store.catalog.parent().unwrap().join("Plugins");
    // Signed workers must install even when this player predates their build.
    let detached = Store::at(dir.join("future"), dir.join("absent-catalog"));
    let worker = detached.install(&packages.join("ncm.sbp"))?;
    assert!(worker.signature.is_some() && worker.source_commit.is_some());
    let manifest = detached.root().join("ncm/plugin.json");
    let mut raw = fs::read_to_string(&manifest)?;
    let pos = raw.find("\"signature\":\"").unwrap() + "\"signature\":\"".len();
    let changed = if raw.as_bytes()[pos] == b'0' {
        "1"
    } else {
        "0"
    };
    raw.replace_range(pos..pos + 1, changed);
    assert!(detached.market_manifest(raw.as_bytes()).is_err());
    Ok(())
}
