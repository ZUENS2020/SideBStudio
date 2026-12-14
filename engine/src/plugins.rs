//! Side B package host. A package is a zip with one bounded manifest and
//! pinned files. Nothing from the library directory is discovered as code.
use crate::{media::Result, platform};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, OnceLock, RwLock, mpsc},
    time::Duration,
};
const MANIFEST_MAX: u64 = 128 * 1024;
const PACKAGE_MAX: u64 = 160 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    pub target: String,
    pub id: String,
    pub title: String,
}
pub const EVENTS: &[&str] = &[
    "app.ready",
    "library.changed",
    "track.changed",
    "playback.play",
    "playback.pause",
    "playback.seek",
    "queue.changed",
    "lyrics.loaded",
    "page.changed",
];
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub api: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub kind: String,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub suffixes: Vec<String>,
    #[serde(default)]
    pub priority: i16,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub fallback: bool,
    #[serde(default)]
    pub probe_batch: bool,
    #[serde(default)]
    pub skip_with_marker: BTreeMap<String, String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub hooks: Vec<String>,
    #[serde(default)]
    pub placements: Vec<Placement>,
}
pub fn target() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}
fn sha(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn digest(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    let mut f = File::open(path)?;
    if f.metadata()?.len() > PACKAGE_MAX {
        return Err("文件超出上限".into());
    }
    io::copy(&mut f, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}
fn read_small(path: &Path) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    File::open(path)?
        .take(MANIFEST_MAX + 1)
        .read_to_end(&mut buf)?;
    if buf.len() as u64 > MANIFEST_MAX {
        return Err("清单过大".into());
    }
    Ok(buf)
}
fn valid_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.as_bytes()[0].is_ascii_lowercase()
        && s.bytes()
            .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == b'-')
        && !matches!(s, "con" | "nul" | "prn" | "aux")
        && !((s.starts_with("com") || s.starts_with("lpt"))
            && s.len() == 4
            && s.as_bytes()[3].is_ascii_digit())
}
fn safe_part(s: &str) -> bool {
    (1..=110).contains(&s.len())
        && s != "."
        && !s.ends_with('.')
        && !s.contains("..")
        && s.bytes()
            .all(|x| x.is_ascii_alphanumeric() || b".-_+".contains(&x))
}
fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 200
        && s.split('/').all(safe_part)
        && !matches!(s.to_ascii_lowercase().as_str(), "plugin.json" | "disabled")
}
fn worker_name() -> &'static str {
    if cfg!(windows) {
        "worker.exe"
    } else {
        "worker"
    }
}
pub fn domain_name(s: &str) -> bool {
    let Some((_, suffix)) = s.rsplit_once('.') else {
        return false;
    };
    (2..=63).contains(&suffix.len())
        && suffix.bytes().all(|c| c.is_ascii_lowercase())
        && s.len() <= 253
        && !matches!(
            suffix,
            "local" | "internal" | "localhost" | "onion" | "invalid" | "lan" | "home"
        )
        && s.split('.').all(|part| {
            (1..=63).contains(&part.len())
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'-')
        })
}
impl Manifest {
    pub fn script(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "js-command" | "js-lyrics" | "js-ui" | "js-provider"
        )
    }
    fn parse(raw: &[u8], pins: &BTreeSet<String>) -> Result<Self> {
        if raw.len() as u64 > MANIFEST_MAX {
            return Err("插件清单超出上限".into());
        }
        let m: Self = serde_json::from_slice(raw)?;
        if m.api != 1
            || (m.probe_batch && m.kind != "decoder")
            || !valid_id(&m.id)
            || m.name.trim().is_empty()
            || m.name.len() > 128
            || m.version.len() > 32
            || m.description.len() > 768
            || [&m.name, &m.version, &m.description]
                .iter()
                .any(|s| s.chars().any(char::is_control))
            || m.extensions.len() > 96
            || m.suffixes.len() > 32
            || m.extensions
                .iter()
                .chain(m.suffixes.iter())
                .any(|s| !safe_part(s) || s.starts_with('.') || s.len() > 40)
            || m.skip_with_marker
                .iter()
                .any(|(key, val)| !safe_part(key) || !safe_part(val))
            || m.requires.iter().any(|r| !valid_id(r))
        {
            return Err("插件标识、版本或能力描述无效".into());
        }
        if m.kind == "frontend" || m.id == "studio" {
            return Err("完整界面已经内置，无需安装旧版 Studio".into());
        }
        if m.kind == "js-ui" {
            let mut ids = BTreeSet::new();
            if m.placements.is_empty()
                || m.placements.len() > 8
                || m.placements.iter().any(|p| {
                    !matches!(
                        p.target.as_str(),
                        "sidebar" | "track" | "player" | "settings"
                    ) || !valid_id(&p.id)
                        || !ids.insert(&p.id)
                        || p.title.trim().is_empty()
                        || p.title.chars().any(char::is_control)
                        || p.title.chars().count() > 32
                })
                || m.hooks.len() > EVENTS.len()
                || m.hooks.iter().any(|k| !EVENTS.contains(&k.as_str()))
                || m.hooks.iter().collect::<BTreeSet<_>>().len() != m.hooks.len()
            {
                return Err("界面扩展的入口或订阅事件无效".into());
            }
        } else if !m.hooks.is_empty() || !m.placements.is_empty() {
            return Err("只有界面扩展可以声明入口和事件".into());
        }
        if m.kind == "js-provider" && m.domains.is_empty() {
            return Err("在线歌词来源必须声明域名".into());
        }
        if !m.domains.is_empty()
            && (!matches!(m.kind.as_str(), "js-command" | "js-provider")
                || m.domains.len() > 8
                || m.domains.iter().any(|name| !domain_name(name))
                || m.domains.iter().collect::<BTreeSet<_>>().len() != m.domains.len())
        {
            return Err("插件请求的域名无效".into());
        }
        if m.script() {
            if m.files.len() != 1
                || !m.files.get("main.js").is_some_and(|hash| {
                    hash.len() == 64 && hash.bytes().all(|v| v.is_ascii_hexdigit())
                })
                || !m.extensions.is_empty()
                || !m.skip_with_marker.is_empty()
                || m.priority != 0
                || m.requires != ["javascript"]
                || !m.platforms.is_empty()
                || m.fallback
            {
                return Err("脚本包仅可包含 main.js 并依赖 JavaScript 引擎".into());
            }
            if (m.kind == "js-lyrics"
                && (m.suffixes.is_empty()
                    || m.suffixes.len() > 4
                    || m.suffixes
                        .iter()
                        .any(|s| !s.ends_with(".lyrics.json") && !s.ends_with(".lyrics.txt"))))
                || (m.kind != "js-lyrics" && !m.suffixes.is_empty())
            {
                return Err("歌词脚本只可读取同名的 *.lyrics.json 或 *.lyrics.txt".into());
            }
        } else if m.kind == "sidecar" {
            // Untrusted third-party packages can register filename patterns.
            // They cannot ship code, commands, templates, URLs or absolute paths.
            if !m.files.is_empty()
                || !m.skip_with_marker.is_empty()
                || m.suffixes.is_empty()
                || !m.extensions.is_empty()
                || m.suffixes
                    .iter()
                    .any(|s| !matches!(s.rsplit('.').next(), Some("lrc" | "ttml" | "yrc" | "txt")))
            {
                return Err("第三方关联包只能声明本地文本后缀".into());
            }
        } else {
            if !m.platforms.contains(&target()) {
                return Err(format!("此插件不支持 {}", target()).into());
            }
            if !pins.contains(&sha(raw)) {
                return Err("此版本未收录这个原生插件，已拒绝执行".into());
            }
            if !m.files.contains_key(worker_name())
                || m.files.len() > 512
                || m.files.iter().any(|(n, h)| {
                    !safe_name(n) || h.len() != 64 || !h.bytes().all(|x| x.is_ascii_hexdigit())
                })
            {
                return Err("插件文件列表无效".into());
            }
        }
        Ok(m)
    }
}

