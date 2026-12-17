use super::{APP, Studio, github, media, platform};
use sha2::{Digest, Sha256};
use slint::ComponentHandle;
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/ZUENS2020/SideBStudio/releases/latest";
fn setup(tag: &str) -> String {
    format!("SideB-{tag}-Setup-x64.exe")
}
const LIMIT: u64 = 150 * 1024 * 1024;
#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(serde::Deserialize)]
struct Asset {
    name: String,
    size: Option<u64>,
    digest: Option<String>,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Update {
    tag: String,
    size: u64,
    hash: String,
}
const PUBLIC_KEY: &[u8; 32] = include_bytes!("update-key.pub");
impl Update {
    fn message(&self) -> String {
        format!(
            "SideB/stable/windows-x64/{}/{}/{}",
            self.tag, self.size, self.hash
        )
    }
    fn verify(&self, key: &[u8], signature: &[u8]) -> media::Result<()> {
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
            .verify(self.message().as_bytes(), signature)
            .map_err(|_| "安装包发布签名无效".into())
    }
}

struct Ready {
    meta: Update,
    signature: Vec<u8>,
    path: PathBuf,
    _guard: fs::File,
}
#[derive(Default)]
enum State {
    #[default]
    Check,
    Download(Update),
    Install(Ready),
}

fn version(input: &str) -> Option<[u64; 3]> {
    let mut parts = input.split('.');
    let mut result = [0; 3];
    for n in &mut result {
        let part = parts.next()?;
        *n = part.parse().ok()?;
        if part != n.to_string() {
            return None;
        }
    }
    parts.next().is_none().then_some(result)
}

fn check(bytes: &[u8], installed: &str) -> Option<Option<Update>> {
    let r: Release = serde_json::from_slice(bytes).ok()?;
    if r.draft || r.prerelease {
        return None;
    }
    let remote = version(r.tag_name.strip_prefix('v')?)?;
    let expected = setup(&r.tag_name);
    let mut assets = r.assets.into_iter().filter(|a| a.name == expected);
    let asset = assets.next()?;
    if assets.next().is_some() {
        return None;
    }
    if remote <= version(installed)? {
        return Some(None);
    }
    let size = asset.size?;
    let digest = asset.digest?;
    let hash = digest.strip_prefix("sha256:")?;
    if !(1..=LIMIT).contains(&size)
        || hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    Some(Some(Update {
        tag: r.tag_name,
        size,
        hash: hash.to_ascii_lowercase(),
    }))
}

fn cache() -> PathBuf {
    platform::home().join("Updates").join("SideB-pending.exe")
}

fn stream(
    mut source: impl Read,
    mut dest: impl Write,
    meta: &Update,
    mut progress: impl FnMut(u64),
) -> media::Result<()> {
    let mut sha = Sha256::new();
    let mut buf = [0; 65536];
    let mut total = 0;
    let mut last = 0;
    loop {
        let n = source.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > meta.size {
            return Err("安装包过大".into());
        }
        dest.write_all(&buf[..n])?;
        sha.update(&buf[..n]);
        let pct = total * 100 / meta.size;
        if pct >= last + 2 {
            progress(pct);
            last = pct
        }
    }
    if total != meta.size || format!("{:x}", sha.finalize()) != meta.hash {
        return Err("安装包校验失败".into());
    }
    Ok(())
}

fn download(meta: &Update, path: PathBuf, progress: impl FnMut(u64)) -> media::Result<Ready> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    let url = format!(
        "https://github.com/ZUENS2020/SideBStudio/releases/download/{}/{}",
        meta.tag,
        setup(&meta.tag)
    );
    let signature = github::fetch(&format!("{}.sig", url.trim_end_matches(".exe")), 64, "20")?;
    meta.verify(PUBLIC_KEY, &signature)?;
    let curl = PathBuf::from(std::env::var_os("SystemRoot").ok_or("找不到系统目录")?)
        .join("System32/curl.exe");
    let mut child = platform::command(curl)
        .args([
            "-qfsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "4",
            "--connect-timeout",
            "12",
            "--max-time",
            "300",
            "--max-filesize",
            &meta.size.to_string(),
            &url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let r = stream(child.stdout.take().unwrap(), &mut tmp, meta, progress);
    if r.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    r?;
    if !status.success() {
        return Err("下载失败".into());
    }
    tmp.as_file().sync_all()?;
    drop(tmp.persist(&path)?);
    locked(path, meta, signature)
}

fn locked(path: PathBuf, meta: &Update, signature: Vec<u8>) -> media::Result<Ready> {
    // Keep the verified file locked against writes and replacement through CreateProcess.
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1);
    }
    let mut guard = opts.open(&path)?;
    stream(&mut guard, std::io::sink(), meta, |_| {})?;
    Ok(Ready {
        meta: meta.clone(),
        signature,
        path,
        _guard: guard,
    })
}

