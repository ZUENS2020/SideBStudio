//! The registry is read only on demand. Never follow a URL supplied by a listing.
use super::*;
use plugins::{Manifest, Store};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::Read,
    process::Stdio,
    sync::{Mutex, OnceLock},
};
const INDEX: &str =
    "https://raw.githubusercontent.com/ZUENS2020/SideB-Plugins/main/index.json?schema=2";
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    schema: u32,
    packages: Vec<Entry>,
}
#[derive(serde::Deserialize)]
struct Entry {
    id: String,
    version: String,
    revision: u32,
    manifest: String,
    #[serde(flatten)]
    pin: Pin,
}
#[derive(Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub repository: String,
    pub commit: String,
    path: String,
    sha256: String,
}
fn hex(s: &str, n: usize) -> bool {
    s.len() == n
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn part(s: &str) -> bool {
    !matches!(s, "" | "." | "..")
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}
impl Pin {
    fn url(&self) -> media::Result<String> {
        let (owner, repo) = self.repository.split_once('/').ok_or("无效插件仓库")?;
        if owner.is_empty()
            || owner.len() > 39
            || owner.starts_with('-')
            || !owner
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
            || repo.len() > 100
            || !part(repo)
            || self.path.len() > 512
            || !self.path.ends_with(".sbp")
            || !self.path.split('/').all(part)
            || !hex(&self.commit, 40)
            || self.commit.bytes().all(|c| c == b'0')
            || !hex(&self.sha256, 64)
        {
            return Err("无效的插件仓库、提交号、路径或摘要".into());
        }
        Ok(format!(
            "https://raw.githubusercontent.com/{}/{}/{}",
            self.repository, self.commit, self.path
        ))
    }
}
pub type Listings = BTreeMap<String, (Manifest, Pin)>;
fn listings() -> &'static Mutex<Listings> {
    static CACHE: OnceLock<Mutex<Listings>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}
