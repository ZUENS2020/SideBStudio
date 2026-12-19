//! Cross-repository conformance probe. Run through tools/check_catalog.py.
//! Only reads and writes the isolated fixture tree. No plugin is executed.
use sideb_engine::plugins::Store;
use std::{fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(std::env::args_os().nth(1).expect("fixture root"));
    assert!(root.join("test-ui.flag").is_file());
    let store = Store::at(root.join("Plugins"), root.join("none.json"));
    for file in fs::read_dir(root.join("examples")).unwrap() {
        let path = file.unwrap().path();
        let id = store
            .inspect(&path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            .id;
        store.install(&path).unwrap();
        store.uninstall(&id).unwrap();
    }
    for file in fs::read_dir(root.join("invalid")).unwrap() {
        let path = file.unwrap().path();
        assert!(store.inspect(&path).is_err(), "accepted {}", path.display());
    }
    for file in fs::read_dir(root.join("manifests")).unwrap() {
        let path = file.unwrap().path();
        store
            .market_manifest(&fs::read(&path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }

    let install = |file: &str| store.install(&root.join(format!("{file}.sbp")));
    let enable = |file| {
        let m = install(file).unwrap();
        store.enable(&m.id, true).unwrap();
    };
    let get = |id: &str| store.list().into_iter().find(|p| p.info.id == id).unwrap();
    enable("child");
    assert!(!get("child").active());
    enable("base");
    assert!(get("child").active());
    assert!(install("upgrade").is_err());
    assert_eq!(get("base").info.version, "1.0.0");
    assert!(get("child").active());
    store.enable("base", false).unwrap();
    assert!(!get("child").active());
    store.enable("base", true).unwrap();
    assert!(get("child").active());
    install("other").unwrap();
    assert!(store.enable("other", true).is_err());
    assert!(get("child").active());
    store.enable("child", false).unwrap();
    store.enable("other", true).unwrap();
    assert!(store.enable("child", true).is_err());
    store.enable("other", false).unwrap();
    store.enable("child", true).unwrap();
    store.uninstall("base").unwrap();
    assert!(!get("child").active());
    enable("base");
    assert!(get("child").active());
    enable("left");
    enable("right");
    assert!(get("left").problem.contains("循环依赖"));
    assert!(get("right").problem.contains("循环依赖"));

    for (profile, expected) in [
        ("empty", 0),
        ("essential", 3),
        ("many", 53),
        ("declarative", 53),
        ("visible", 53),
    ] {
        let test = Store::at(root.join(profile).join("Plugins"), root.join("none.json"));
        let all = test.list();
        for p in &all {
            assert!(p.active(), "{profile}: {}: {}", p.info.id, p.problem);
        }
        assert_eq!(expected, all.len(), "{profile}");
    }
}
