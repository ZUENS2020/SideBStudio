//! Non-secret, per-account settings. No filesystem access until a source opts in.
use super::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

const LIMIT: usize = 16 * 1024;
#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
struct Data {
    quality: String,
    values: BTreeMap<String, Value>,
}

#[derive(Default)]
pub(super) struct Preferences {
    file: PathBuf,
    storage: bool,
    choices: Vec<(String, String)>,
    data: Mutex<Data>,
    writer: Mutex<()>,
}
impl Preferences {
    pub fn load(
        home: &Path,
        plugin: &str,
        host: &str,
        account: &str,
        profile: &Value,
    ) -> Result<Self> {
        let mut prefs = Self {
            storage: profile["storage"] == true,
            ..Default::default()
        };
        if let Some(list) = profile.get("qualities") {
            let list = list
                .as_array()
                .filter(|l| l.len() <= 12)
                .ok_or("音质选项无效")?;
            for item in list {
                let id = item["id"]
                    .as_str()
                    .filter(|s| safe_id(s))
                    .ok_or("音质标识无效")?;
                let name = item["title"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| {
                        !s.is_empty() && s.chars().count() <= 20 && !s.chars().any(char::is_control)
                    })
                    .ok_or("音质名称无效")?;
                if prefs.choices.iter().any(|(k, _)| k == id) {
                    return Err("音质选项重复".into());
                }
                prefs.choices.push((id.into(), name.into()));
            }
        }
        if !prefs.storage && prefs.choices.is_empty() {
            return Ok(prefs);
        }
        let key = Sha256::digest(format!("{plugin}\0{host}\0{account}"));
        prefs.file = home.join("ProviderData").join(format!("{key:x}.json"));
        let data = prefs.data.get_mut().unwrap();
        if prefs.file.try_exists()? {
            let meta = prefs.file.symlink_metadata()?;
            if !meta.is_file() || meta.len() > LIMIT as u64 {
                return Err("来源设置文件无效".into());
            }
            *data = serde_json::from_slice(&std::fs::read(&prefs.file)?)?;
        }
        if !prefs.choices.iter().any(|(id, _)| id == &data.quality) {
            data.quality = prefs
                .choices
                .first()
                .map(|p| p.0.clone())
                .unwrap_or_default();
        }
        Ok(prefs)
    }
    pub fn populate(&self, input: &mut Value) {
        let data = self.data.lock().unwrap();
        if self.storage {
            input["storage"] = json!(data.values);
        }
        if !self.choices.is_empty() {
            input["quality"] = json!(data.quality);
        }
    }
    pub fn title(&self) -> Option<String> {
        if self.choices.len() < 2 {
            return None;
        }
        let data = self.data.lock().unwrap();
        self.choices
            .iter()
            .find(|(id, _)| id == &data.quality)
            .map(|p| p.1.clone())
    }
    pub fn cycle(&self) -> Result<()> {
        self.edit(|data| {
            let index = self
                .choices
                .iter()
                .position(|(id, _)| id == &data.quality)
                .ok_or("来源没有音质选项")?;
            data.quality = self.choices[(index + 1) % self.choices.len()].0.clone();
            Ok(())
        })
    }
    pub fn patch(&self, patch: &Value) -> Result<()> {
        if !self.storage {
            return Err("来源未启用独立存储".into());
        }
        let fields = patch.as_object().ok_or("来源设置格式无效")?;
        self.edit(|data| {
            for (k, v) in fields {
                if !safe_id(k) {
                    return Err("来源设置键名无效".into());
                }
                if v.is_null() {
                    data.values.remove(k);
                } else {
                    data.values.insert(k.clone(), v.clone());
                }
            }
            Ok(())
        })
    }
    fn edit(&self, change: impl FnOnce(&mut Data) -> Result<()>) -> Result<()> {
        let _writer = self.writer.lock().unwrap();
        let mut updated = self.data.lock().unwrap().clone();
        change(&mut updated)?;
        if *self.data.lock().unwrap() == updated {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&updated)?;
        if bytes.len() > LIMIT || updated.values.len() > 64 {
            return Err("来源设置超出上限".into());
        }
        let dir = self.file.parent().ok_or("未启用来源设置")?;
        std::fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        temp.write_all(&bytes)?;
        temp.persist(&self.file)?;
        *self.data.lock().unwrap() = updated;
        Ok(())
    }
}

#[test]
fn account_scope_and_atomic_edits() {
    let dir = tempfile::tempdir().unwrap();
    let load = |id, host, user| {
        Preferences::load(
            dir.path(),
            id,
            host,
            user,
            &json!({"storage":true,
        "qualities":[{"id":"auto","title":"自动"},{"id":"high","title":"高"}]}),
        )
        .unwrap()
    };
    let first = load("demo", "example.org", "one");
    assert!(!dir.path().join("ProviderData").exists());
    first.patch(&json!({"size":7,"obsolete":true})).unwrap();
    first.cycle().unwrap();
    first.patch(&json!({"obsolete":null})).unwrap();
    assert!(first.patch(&json!({"size":"x".repeat(LIMIT)})).is_err());
    let mut v = json!({});
    load("demo", "example.org", "one").populate(&mut v);
    assert_eq!(v, json!({"quality":"high","storage":{"size":7}}));
    for other in [
        load("demo", "example.org", "two"),
        load("other", "example.org", "one"),
        load("demo", "other.org", "one"),
    ] {
        other.populate(&mut v);
        assert_eq!(v, json!({"quality":"auto","storage":{}}));
    }
}