pub fn cached() -> Listings {
    listings().lock().unwrap().clone()
}
fn fetch(url: &str, limit: u64) -> media::Result<Vec<u8>> {
    #[cfg(windows)]
    let curl = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("找不到系统目录")?)
        .join("System32/curl.exe");
    #[cfg(not(windows))]
    let curl = "curl";
    let mut child = platform::command(curl)
        .args([
            "-q",
            "--fail",
            "--silent",
            "--proto",
            "=https",
            "--connect-timeout",
            "8",
            "--max-time",
            "45",
            "--max-filesize",
            &limit.to_string(),
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("无法启动系统 curl · {e}"))?;
    let mut bytes = vec![];
    let result = child
        .stdout
        .take()
        .unwrap()
        .take(limit + 1)
        .read_to_end(&mut bytes);
    if bytes.len() as u64 > limit || result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    if !status.success() || bytes.is_empty() || bytes.len() as u64 > limit {
        return Err("无法从 GitHub 读取插件市场，请检查网络或从文件安装".into());
    }
    Ok(bytes)
}
fn parse(store: &Store, bytes: &[u8]) -> media::Result<Listings> {
    let index: Index = serde_json::from_slice(bytes)?;
    if index.schema != 2 {
        return Err("插件市场索引版本不受支持".into());
    }
    let mut result = Listings::new();
    let mut owners = BTreeMap::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut best = BTreeMap::new();
    for item in index.packages {
        item.pin.url()?;
        let parts = item
            .version
            .split('.')
            .map(|n| n.parse::<u64>())
            .collect::<Result<Vec<_>, _>>()?;
        if parts.len() != 3
            || item.version != format!("{}.{}.{}", parts[0], parts[1], parts[2])
            || item.revision == 0
        {
            return Err("无效的插件版本".into());
        }
        let rank = (parts, item.revision);
        if !seen.insert((item.id.clone(), rank.clone()))
            || owners
                .insert(item.id.clone(), item.pin.repository.clone())
                .is_some_and(|old| old != item.pin.repository)
        {
            return Err("插件来源或版本冲突".into());
        }
        // Native manifests must match the release's platform and exact trust pins.
        if let Ok(meta) = store.market_manifest(item.manifest.as_bytes()) {
            if meta.signature.is_some() && item.pin.repository != "ZUENS2020/SideB-Official-Plugins"
            {
                return Err("官方签名包来源不一致".into());
            }
            if meta.id != item.id || meta.version != item.version {
                return Err("索引与插件身份不符".into());
            }
            if best.get(&item.id).is_none_or(|prev| prev < &rank) {
                best.insert(item.id.clone(), rank);
                result.insert(item.id, (meta, item.pin));
            }
        }
    }
    if result.is_empty() {
        return Err("没有适用于此版本的插件".into());
    }
    Ok(result)
}
pub fn refresh(store: &Store) -> media::Result<String> {
    let items = parse(store, &fetch(INDEX, 2 * 1024 * 1024)?)?;
    let count = items.len();
    *listings().lock().unwrap() = items;
    Ok(format!("Side B 插件市场 · {count} 个兼容插件 · GitHub"))
}
pub fn install(store: &Store, meta: &Manifest, pin: &Pin) -> media::Result<Manifest> {
    let raw = fetch(&pin.url()?, 32 * 1024 * 1024)?;
    if format!("{:x}", Sha256::digest(&raw)) != pin.sha256 {
        return Err("下载校验失败，已取消安装".into());
    }
    let mut file = tempfile::NamedTempFile::new()?;
    std::io::Write::write_all(&mut file, &raw)?;
    if store.inspect(file.path())? != *meta {
        return Err("插件包与市场清单不一致".into());
    }
    store.install(file.path())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_pinned_github_paths() {
        let mut pin = Pin {
            repository: "artist/theme".into(),
            commit: "a".repeat(40),
            path: "dist/ui.sbp".into(),
            sha256: "f".repeat(64),
        };
        assert!(
            pin.url()
                .unwrap()
                .ends_with(&format!("artist/theme/{}/dist/ui.sbp", pin.commit))
        );
        for v in [
            "main",
            "v1",
            "abcd",
            "0000000000000000000000000000000000000000",
        ] {
            pin.commit = v.into();
            assert!(pin.url().is_err());
        }
        pin.commit = "a".repeat(40);
        for v in [
            "../a.sbp",
            "/a.sbp",
            "d//a.sbp",
            "a?x.sbp",
            "%2f.sbp",
            "x#y.sbp",
            "a{b,c}.sbp",
        ] {
            pin.path = v.into();
            assert!(pin.url().is_err());
        }
        pin.path = "ok.sbp".into();
        for v in ["https://x/y", "a/..", "a/b/c", "a@b/c", "a/-?x"] {
            pin.repository = v.into();
            assert!(pin.url().is_err());
        }
    }
    #[test]
    fn sort_compatible_builds_and_reject_conflicting_pins() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::at(tmp.path().join("plugins"), tmp.path().join("catalog"));
        let item = |version: &str, revision: u32| {
            serde_json::json!({
                "id":"local-test","version":version,"revision":revision,"repository":"author/repo",
                "commit":"1".repeat(40),"path":format!("v{version}/{revision}.sbp"),"sha256":"c".repeat(64),
                "manifest":serde_json::json!({"api":1,"id":"local-test","name":"fixture","version":version,"description":"","kind":"sidecar","suffixes":["test.lrc"],"requires":["lyrics"]}).to_string()
            })
        };
        let read = |a, b| {
            parse(
                &store,
                &serde_json::to_vec(&serde_json::json!({"schema":2,"packages":[a,b]})).unwrap(),
            )
        };
        let latest = item("1.10.0", 1);
        assert_eq!(
            read(latest.clone(), item("1.9.0", 2)).unwrap()["local-test"]
                .0
                .version,
            "1.10.0"
        );
        assert_eq!(
            read(item("1.10.0", 2), latest.clone()).unwrap()["local-test"]
                .1
                .path,
            "v1.10.0/2.sbp"
        );
        assert!(read(latest.clone(), latest.clone()).is_err());
        let mut other = item("2.0.0", 1);
        other["repository"] = "other/repo".into();
        assert!(read(latest, other).is_err());
    }
    #[test]
    fn rejects_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let s = Store::at(tmp.path().join("plugins"), tmp.path().join("catalog"));
        assert!(parse(&s, br#"[{"manifest":"{}","sha256":"../../bad"}]"#).is_err());
    }
    #[test]
    #[ignore = "live marketplace"]
    fn live_install() {
        let tmp = tempfile::tempdir().unwrap();
        let s = Store::at(
            tmp.path().join("plugins"),
            std::path::PathBuf::from(std::env::var_os("SIDEB_CATALOG").unwrap()),
        );
        refresh(&s).unwrap();
        let list = cached();
        let (m, sha) = &list["ncm"];
        assert_eq!(sha.repository, "ZUENS2020/SideB-Official-Plugins");
        let mut invalid = sha.clone();
        invalid.sha256 = "0".repeat(64);
        assert!(install(&s, m, &invalid).is_err());
        assert!(!s.root().join("ncm").exists());
        install(&s, m, sha).unwrap();
        let path = s.root().join("ncm/plugin.json");
        std::fs::remove_file(&path).unwrap();
        install(&s, m, sha).unwrap();
        s.enable("ncm", true).unwrap();
        assert!(s.list()[0].active());
        s.uninstall("ncm").unwrap();
        assert!(s.list().is_empty());
    }
}