#[derive(Debug, Clone)]
pub struct Plugin {
    pub info: Manifest,
    pub dir: PathBuf,
    pub enabled: bool,
    pub problem: String,
}
impl Plugin {
    pub fn active(&self) -> bool {
        self.enabled && self.problem.is_empty()
    }
    pub fn executable(&self) -> Result<PathBuf> {
        if !self.active() || self.info.kind == "sidecar" || self.info.script() {
            return Err("插件未启用".into());
        }
        let file = self.dir.join(worker_name());
        if !regular(&file) || self.info.files.get(worker_name()) != Some(&digest(&file)?) {
            return Err("插件文件已更改，请重新安装".into());
        }
        Ok(file)
    }
    fn permission_id(&self) -> String {
        // A changed capability (especially manual to automatic) needs fresh consent.
        sha(&serde_json::to_vec(&self.info).expect("manifest is serializable"))
    }
    pub fn grants(&self) -> BTreeSet<String> {
        let path = self.dir.join("grants.json");
        if self.info.domains.is_empty() || !regular(&path) {
            return BTreeSet::new();
        }
        let Ok(raw) = read_small(&path) else {
            return BTreeSet::new();
        };
        let Ok((fingerprint, mut allowed)) =
            serde_json::from_slice::<(String, BTreeSet<String>)>(&raw)
        else {
            return BTreeSet::new();
        };
        if self.permission_id() != fingerprint {
            return BTreeSet::new();
        }
        allowed.retain(|host| self.info.domains.contains(host));
        allowed
    }
    pub fn script_text(&self) -> Result<String> {
        if !self.active() || !self.info.script() {
            return Err("脚本未启用".into());
        }
        let path = self.dir.join("main.js");
        if !regular(&path) {
            return Err("脚本已移除".into());
        }
        let raw = read_small(&path)?;
        if self.info.files.get("main.js") != Some(&sha(&raw)) {
            return Err("脚本已更改，请重新安装".into());
        }
        Ok(String::from_utf8(raw)?)
    }
    pub fn command(&self) -> Result<Command> {
        let mut cmd = platform::command(self.executable()?);
        cmd.current_dir(&self.dir)
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        Ok(cmd)
    }

