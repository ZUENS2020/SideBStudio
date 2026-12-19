use super::*;
use plugins::{Kind, Store};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::{fs, io::Write, path::Path};

const URL: &str =
    "https://raw.githubusercontent.com/ZUENS2020/SideB-Essentials/main/essentials-2.1.json";
// Only remember unfinished installation work. The package list and pins
// always come from the current remote manifest.
fn pending(dir: &Path) -> bool {
    let queue = dir.join("essentials-pending");
    if queue.is_dir() {
        return true;
    }
    let plugins = dir.join("Plugins");
    !dir.join("library.sqlite").exists()
        && !dir.join("player.json").exists()
        && (!plugins.exists() || fs::read_dir(plugins).is_ok_and(|mut r| r.next().is_none()))
        && fs::create_dir(&queue).is_ok()
        && fs::File::create_new(queue.join(".fresh")).is_ok()
}
pub fn prepare() -> bool {
    std::env::var_os("SIDEB_CATALOG").is_none() && pending(&home())
}

// A remote entry can only bootstrap the matching, signed local protocol.
fn basic_kind(id: &str) -> Option<Kind> {
    match id {
        "lyrics" => Some(Kind::Lyrics),
        "translation" => Some(Kind::Translation),
        "javascript" => Some(Kind::Javascript),
        _ => None,
    }
}
fn pins(data: &[u8]) -> media::Result<BTreeMap<String, market::Pin>> {
    let value: serde_json::Value = serde_json::from_slice(data)?;
    if value["schema"] != 1 {
        return Err("无效基础插件清单".into());
    }
    let mut result = BTreeMap::new();
    let target = value["targets"]["windows-x86_64"]
        .as_object()
        .ok_or("缺少 Windows 清单")?;
    for (id, entry) in target {
        if basic_kind(id).is_none() {
            continue;
        }
        let mut item = entry.clone();
        let obj = item.as_object_mut().ok_or("基础插件缺失")?;
        obj.remove("revision");
        obj.remove("version");
        let pin: market::Pin = serde_json::from_value(item)?;
        if pin.repository != "ZUENS2020/SideB-Official-Plugins" {
            return Err("基础插件来源错误".into());
        }
        pin.url()?;
        result.insert(id.to_owned(), pin);
    }
    Ok(result)
}

fn download(store: &Store, id: &str, pin: &market::Pin) -> media::Result<()> {
    let raw = github::fetch(&pin.url()?, 32 * 1024 * 1024, 35)?;
    if format!("{:x}", Sha256::digest(&raw)) != pin.sha256 {
        return Err("基础插件摘要不匹配".into());
    }
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(&raw)?;
    let m = store.inspect(file.path())?;
    if m.id != id || Some(m.kind) != basic_kind(id) || m.signature.is_none() {
        return Err("基础插件校验失败".into());
    }
    // Install privately, then publish the complete directory in a single rename.
    // A concurrent manual install always takes precedence.
    fs::create_dir_all(store.root())?;
    let temp = tempfile::tempdir_in(store.root().parent().ok_or("无效路径")?)?;
    let staging = Store::at(temp.path().join("Plugins"), store.catalog.clone());
    staging.install(file.path())?;
    staging.enable(id, true)?;
    let dest = store.root().join(id);
    if !dest.exists() {
        fs::rename(staging.root().join(id), dest)?;
    }
    Ok(())
}

fn run(store: &Store) -> bool {
    let Some(dir) = store.root().parent() else {
        return false;
    };
    let queue = dir.join("essentials-pending");
    let Ok(live) = github::fetch(URL, 65536, 30).and_then(|data| pins(&data)) else {
        return false;
    };
    apply(store, &queue, live)
}
fn apply(store: &Store, queue: &Path, live: BTreeMap<String, market::Pin>) -> bool {
    let fresh = queue.join(".fresh");
    if fresh.exists() {
        for id in live.keys() {
            if fs::File::create(queue.join(id)).is_err() {
                return false;
            }
        }
        if fs::remove_file(fresh).is_err() {
            return false;
        }
    }
    let mut changed = false;
    let Ok(entries) = fs::read_dir(queue) else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(id) = entry.file_name().into_string() else {
            continue;
        };
        let Some(pin) = live.get(&id) else {
            // Discard obsolete retry markers from previous releases.
            if entry.metadata().is_ok_and(|m| m.is_file() && m.len() == 0) {
                let _ = fs::remove_file(entry.path());
            }
            continue;
        };
        if !store.root().join(&id).exists() {
            if download(store, &id, pin).is_err() {
                continue;
            }
            changed = true;
        }
        let _ = fs::remove_file(entry.path());
    }
    let _ = fs::remove_dir(queue);
    changed
}

pub fn start(u: &Studio, pending: bool) {
    if !pending {
        return;
    }
    let weak = u.as_weak();
    Timer::single_shot(Duration::from_millis(1700), move || {
        std::thread::spawn(move || {
            if run(&Store::local()) {
                let _ = weak.upgrade_in_event_loop(|u| {
                    extensions::manage(&u, "reload".into(), String::new(), String::new(), None)
                });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_only_and_partial_retry() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        assert!(pending(p));
        fs::write(p.join("library.sqlite"), []).unwrap();
        assert!(pending(p));
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("library.sqlite"), []).unwrap();
        assert!(!pending(d.path()));
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("Plugins/ncm")).unwrap();
        assert!(!pending(d.path()));
    }
    #[test]
    fn obsolete_markers_never_trigger_a_local_install() {
        let d = tempfile::tempdir().unwrap();
        let store = Store::at(d.path().join("Plugins"), d.path().join("catalog"));
        let queue = d.path().join("essentials-pending");
        fs::create_dir(&queue).unwrap();
        fs::write(queue.join("lrclib"), []).unwrap();
        assert!(!apply(&store, &queue, BTreeMap::new()));
        assert!(!queue.exists());
        assert!(store.list().is_empty());
    }
    #[test]
    fn restrict_essentials_source() {
        let lock = include_str!("../tools/essentials.lock.json");
        assert_eq!(pins(lock.as_bytes()).unwrap().len(), 3);
        assert!(pins(&lock.replace("SideB-Official-Plugins", "Other").into_bytes()).is_err());
        assert!(
            pins(br#"{"schema":1,"targets":{"windows-x86_64":{"lrclib":{}}}}"#)
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    #[ignore = "uses GitHub and an isolated profile"]
    fn live_defaults() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let store = Store::at(p.join("Plugins"), p.join("catalog"));
        assert!(pending(p));
        assert!(run(&store));
        let installed = store.list();
        assert_eq!(installed.len(), 3);
        assert!(installed.iter().all(|p| p.active()));
        let js = installed
            .iter()
            .find(|p| p.info.id == "javascript")
            .unwrap();
        assert_eq!(js.info.session_protocol, Some(1));
        assert!(!store.root().join("lrclib").exists());
        fs::write(p.join("library.sqlite"), []).unwrap();
        store.uninstall("translation").unwrap();
        assert!(!pending(p));
    }
}