pub mod handoff;

pub fn bind(u: &Studio) {
    if std::env::args_os().any(|arg| arg == "--after-update") {
        slint::Timer::single_shot(std::time::Duration::from_secs(5), || {
            std::thread::spawn(handoff::cleanup);
        });
    }
    if std::env::var_os("SIDEB_UPDATE_FAILED").is_some() {
        u.set_update_message("安装失败，已重新打开旧版。详见 Updates/update.log".into());
    }
    u.set_app_version(VERSION.into());
    u.set_update_action("检查更新".into());
    let state = Arc::new(Mutex::new(State::Check));
    let weak = u.as_weak();
    u.on_check_update(move || {
        let Some(u) = weak.upgrade() else { return };
        if u.get_checking_update() {
            return;
        }
        let state = state.clone();
        let action = std::mem::take(&mut *state.lock().unwrap());
        if let State::Install(ready) = action {
            if let Err(e) = handoff::launch(&ready) {
                u.set_update_message(e.to_string().into());
                *state.lock().unwrap() = State::Install(ready);
            }
            return;
        }
        u.set_checking_update(true);
        let w = u.as_weak();
        u.set_update_action(
            if matches!(action, State::Download(_)) {
                "下载中…"
            } else {
                "检查中…"
            }
            .into(),
        );
        u.set_update_message("正在连接 GitHub…".into());
        std::thread::spawn(move || {
            let (next, label, msg) = if let State::Download(meta) = action {
                let res = download(&meta, cache(), |pct| {
                    let _ = w.upgrade_in_event_loop(move |u| {
                        u.set_update_message(format!("正在下载 {pct}%").into())
                    });
                });
                match res {
                    Ok(ready) => (
                        State::Install(ready),
                        "重启安装",
                        format!("{} 已校验", meta.tag),
                    ),
                    Err(err) => (State::Check, "重试", format!("下载或校验失败 · {err}")),
                }
            } else {
                match github::fetch(LATEST, 1024 * 1024, "15")
                    .ok()
                    .and_then(|b| check(&b, VERSION))
                {
                    Some(Some(meta)) => {
                        let msg = format!("发现 {} · {:.1} MB", meta.tag, meta.size as f64 / 1e6);
                        (State::Download(meta), "下载更新", msg)
                    }
                    Some(None) => (State::Check, "检查更新", "已是最新版本".into()),
                    None => (State::Check, "重试", "检查失败".into()),
                }
            };
            let _ = w.upgrade_in_event_loop(move |u| {
                *state.lock().unwrap() = next;
                u.set_update_action(label.into());
                u.set_update_message(msg.into());
                u.set_checking_update(false);
            });
        });
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_stable_windows_only() {
        let run = |tag: &str, draft: bool, prerelease: bool, name: &str| {
            let value = serde_json::json!({"tag_name":tag,"draft":draft,"prerelease":prerelease,"assets":[{"name":name,"size":3,"digest":format!("sha256:{}", "0".repeat(64))}]});
            check(&serde_json::to_vec(&value).unwrap(), "0.7.0")
        };
        let exe = "SideB-v0.10.0-Setup-x64.exe";
        assert!(run("v1.0.2", false, false, "SideB-Setup-x64.exe").is_none());
        assert!(run("v1.0.2", false, false, "SideB-v1.0.1-Setup-x64.exe").is_none());
        assert_eq!(
            run("v0.10.0", false, false, exe).map(|v| v.map(|x| x.tag)),
            Some(Some("v0.10.0".into()))
        );
        assert_eq!(run("v0.7.0", false, false, &setup("v0.7.0")), Some(None));
        assert_eq!(run("v0.6.9", false, false, &setup("v0.6.9")), Some(None));
        assert!(run("v1.0.0", true, false, &setup("v1.0.0")).is_none());
        assert!(run("v1.0.0", false, true, &setup("v1.0.0")).is_none());
        assert!(run("v1.0.0", false, false, "src.zip").is_none());
        for t in [
            "v1.0.0/evil",
            "v1.0.0-beta",
            "v01.0.0",
            "1.0.0",
            "v1.0",
            "v1.2.3.4",
        ] {
            assert!(run(t, false, false, &setup(t)).is_none());
        }
        assert!(check(b"{}", "0.7.0").is_none());
    }

    #[test]
    #[ignore = "downloads the current stable installer in a temporary directory without running it"]
    fn live_release_download() {
        let root = tempfile::tempdir().unwrap();
        let meta = check(&github::fetch(LATEST, 1024 * 1024, "20").unwrap(), "0.0.0")
            .unwrap()
            .unwrap();
        let mut pct = 0;
        let ready = download(&meta, root.path().join("update.exe"), |p| pct = p).unwrap();
        assert!(pct >= 98);
        assert_eq!(ready.path.metadata().unwrap().len(), meta.size);
        #[cfg(windows)]
        assert!(
            fs::OpenOptions::new()
                .write(true)
                .open(&ready.path)
                .is_err()
        );
    }
    #[test]
    #[cfg(windows)]
    fn verified_file_stays_locked_until_release() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("payload");
        fs::write(&path, b"abc").unwrap();
        let meta = Update {
            tag: "v1.1.0".into(),
            size: 3,
            hash: format!("{:x}", Sha256::digest(b"abc")),
        };
        let ready = locked(path.clone(), &meta, vec![]).unwrap();
        assert!(fs::write(&path, b"x").is_err());
        assert!(fs::rename(&path, temp.path().join("other")).is_err());
        assert!(fs::remove_file(&path).is_err());
        drop(ready);
        fs::write(&path, b"def").unwrap();
        assert!(locked(path, &meta, vec![]).is_err());
    }
    #[test]
    fn reject_changed_release_identity() {
        use ring::signature::{Ed25519KeyPair, KeyPair};
        let key = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let mut m = Update {
            tag: "v1.1.0".into(),
            size: 3,
            hash: "a".repeat(64),
        };
        let sig = key.sign(m.message().as_bytes());
        let verify = |m: &Update| m.verify(key.public_key().as_ref(), sig.as_ref()).is_ok();
        assert!(verify(&m));
        assert!(m.verify(PUBLIC_KEY, sig.as_ref()).is_err());
        m.tag = "v1.1.1".into();
        assert!(!verify(&m));
        m.tag = "v1.1.0".into();
        m.size += 1;
        assert!(!verify(&m));
        m.size -= 1;
        m.hash = "b".repeat(64);
        assert!(!verify(&m));
    }
    #[test]
    fn require_exact_payload() {
        let meta = Update {
            tag: "v1.2.3".into(),
            size: 3,
            hash: format!("{:x}", Sha256::digest(b"abc")),
        };
        for (input, ok) in [
            ("abc", true),
            ("ab", false),
            ("abcd", false),
            ("abd", false),
        ] {
            assert_eq!(
                stream(input.as_bytes(), Vec::new(), &meta, |_| {}).is_ok(),
                ok
            );
        }
    }
    #[test]
    fn reject_missing_or_bad_digest() {
        for digest in ["", "sha1:a", "sha256:00"] {
            let body = serde_json::json!({"tag_name":"v2.0.0","draft":false,"prerelease":false,"assets":[{"name":setup("v2.0.0"),"size":3,"digest":digest}]});
            assert!(check(&serde_json::to_vec(&body).unwrap(), "1.0.0").is_none());
        }
    }
}
