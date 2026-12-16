use super::*;
use plugins::Store;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::{fs, io::Write, path::Path};

const IDS: [&str; 4] = ["lyrics", "translation", "javascript", "lrclib"];
const URL: &str =
    "https://raw.githubusercontent.com/ZUENS2020/SideB-Essentials/main/essentials.json";
const LOCK: &[u8] = include_bytes!("../tools/essentials.lock.json");

// Record intent before Deck creates the library. Only unfinished downloads retry.
fn pending(dir: &Path) -> Vec<&'static str> {
    let queue = dir.join("essentials-pending");
    let plugins = dir.join("Plugins");
    if !queue.exists()
        && !dir.join("library.sqlite").exists()
        && !dir.join("player.json").exists()
        && (!plugins.exists() || fs::read_dir(&plugins).is_ok_and(|mut r| r.next().is_none()))
        && fs::create_dir(&queue).is_ok()
    {
        for id in IDS {
            let _ = fs::File::create_new(queue.join(id));
        }
    }
    IDS.into_iter()
        .filter(|id| {
            let marker = queue.join(id);
            if !marker.is_file() {
                return false;
            }
            if plugins.join(id).exists() {
                let _ = fs::remove_file(marker);
                return false;
            }
            true
        })
        .collect()
}
pub fn prepare() -> Vec<&'static str> {
    if std::env::var_os("SIDEB_CATALOG").is_some() {
        return vec![];
    }
    pending(&home())
}

fn pins(data: &[u8]) -> media::Result<BTreeMap<String, market::Pin>> {
    let value: serde_json::Value = serde_json::from_slice(data)?;
    if value["schema"] != 1 {
        return Err("无效基础插件清单".into());
    }
    let mut result = BTreeMap::new();
    for id in IDS {
        let mut item = value["targets"]["windows-x86_64"][id].clone();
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
    let raw = github::fetch(&pin.url()?, 32 * 1024 * 1024, "35")?;
    if format!("{:x}", Sha256::digest(&raw)) != pin.sha256 {
        return Err("基础插件摘要不匹配".into());
    }
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(&raw)?;
    let m = store.inspect(file.path())?;
    let valid = if id == "lrclib" {
        m.kind == "js-provider" && m.domains == ["lrclib.net"] && m.requires == ["javascript"]
    } else {
        m.kind == id && m.signature.is_some()
    };
    if m.id != id || !valid {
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

fn run(store: &Store, ids: Vec<&str>) -> bool {
    let Some(dir) = store.root().parent() else {
        return false;
    };
    let queue = dir.join("essentials-pending");
    let Ok(locked) = pins(LOCK) else { return false };
    let live = github::fetch(URL, 65536, "12")
        .and_then(|data| pins(&data))
        .ok();
    let mut changed = false;
    for id in ids {
        let fallback = &locked[id];
        let pin = live.as_ref().map(|x| &x[id]).unwrap_or(fallback);
        if !store.root().join(id).exists() {
            if download(store, id, pin).is_err()
                && (pin.sha256 == fallback.sha256 || download(store, id, fallback).is_err())
            {
                continue;
            }
            changed = true;
        }
        let _ = fs::remove_file(queue.join(id));
    }
    let _ = fs::remove_dir(queue);
    changed
}

pub fn start(u: &Studio, ids: Vec<&'static str>) {
    if ids.is_empty() {
        return;
    }
    let weak = u.as_weak();
    Timer::single_shot(Duration::from_millis(1700), move || {
        std::thread::spawn(move || {
            if run(&Store::local(), ids) {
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
        assert_eq!(pending(p), IDS);
        fs::write(p.join("library.sqlite"), []).unwrap();
        fs::create_dir_all(p.join("Plugins/lyrics")).unwrap();
        assert_eq!(pending(p), IDS[1..]);
        fs::remove_dir(p.join("Plugins/lyrics")).unwrap();
        assert_eq!(pending(p), IDS[1..]);
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("library.sqlite"), []).unwrap();
        assert!(pending(d.path()).is_empty());
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("Plugins/ncm")).unwrap();
        assert!(pending(d.path()).is_empty());
    }
    #[test]
    fn restrict_essentials_source() {
        assert_eq!(pins(LOCK).unwrap().len(), 4);
        assert!(
            pins(
                std::str::from_utf8(LOCK)
                    .unwrap()
                    .replace("SideB-Official-Plugins", "Other")
                    .as_bytes()
            )
            .is_err()
        );
    }
    #[test]
    #[ignore = "uses GitHub and an isolated profile"]
    fn live_defaults() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let store = Store::at(p.join("Plugins"), p.join("catalog"));
        assert!(run(&store, pending(p)));
        assert_eq!(store.list().len(), 4);
        assert!(store.list().iter().all(|p| p.active()));
        assert!(!store.root().join("lrclib/grants.json").exists());
        fs::write(p.join("library.sqlite"), []).unwrap();
        store.uninstall("lrclib").unwrap();
        assert!(pending(p).is_empty());
    }
}