    /// Bounded request/response. Drain stdout and feed stdin on separate
    /// threads so a failed worker cannot block the host on a full pipe.
    pub fn request(
        &self,
        args: &[&str],
        input: Vec<u8>,
        limit: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>> {
        let mut proc = self
            .command()?
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut writer = proc.stdin.take().unwrap();
        if !input.is_empty() {
            std::thread::spawn(move || {
                let _ = writer.write_all(&input);
            });
        } else {
            drop(writer);
        }
        let mut reader = proc.stdout.take().unwrap().take(limit as u64 + 1);
        let (tx, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let r = reader.read_to_end(&mut buf).map(|_| buf);
            let _ = tx.send(r);
        });
        let deadline = std::time::Instant::now() + timeout;
        let output = rx.recv_timeout(timeout);
        if let Ok(Ok(buf)) = output
            && buf.len() <= limit
        {
            loop {
                if let Ok(Some(status)) = proc.try_wait() {
                    return if status.success() {
                        Ok(buf)
                    } else {
                        Err(format!("{} 执行失败", self.info.name).into())
                    };
                }
                if std::time::Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        let _ = proc.kill();
        let _ = proc.wait();
        Err(format!("{} 超时或输出超限", self.info.name).into())
    }
}
fn regular(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file())
}
fn directory(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_dir())
}
fn verify(dir: &Path, m: &Manifest) -> Result<()> {
    for (name, expected) in &m.files {
        let p = dir.join(name);
        if !regular(&p)
            || !p.canonicalize()?.starts_with(dir.canonicalize()?)
            || digest(&p)? != *expected
        {
            return Err(format!("{} 校验失败", name).into());
        }
    }
    Ok(())
}
#[derive(Clone)]
pub struct Store {
    root: PathBuf,
    pins: BTreeSet<String>,
    pub catalog: PathBuf,
}
impl Store {
    pub fn local() -> Self {
        let catalog = std::env::var_os("SIDEB_CATALOG")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let app = platform::app_dir();
                #[cfg(target_os = "macos")]
                if app.ends_with("Contents/MacOS") {
                    return app.parent().unwrap().join("Resources/sideb.catalog.json");
                }
                app.join("sideb.catalog.json")
            });
        Self::at(platform::home().join("Plugins"), catalog)
    }
    /// Inspect/install packages against one explicit release's local catalog.
    pub fn at(root: PathBuf, catalog: PathBuf) -> Self {
        let pins = read_small(&catalog)
            .ok()
            .and_then(|d| serde_json::from_slice(&d).ok())
            .unwrap_or_default();
        Self {
            root,
            pins,
            catalog,
        }
    }
    fn path(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err("插件标识无效".into());
        }
        Ok(self.root.join(id))
    }
    /// Inventory before resolving dependencies. Used only when migrating a
    /// profile that referenced older, now retired plug-in types.
    pub fn installed(&self) -> Vec<Plugin> {
        let mut out = vec![];
        let Ok(dirs) = fs::read_dir(&self.root) else {
            return out;
        };
        for item in dirs.flatten() {
            let Some(id) = item.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let dir = item.path();
            if !directory(&dir) || !valid_id(&id) || !regular(&dir.join("plugin.json")) {
                continue;
            }
            let mut p = Plugin {
                info: Manifest {
                    name: id.clone(),
                    id: id.clone(),
                    ..Default::default()
                },
                dir: dir.clone(),
                enabled: !dir.join("disabled").exists(),
                problem: String::new(),
            };
            let parsed =
                read_small(&dir.join("plugin.json")).and_then(|b| Manifest::parse(&b, &self.pins));
            match parsed {
                Ok(m) if m.id == id => {
                    if p.enabled
                        && let Err(e) = verify(&dir, &m)
                    {
                        p.problem = e.to_string();
                    }
                    p.info = m;
                }
                Ok(_) => p.problem = "目录与插件标识不一致".into(),
                Err(e) => p.problem = e.to_string(),
            }
            out.push(p);
        }
        out.sort_by(|a, b| {
            b.info
                .priority
                .cmp(&a.info.priority)
                .then(a.info.id.cmp(&b.info.id))
        });
        out
    }
    pub fn list(&self) -> Vec<Plugin> {
        let mut out = self.installed();
        for _ in 0..out.len() {
            let kinds: BTreeSet<_> = out
                .iter()
                .filter(|p| p.active())
                .map(|p| {
                    if matches!(p.info.kind.as_str(), "js-lyrics" | "js-provider") {
                        "lyrics".to_owned()
                    } else {
                        p.info.kind.clone()
                    }
                })
                .collect();
            let mut changed = false;
            for p in &mut out {
                if p.active()
                    && let Some(missing) = p.info.requires.iter().find(|k| !kinds.contains(*k))
                {
                    p.problem = format!("需要先启用 {} 类型的插件", missing);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        out
    }
    fn open(&self, path: &Path) -> Result<(zip::ZipArchive<File>, Vec<u8>, Manifest)> {
        let f = File::open(path)?;
        if f.metadata()?.len() > PACKAGE_MAX {
            return Err("插件包太大".into());
        }
        let mut zip = zip::ZipArchive::new(f)?;
        if zip.len() > 513 {
            return Err("文件数量超限".into());
        }
        let mut raw = vec![];
        zip.by_name("plugin.json")?
            .take(MANIFEST_MAX + 1)
            .read_to_end(&mut raw)?;
        let info = Manifest::parse(&raw, &self.pins)?;
        if zip.len() != info.files.len() + 1 {
            return Err("插件包文件数量不符".into());
        }
        Ok((zip, raw, info))
    }
    /// Only inspect the bounded manifest. No extraction or execution at discovery.
    pub fn inspect(&self, path: &Path) -> Result<Manifest> {
        Ok(self.open(path)?.2)
    }
    pub fn install(&self, path: &Path) -> Result<Manifest> {
        let (mut zip, raw, info) = self.open(path)?;
        fs::create_dir_all(&self.root)?;
        if !directory(&self.root) {
            return Err("插件目录无效".into());
        }
        let dest = self.path(&info.id)?;
        if dest.exists() && (!directory(&dest) || !regular(&dest.join("plugin.json"))) {
            return Err("同名目录已存在".into());
        }
        if dest.exists() {
            let old: Manifest = serde_json::from_slice(&read_small(&dest.join("plugin.json"))?)?;
            if old.kind != info.kind {
                return Err("已有同名的其他类型插件，请先移除它".into());
            }
        }
        let staging = self
            .root
            .join(format!(".new-{}-{}", info.id, std::process::id()));
        let backup = self
            .root
            .join(format!(".old-{}-{}", info.id, std::process::id()));
        fs::create_dir(&staging)?;
        let result = (|| -> Result<()> {
            let mut left = if info.script() {
                MANIFEST_MAX
            } else {
                PACKAGE_MAX
            };
            for name in info.files.keys() {
                let mut file = zip.by_name(name)?;
                if file.is_symlink() || file.size() > left || !file.is_file() {
                    return Err("不允许的包文件".into());
                }
                let p = staging.join(name);
                fs::create_dir_all(p.parent().unwrap())?;
                let mut dest = File::create_new(&p)?;
                let bytes = io::copy(&mut (&mut file).take(left + 1), &mut dest)?;
                if bytes > left || bytes != file.size() {
                    return Err("大小不匹配".into());
                }
                left -= bytes;
                #[cfg(unix)]
                if name == worker_name() {
                    use std::os::unix::fs::PermissionsExt;
                    dest.set_permissions(fs::Permissions::from_mode(0o755))?;
                }
            }
            verify(&staging, &info)?;
            fs::write(staging.join("plugin.json"), raw)?;
            File::create_new(staging.join("disabled"))?;
            let replacing = dest.exists();
            if replacing {
                fs::rename(&dest, &backup)?
            }
            if let Err(e) = fs::rename(&staging, &dest) {
                if replacing {
                    let _ = fs::rename(&backup, &dest);
                }
                return Err(e.into());
            }
            if replacing {
                let _ = fs::remove_dir_all(&backup);
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        result.map(|_| info)
    }
    pub fn enable(&self, id: &str, on: bool) -> Result<()> {
        let dir = self.path(id)?;
        if !directory(&dir) || !regular(&dir.join("plugin.json")) {
            return Err("插件目录无效".into());
        }
        let flag = dir.join("disabled");
        if on {
            let m = Manifest::parse(&read_small(&dir.join("plugin.json"))?, &self.pins)?;
            if id != m.id {
                return Err("插件标识不一致".into());
            }
            verify(&dir, &m)?;
            if flag.exists() {
                fs::remove_file(flag)?
            }
        } else if !flag.exists() {
            File::create_new(flag)?;
        }
        Ok(())
    }
    pub fn permit(&self, id: &str, domain: &str, granted: bool) -> Result<()> {
        let plugin = self
            .list()
            .into_iter()
            .find(|p| p.info.id == id)
            .ok_or("插件未安装")?;
        if !matches!(plugin.info.kind.as_str(), "js-command" | "js-provider")
            || !plugin.info.domains.iter().any(|s| s == domain)
        {
            return Err("插件未声明这个域名".into());
        }
        let mut allowed = plugin.grants();
        if granted {
            plugin.script_text()?;
            allowed.insert(domain.to_owned());
        } else {
            allowed.remove(domain);
        }
        let fingerprint = plugin.permission_id();
        platform::save_json(&plugin.dir.join("grants.json"), &(fingerprint, allowed))?;
        Ok(())
    }
    pub fn uninstall(&self, id: &str) -> Result<()> {
        let dir = self.path(id)?;
        if !directory(&dir) || !regular(&dir.join("plugin.json")) {
            return Err("插件目录无效".into());
        }
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}

type Shared = Arc<Vec<Plugin>>;
fn registry() -> &'static RwLock<Shared> {
    static REG: OnceLock<RwLock<Shared>> = OnceLock::new();
    REG.get_or_init(|| RwLock::new(Arc::new(Store::local().list())))
}
pub fn current() -> Shared {
    registry().read().unwrap().clone()
}
pub fn refresh() -> Shared {
    let list = Arc::new(Store::local().list());
    *registry().write().unwrap() = list.clone();
    list
}
pub fn by_kind(kind: &str) -> Option<Plugin> {
    current()
        .iter()
        .find(|p| p.active() && p.info.kind == kind)
        .cloned()
}

#[cfg(test)]
#[path = "plugin_tests.rs"]
mod tests;
