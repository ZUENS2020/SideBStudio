//! Exercise an actual local release, not a mocked service. The driver creates
//! an isolated home and a synthetic library, and supplies the catalog path.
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
    let cmd = scripts::available()
        .into_iter()
        .find(|n| n.ends_with("find-artist"))
        .unwrap();
    let request = r#"{"track":{"artist":"夜風"},"api":1}"#;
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
    #[cfg(windows)]
    if ids.iter().any(|id| id == "scripts") {
        for script in ["artist.py", "flat.py", "warm.js"] {
            let result = scripts::run(script, request)?;
            assert!(!result.message.is_empty());
        }
    }
    set("converter", false)?;
    assert!(media::files(&root).iter().all(|p| !p.ends_with(".opus")));
    set("converter", true)?;
    set("studio", false)?;
    assert!(!lyrics::enabled() && scripts::available().is_empty());
    assert!(plugins::by_kind("decoder").is_some());
    set("studio", true)?;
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
        d.install(deck::scan(vec![real.clone()], d.tracks.clone()));
        d.select("保留");
        assert!(d.view.is_empty());
        set("ncm", true)?;
        d.install(deck::scan(vec![real], d.tracks.clone()));
        assert_eq!(d.view, [id]);
    }
    println!("Enabled packages: {}", ids.len());
    Ok(())
}
