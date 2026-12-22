use super::*;

struct Fixture {
    root: PathBuf,
    store: Store,
}
impl Fixture {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static ID: AtomicU64 = AtomicU64::new(1);
        let root = std::env::temp_dir().join(format!(
            "sideb-plugins-{}-{}-{}",
            std::process::id(),
            std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let store = Store {
            root: root.join("packages"),
            pins: BTreeSet::new(),
            catalog: root.join("official.json"),
        };
        Self { root, store }
    }
    fn manifest(&self) -> Manifest {
        Manifest {
            api: 2,
            id: "example".into(),
            name: "Example".into(),
            version: "1.0.0".into(),
            kind: Kind::Decoder,
            platforms: vec![target()],
            files: BTreeMap::from([(worker_name().into(), sha(b"data"))]),
            ..Default::default()
        }
    }
    fn pack(&mut self, m: &Manifest, trusted: bool, files: &[(&str, &[u8])]) -> PathBuf {
        let path = self.root.join("addon.sbp");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("plugin.json", options).unwrap();
        let raw = serde_json::to_vec(m).unwrap();
        if trusted {
            self.store.pins.insert(sha(&raw));
        }
        zip.write_all(&raw).unwrap();
        for &(name, data) in files {
            zip.start_file(name, options).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn package_install_is_inert_and_tamper_fails_closed() {
    let mut f = Fixture::new();
    let m = f.manifest();
    let p = f.pack(&m, false, &[(worker_name(), b"data")]);
    assert!(f.store.install(&p).is_err());
    let different_platform = Manifest {
        platforms: vec!["other-platform".into()],
        ..m.clone()
    };
    let p = f.pack(&different_platform, true, &[(worker_name(), b"data")]);
    assert!(f.store.install(&p).is_err());
    assert!(f.store.list().is_empty());
    let p = f.pack(&m, true, &[(worker_name(), b"data")]);
    f.store.install(&p).unwrap();
    assert!(!f.store.list()[0].enabled);
    f.store.enable(&m.id, true).unwrap();
    let pkg = f.store.list().remove(0);
    assert!(pkg.active());
    let exe = pkg.executable().unwrap();
    fs::write(&exe, b"changed").unwrap();
    assert!(pkg.executable().is_err());
    assert!(!f.store.list()[0].active());
    f.store.enable(&m.id, false).unwrap();
    assert!(f.store.enable(&m.id, true).is_err());
    assert!(!f.store.list()[0].active());
    f.store.uninstall(&m.id).unwrap();
    assert!(f.store.list().is_empty());
}
#[test]
fn bad_update_cannot_break_working_package_or_write_outside_it() {
    let mut f = Fixture::new();
    let mut m = f.manifest();
    let p = f.pack(&m, true, &[(worker_name(), b"data")]);
    f.store.install(&p).unwrap();
    f.store.enable(&m.id, true).unwrap();
    let p = f.pack(&m, true, &[(worker_name(), b"wrong")]);
    assert!(f.store.install(&p).is_err());
    assert!(f.store.list()[0].active());
    m.files.insert("../../escape".into(), sha(b"bad"));
    let p = f.pack(
        &m,
        true,
        &[(worker_name(), b"data"), ("../../escape", b"bad")],
    );
    assert!(f.store.install(&p).is_err());
    assert!(!f.root.join("escape").exists());
    assert!(f.store.uninstall("..").is_err());
    assert!(f.store.enable("a/b", false).is_err());
    assert!(f.store.list()[0].active());
}
#[test]
fn portable_associations_are_data_only() {
    let mut f = Fixture::new();
    let mut m = Manifest {
        api: 2,
        id: "alt".into(),
        name: "Lyric".into(),
        version: "1.0.0".into(),
        kind: Kind::Sidecar,
        suffixes: vec!["custom.lrc".into()],
        ..Default::default()
    };
    let p = f.pack(&m, false, &[]);
    f.store.install(&p).unwrap();
    f.store.enable(&m.id, true).unwrap();
    assert!(f.store.list()[0].active());
    assert!(f.store.list()[0].command().is_err());
    for ext in ["../input.lrc", "input.exe", "https://x.lrc", "a\\b.lrc"] {
        m.suffixes = vec![ext.to_string()];
        let p = f.pack(&m, false, &[]);
        assert!(f.store.install(&p).is_err());
    }
}
#[test]
fn capabilities_follow_declarations_without_vendor_ids() {
    fn item(kind: Kind, requires: Vec<Kind>) -> Plugin {
        Plugin {
            info: Manifest {
                kind,
                version: "1.0.0".into(),
                requires: requires.into_iter().map(Into::into).collect(),
                id: format!("third-party-{kind:?}"),
                ..Default::default()
            },
            dir: PathBuf::new(),
            enabled: true,
            problem: String::new(),
        }
    }
    let mut plugins = [
        item(Kind::Translation, vec![Kind::Lyrics]),
        item(Kind::JsProvider, vec![Kind::Javascript]),
        item(Kind::Javascript, vec![]),
    ];
    assert!(
        Available::resolve(&plugins)
            .missing(&plugins[0].info)
            .is_none()
    );
    plugins[2].enabled = false;
    assert_eq!(
        Available::resolve(&plugins)
            .missing(&plugins[0].info)
            .map(Requirement::kind),
        Some(Kind::Lyrics)
    );
    plugins[2].enabled = true;
    plugins[2].info.requires.push(Kind::Translation.into());
    let cycle = Available::resolve(&plugins);
    assert!(plugins.iter().all(|p| cycle.missing(&p.info).is_some()));
}

#[test]
fn disabled_or_missing_dependencies_are_not_active() {
    let mut f = Fixture::new();
    let mut m = f.manifest();
    m.requires.push(Kind::Lyrics.into());
    let p = f.pack(&m, true, &[(worker_name(), b"data")]);
    f.store.install(&p).unwrap();
    f.store.enable(&m.id, true).unwrap();
    assert!(f.store.list()[0].enabled && !f.store.list()[0].active());
    let mut front = f.manifest();
    front.kind = Kind::Lyrics;
    front.id = "ui".into();
    let p = f.pack(&front, true, &[(worker_name(), b"data")]);
    f.store.install(&p).unwrap();
    f.store.enable("ui", true).unwrap();
    assert!(f.store.list().iter().all(Plugin::active));
    f.store.enable("ui", false).unwrap();
    assert!(!f.store.list().iter().any(Plugin::active));
}

#[test]
fn script_packages_do_not_smuggle_native_code_or_inherit_grants() {
    let mut f = Fixture::new();
    let mut host = f.manifest();
    host.kind = Kind::Javascript;
    host.id = "js-engine".into();
    let p = f.pack(&host, true, &[(worker_name(), b"data")]);
    f.store.install(&p).unwrap();
    f.store.enable(&host.id, true).unwrap();
    let code = b"function run() { return {}; }";
    let mut m = Manifest {
        api: 2,
        id: "test-command".into(),
        name: "Command".into(),
        version: "1.0.0".into(),
        kind: Kind::JsCommand,
        files: BTreeMap::from([("main.js".to_string(), sha(code))]),
        requires: vec![Kind::Javascript.into()],
        domains: vec!["example.org".into()],
        ..Default::default()
    };
    let p = f.pack(&m, false, &[("main.js", code)]);
    f.store.install(&p).unwrap();
    assert!(f.store.permit(&m.id, "example.org", true).is_err());
    f.store.enable(&m.id, true).unwrap();
    let current = |store: &Store| {
        store
            .list()
            .into_iter()
            .find(|p| p.info.id == "test-command")
            .unwrap()
    };
    assert!(current(&f.store).grants().is_empty());
    for host in ["other.example.org", "EXAMPLE.ORG", "localhost", "127.0.0.1"] {
        assert!(f.store.permit(&m.id, host, true).is_err());
    }
    f.store.permit(&m.id, "example.org", true).unwrap();
    assert_eq!(
        current(&f.store).grants(),
        BTreeSet::from(["example.org".into()])
    );
    let mut wrong = m.clone();
    wrong.files.insert(worker_name().into(), sha(b"data"));
    let p = f.pack(
        &wrong,
        false,
        &[("main.js", code), (worker_name(), b"data")],
    );
    assert!(f.store.install(&p).is_err());
    let mut other = host.clone();
    other.id = m.id.clone();
    let p = f.pack(&other, true, &[(worker_name(), b"data")]);
    assert!(f.store.install(&p).is_err());
    assert!(current(&f.store).active());
    m.version = "2.0.0".into();
    let p = f.pack(&m, false, &[("main.js", code)]);
    f.store.install(&p).unwrap();
    assert!(!current(&f.store).enabled);
    assert!(current(&f.store).grants().is_empty());
    for name in [
        "*.example.org",
        "example.org:443",
        "https://example.org",
        "127.0.0.1",
        "x.local",
        "x.lan",
        "x..org",
    ] {
        m.domains = vec![name.into()];
        let p = f.pack(&m, false, &[("main.js", code)]);
        assert!(f.store.install(&p).is_err());
    }
}

#[test]
fn repair_trusted_worker_preserves_existing_data() {
    let mut f = Fixture::new();
    let m = f.manifest();
    let p = f.pack(&m, true, &[(worker_name(), b"data")]);
    let dest = f.store.root().join(&m.id);
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("note"), b"preserve").unwrap();
    assert!(f.store.install(&p).is_err());
    fs::write(dest.join(worker_name()), b"data").unwrap();
    f.store.install(&p).unwrap();
    assert!(!f.store.list()[0].enabled);
    assert!(
        fs::read_dir(f.store.root())
            .unwrap()
            .flatten()
            .any(|d| d.path().join("note").exists())
    );
    f.store.enable(&m.id, true).unwrap();
    f.store.uninstall(&m.id).unwrap();
    assert!(f.store.list().is_empty());
}

#[test]
fn detached_publisher_trust_binds_every_manifest_byte() {
    use ring::signature::{Ed25519KeyPair, KeyPair};
    let signer = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let body = br#"{"api":2,"id":"sample"}"#;
    let mut msg = b"SideB-SBP-2\0".to_vec();
    msg.extend_from_slice(body);
    let sig = signer
        .sign(&msg)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let raw = format!(r#"{{"api":2,"id":"sample","signature":"{sig}"}}"#);
    let key = signer.public_key().as_ref();
    assert!(verify_signature(raw.as_bytes(), &sig, key).is_ok());
    assert!(verify_signature(raw.replace("sample", "edited").as_bytes(), &sig, key).is_err());
    assert!(verify_signature(raw.as_bytes(), &sig, include_bytes!("official.ed25519")).is_err());
    assert!(verify_signature(body, &sig, key).is_err());
}

#[test]
fn provider_scope_and_api_are_strict() {
    let mut f = Fixture::new();
    let code = b"return {}";
    let mut m:Manifest=serde_json::from_value(serde_json::json!({
        "id":"fixture","kind":"js-provider","api":2,"version":"2.0.0","name":"fixture","description":"test","requires":["javascript"],
        "files":{"main.js":sha(code)},"domains":["example.org"],
        "sources":[{"id":"a","name":"A","domains":["example.org"],"capabilities":["lyrics.fetch"],"outputs":["line"]}]
    })).unwrap();
    let mut valid = |m: &Manifest| {
        let path = f.pack(m, false, &[("main.js", code)]);
        f.store.inspect(&path).is_ok()
    };
    assert!(valid(&m));
    m.api = 1;
    assert!(!valid(&m));
    m.api = 2;
    m.sources.push(m.sources[0].clone());
    assert!(!valid(&m));
    m.sources.pop();
    m.sources[0].domains = vec!["other.example.org".into()];
    assert!(!valid(&m));
    m.sources[0].domains = m.domains.clone();
    m.sources[0].capabilities.push("lyrics.supplement".into());
    assert!(!valid(&m));
    m.sources[0].outputs.push("translation".into());
    assert!(valid(&m) && m.sources[0].can_supplement());
    m.sources[0].capabilities.pop();
    assert!(valid(&m) && !m.sources[0].can_supplement());
    m.sources[0].capabilities = vec!["lyrics.refresh".into()];
    assert!(!valid(&m));
    m.sources.clear();
    assert!(!valid(&m));
}

#[test]
fn host_guard_precedes_replacement_and_quarantines_in_place() {
    let mut f = Fixture::new();
    let mut m = f.manifest();
    m.compatibility = Some(Compatibility {
        host: format!(">={}", env!("CARGO_PKG_VERSION")).parse().unwrap(),
    });
    let package = f.pack(&m, true, &[(worker_name(), b"data")]);
    f.store.install(&package).unwrap();
    f.store.enable(&m.id, true).unwrap();
    let dir = f.store.root.join(&m.id);
    let config = dir.join("user.json");
    fs::write(&config, b"keep").unwrap();
    m.compatibility = Some(Compatibility {
        host: ">=99.0.0".parse().unwrap(),
    });
    let future = f.pack(&m, true, &[(worker_name(), b"data")]);
    assert!(
        f.store
            .install(&future)
            .unwrap_err()
            .to_string()
            .contains("99.0.0")
    );
    assert!(f.store.list()[0].active());
    fs::write(dir.join("plugin.json"), serde_json::to_vec(&m).unwrap()).unwrap();
    let p = &f.store.list()[0];
    assert!(p.enabled && !p.active() && p.problem.contains("99.0.0"));
    assert!(f.store.enable(&m.id, true).is_err());
    assert_eq!(fs::read(&config).unwrap(), b"keep");
}

#[test]
fn host_floor_and_versioned_worker_selection() {
    let mut f = Fixture::new();
    let mut m = f.manifest();
    m.kind = Kind::Javascript;
    m.id = "javascript".into();
    let old = f.pack(&m, true, &[(worker_name(), b"data")]);
    assert!(
        f.store
            .inspect(&old)
            .unwrap_err()
            .to_string()
            .contains("2.0.0")
    );
    for (id, v) in [("alpha", "1.9.0"), ("beta", "2.10.0"), ("gamma", "3.0.0")] {
        m.id = id.into();
        m.version = v.into();
        let file = f.pack(&m, true, &[(worker_name(), b"data")]);
        f.store.install(&file).unwrap();
        f.store.enable(id, true).unwrap();
    }
    let mut consumer = f.manifest();
    consumer.requires =
        serde_json::from_str(r#"[{"capability":"javascript","version":">=2.9.0, <3.0.0"}]"#)
            .unwrap();
    let all = f.store.list();
    assert!(Available::resolve(&all).missing(&consumer).is_none());
    assert_eq!(consumer.javascript(&all).unwrap().info.id, "beta");
    f.store.enable("beta", false).unwrap();
    let all = f.store.list();
    assert!(Available::resolve(&all).missing(&consumer).is_some());
    assert!(consumer.javascript(&all).is_none());
    consumer.requires.push(Kind::Javascript.into());
    let invalid = f.pack(&consumer, true, &[(worker_name(), b"data")]);
    assert!(f.store.inspect(&invalid).is_err());
}

#[test]
fn music_provider_is_scoped_and_not_a_lyrics_provider() {
    let mut fixture = Fixture::new();
    let code = b"return {rows:[]}";
    let mut m:Manifest=serde_json::from_value(serde_json::json!({
        "api":2,"kind":"provider","name":"Test","id":"example-music","description":"test","version":"1.0.0",
        "requires":["javascript"],"files":{"main.js":sha(code)},"domains":["example.org"],
        "provider":{"protocol":1,"auth":"qr","actions":["favorite"]}
    })).unwrap();
    let mut valid = |m: &Manifest| {
        let path = fixture.pack(m, false, &[("main.js", code)]);
        fixture.store.inspect(&path).is_ok()
    };
    assert!(valid(&m));
    assert!(!m.kind.provides(Kind::Lyrics));
    let mut groups = BTreeMap::from([
        ("auth".to_owned(), m.domains.clone()),
        ("catalog".into(), m.domains.clone()),
        ("write".into(), vec![]),
        ("media".into(), vec![]),
    ]);
    m.provider.as_mut().unwrap().network = Some(groups.clone());
    assert!(valid(&m));
    groups.insert("media".into(), vec!["other.org".into()]);
    m.provider.as_mut().unwrap().network = Some(groups);
    assert!(!valid(&m));
    m.provider.as_mut().unwrap().network = None;
    m.provider.as_mut().unwrap().auth = "browser".into();
    assert!(!valid(&m));
    m.provider.as_mut().unwrap().auth = "webview".into();
    assert!(!valid(&m));
    m.provider.as_mut().unwrap().auth = "qr".into();
    m.provider.as_mut().unwrap().actions.push("favorite".into());
    assert!(!valid(&m));
    m.provider = None;
    assert!(!valid(&m));
}
