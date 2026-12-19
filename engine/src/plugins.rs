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
#[path = "capabilities.rs"]
pub mod capabilities;
#[path = "layout.rs"]
pub mod layout;
pub use capabilities::{Available, Kind};
#[path = "graph.rs"]
mod graph;
#[path = "runtime.rs"]
pub mod runtime;
pub use graph::check_change;
#[path = "compatibility.rs"]
mod compatibility;
#[path = "composition.rs"]
pub mod composition;
pub use compatibility::{Compatibility, Requirement, version};
const MANIFEST_MAX: u64 = 128 * 1024;
const PACKAGE_MAX: u64 = 160 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Box<layout::Page>>,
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
pub struct Appearance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub navigation: Option<Box<layout::Navigation>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Box<layout::Style>>,
    #[serde(default)]
    pub accent: Option<u32>,
    #[serde(default)]
    pub sidebar: Option<u32>,
    #[serde(default)]
    pub canvas: Option<u32>,
    #[serde(default)]
    pub sidebar_width: Option<u16>,
    #[serde(default)]
    pub tile_width: Option<u16>,
    #[serde(default)]
    pub radius: Option<u16>,
    #[serde(default)]
    pub heading: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MusicProvider {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vfs: Option<Box<layout::Vfs>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<BTreeMap<String, Vec<String>>>,
    pub protocol: u8,
    pub auth: String,
    pub actions: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub declarative: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_protocol: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<composition::CommandSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<composition::Column>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub depends: BTreeMap<String, semver::VersionReq>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conflicts: BTreeMap<String, semver::VersionReq>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<Box<MusicProvider>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<Appearance>,
    pub api: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub kind: Kind,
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
    pub requires: Vec<Requirement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compatibility: Option<Compatibility>,
    #[serde(default)]
    pub hooks: Vec<String>,
    #[serde(default)]
    pub placements: Vec<Placement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<capabilities::Source>,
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
// SBP v2: Ed25519 over a domain separator and the exact unsigned manifest
// bytes. The signature is the last JSON field; do not reserialize untrusted
// JSON. Every worker hash, capability, platform and source SHA is covered.
fn verify_signature(raw: &[u8], sig: &str, key: &[u8]) -> Result<()> {
    if sig.len() != 128 || !sig.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("官方签名格式错误".into());
    }
    let tail = format!(",\"signature\":\"{sig}\"}}");
    let body = raw
        .strip_suffix(tail.as_bytes())
        .ok_or("签名清单格式错误")?;
    let mut msg = b"SideB-SBP-2\0".to_vec();
    msg.extend_from_slice(body);
    msg.push(b'}');
    let mut signature = [0u8; 64];
    for (i, byte) in signature.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&sig[i * 2..i * 2 + 2], 16)?;
    }
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
        .verify(&msg, &signature)
        .map_err(|_| "官方插件签名校验失败".into())
}

impl Manifest {
    pub fn script(&self) -> bool {
        !self.declarative
            && matches!(
                self.kind,
                Kind::JsCommand | Kind::JsLyrics | Kind::JsUi | Kind::JsProvider | Kind::Provider
            )
    }
    fn parse(raw: &[u8], pins: &BTreeSet<String>) -> Result<Self> {
        if raw.len() as u64 > MANIFEST_MAX {
            return Err("插件清单超出上限".into());
        }
        let m: Self = serde_json::from_slice(raw)?;
        let signed = match (&m.source_commit, &m.signature) {
            (None, None) => false,
            (Some(rev), Some(sig))
                if rev.len() == 40
                    && rev.bytes().all(|b| b.is_ascii_hexdigit())
                    && rev.bytes().any(|b| b != b'0') =>
            {
                verify_signature(raw, sig, include_bytes!("official.ed25519"))?;
                true
            }
            _ => return Err("插件来源或签名不完整".into()),
        };
        if m.api != 2 {
            return Err("需要 API 2 插件，请从市场重新安装".into());
        }
        if !m.valid_versions()
            || !m.valid_composition()
            || !capabilities::validate(&m)
            || (m.probe_batch && m.kind != Kind::Decoder)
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
            || m.requires
                .iter()
                .enumerate()
                .any(|(i, r)| m.requires[..i].iter().any(|prev| prev.kind() == r.kind()))
        {
            return Err("插件标识、版本或能力描述无效".into());
        }
        if let Some(a) = &m.appearance
            && (m.kind != Kind::JsUi
                || a.navigation
                    .as_ref()
                    .is_some_and(|n| !n.valid(&m.placements))
                || a.style.as_ref().is_some_and(|s| !s.valid())
                || a.sidebar_width.is_some_and(|v| !(197..=260).contains(&v))
                || a.tile_width.is_some_and(|v| !(165..=285).contains(&v))
                || a.radius.is_some_and(|v| v > 36)
                || a.heading
                    .as_ref()
                    .is_some_and(|s| s.chars().count() > 24 || s.chars().any(char::is_control))
                || a.accent.is_some_and(|v| v > 0xffffff)
                || [a.sidebar, a.canvas]
                    .into_iter()
                    .flatten()
                    .any(|v| v > 0xffffff))
        {
            return Err("界面主题参数超出范围".into());
        }
        if m.kind == Kind::JsUi || (m.kind == Kind::Provider && !m.placements.is_empty()) {
            if m.kind == Kind::Provider
                && (!m.hooks.is_empty()
                    || m.placements
                        .iter()
                        .any(|p| !matches!(p.target.as_str(), "sidebar" | "home" | "page-source")))
            {
                return Err("音乐来源仅支持主页、侧栏入口或自己的来源页".into());
            }
            let mut ids = BTreeSet::new();
            if (m.placements.is_empty()
                && m.appearance.is_none()
                && m.commands.is_empty()
                && m.columns.is_empty())
                || m.placements.len() > 8
                || m.placements.iter().any(|p| {
                    if let Some(page) = p.layout.as_deref() {
                        if !page.valid(&p.target)
                            || m.placements.iter().filter(|e| e.target == p.target).count() != 1
                        {
                            return true;
                        }
                    } else if p.target.starts_with("page-") {
                        return true;
                    }
                    !matches!(
                        p.target.as_str(),
                        "sidebar"
                            | "page-home"
                            | "page-source"
                            | "page-library"
                            | "page-artists"
                            | "page-albums"
                            | "page-recent"
                            | "page-songs"
                            | "page-album"
                            | "track"
                            | "player"
                            | "settings"
                            | "home"
                            | "selection"
                            | "album"
                            | "playlist"
                            | "cache"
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
        if m.kind == Kind::JsProvider && m.domains.is_empty() {
            return Err("在线歌词来源必须声明域名".into());
        }
        if !m.domains.is_empty()
            && (!matches!(m.kind, Kind::JsCommand | Kind::JsProvider | Kind::Provider)
                || m.domains.len() > 8
                || m.domains.iter().any(|name| !domain_name(name))
                || m.domains.iter().collect::<BTreeSet<_>>().len() != m.domains.len())
        {
            return Err("插件请求的域名无效".into());
        }
        if m.declarative {
            return Ok(m);
        }
        if m.script() {
            if m.files.len() != 1
                || !m.files.get("main.js").is_some_and(|hash| {
                    hash.len() == 64 && hash.bytes().all(|v| v.is_ascii_hexdigit())
                })
                || !m.extensions.is_empty()
                || !m.skip_with_marker.is_empty()
                || m.priority != 0
                || !m.requires.iter().any(|r| r.kind() == Kind::Javascript)
                || !m.platforms.is_empty()
                || m.fallback
            {
                return Err("脚本包仅可包含 main.js 并依赖 JavaScript 引擎".into());
            }
            if (m.kind == Kind::JsLyrics
                && (m.suffixes.is_empty()
                    || m.suffixes.len() > 4
                    || m.suffixes
                        .iter()
                        .any(|s| !s.ends_with(".lyrics.json") && !s.ends_with(".lyrics.txt"))))
                || (m.kind != Kind::JsLyrics && !m.suffixes.is_empty())
            {
                return Err("歌词脚本只可读取同名的 *.lyrics.json 或 *.lyrics.txt".into());
            }
        } else if m.kind == Kind::Sidecar {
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
            let digest = sha(raw);
            if !signed && !pins.contains(&digest) {
                return Err("原生插件未受信任，需有效官方签名或随包指纹".into());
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
        if !self.active()
            || self.info.declarative
            || self.info.kind == Kind::Sidecar
            || self.info.script()
        {
            return Err("插件未启用".into());
        }
        let file = self.dir.join(worker_name());
        if !self.info.files.contains_key(worker_name()) {
            return Err("缺少插件工作进程".into());
        }
        if self.info.files.len() > 1 {
            // verify walks every entry, including the executable.
            verify(&self.dir, &self.info)?;
        } else if !regular(&file) || self.info.files.get(worker_name()) != Some(&digest(&file)?) {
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
    pub fn market_manifest(&self, raw: &[u8]) -> Result<Manifest> {
        Manifest::parse(raw, &self.pins)
    }
    pub fn root(&self) -> &Path {
        &self.root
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
        self.inventory(true)
    }
    fn inventory(&self, check: bool) -> Vec<Plugin> {
        self.read_inventory(check, None)
    }
    fn read_inventory(
        &self,
        check: bool,
        reuse: Option<(&[Plugin], &BTreeSet<String>)>,
    ) -> Vec<Plugin> {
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
            if let Some((before, dirty)) = reuse
                && !dirty.contains(&id)
                && let Some(prev) = before.iter().find(|p| {
                    p.info.id == id
                        && p.problem.is_empty()
                        && p.dir == dir
                        && p.enabled != dir.join("disabled").exists()
                })
            {
                out.push(prev.clone());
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
                    if let Some(reason) = m.incompatible() {
                        p.problem = reason;
                    } else if p.enabled
                        && check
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
        self.resolve(true)
    }
    fn resolve(&self, check: bool) -> Vec<Plugin> {
        graph::resolve(self.inventory(check))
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
        if let Some(reason) = info.incompatible() {
            return Err(reason.into());
        }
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
        let repair = dest.exists() && !regular(&dest.join("plugin.json"));
        if dest.exists() && !directory(&dest) {
            return Err("插件目录无效".into());
        }
        if repair {
            // Never claim arbitrary same-name directories. An interrupted uninstall
            // can leave a locked native worker after removing its manifest.
            if !info.files.contains_key(worker_name()) || verify(&dest, &info).is_err() {
                return Err("同名目录不完整且内容不匹配，请先备份并移出该目录".into());
            }
        }
        if dest.exists() && !repair {
            let old: Manifest = serde_json::from_slice(&read_small(&dest.join("plugin.json"))?)?;
            if !dest.join("disabled").exists() {
                check_change(&self.list(), &info)?;
            }
            if old.kind != info.kind {
                return Err("已有同名的其他类型插件，请先移除它".into());
            }
        }
        let staging = self
            .root
            .join(format!(".new-{}-{}", info.id, std::process::id()));
        let backup = self.root.join(format!(
            ".old-{}-{}-{}",
            info.id,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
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
            #[cfg(windows)]
            if info.files.contains_key(worker_name()) {
                for lib in ["vcruntime140.dll", "vcruntime140_1.dll"] {
                    let src = platform::app_dir().join(lib);
                    if regular(&src) && !info.files.contains_key(lib) {
                        fs::copy(src, staging.join(lib))?;
                    }
                }
            }
            fs::write(staging.join("plugin.json"), raw)?;
            File::create_new(staging.join("disabled"))?;
            let replacing = dest.exists();
            if replacing {
                runtime::invalidate(&info.id);
                fs::rename(&dest, &backup)?
            }
            if let Err(e) = fs::rename(&staging, &dest) {
                if replacing {
                    let _ = fs::rename(&backup, &dest);
                }
                return Err(e.into());
            }
            if replacing && !repair {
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
            if let Some(reason) = m.incompatible() {
                return Err(reason.into());
            }
            if let Some(other) = m.conflict(&self.inventory(false)) {
                return Err(format!("与 {} 冲突，请先停用该插件", other.info.name).into());
            }
            verify(&dir, &m)?;
            if flag.exists() {
                fs::remove_file(flag)?
            }
        } else if !flag.exists() {
            File::create_new(flag)?;
            runtime::invalidate(id);
        }
        Ok(())
    }
    pub fn permit(&self, id: &str, domain: &str, granted: bool) -> Result<()> {
        let plugin = self
            .list()
            .into_iter()
            .find(|p| p.info.id == id)
            .ok_or("插件未安装")?;
        if !matches!(
            plugin.info.kind,
            Kind::JsCommand | Kind::JsProvider | Kind::Provider
        ) || !plugin.info.domains.iter().any(|s| s == domain)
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
        runtime::invalidate(id);
        let fingerprint = plugin.permission_id();
        platform::save_json(&plugin.dir.join("grants.json"), &(fingerprint, allowed))?;
        Ok(())
    }
    pub fn uninstall(&self, id: &str) -> Result<()> {
        let dir = self.path(id)?;
        if !directory(&dir) || !regular(&dir.join("plugin.json")) {
            return Err("插件目录无效".into());
        }
        runtime::invalidate(id);
        // Detach the whole plugin before cleanup. A running worker can be locked on Windows.
        let removed = self.root.join(format!(
            ".removed-{id}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::rename(dir, &removed).map_err(|e| format!("插件仍在使用，请切换歌曲后重试 · {e}"))?;
        let _ = fs::remove_dir_all(removed);
        Ok(())
    }
}

type Shared = Arc<Vec<Plugin>>;
fn registry() -> &'static RwLock<Shared> {
    static REG: OnceLock<RwLock<Shared>> = OnceLock::new();
    REG.get_or_init(|| RwLock::new(Arc::new(Store::local().resolve(false))))
}
pub fn current() -> Shared {
    registry().read().unwrap().clone()
}
/// A watcher can validate the changed packages off-thread, then publish that
/// exact snapshot. Concurrent explicit installs supersede stale snapshots.
pub struct Update {
    previous: Shared,
    next: Shared,
}
pub fn changes(dirty: Option<&BTreeSet<String>>) -> Option<Update> {
    let store = Store::local();
    let previous = current();
    let entries = store.read_inventory(true, dirty.map(|ids| (previous.as_slice(), ids)));
    let next = Arc::new(graph::resolve(entries));
    if previous.len() == next.len()
        && previous
            .iter()
            .zip(next.iter())
            .all(|(a, b)| a.enabled == b.enabled && a.problem == b.problem && a.info == b.info)
    {
        return None;
    }
    Some(Update { previous, next })
}
fn publish(next: Shared, expected: Option<&Shared>) -> Option<Shared> {
    let mut guard = registry().write().unwrap();
    if expected.is_some_and(|old| !Arc::ptr_eq(old, &guard)) {
        return None;
    }
    let previous = std::mem::replace(&mut *guard, next.clone());
    drop(guard);
    for p in previous.iter().filter(|p| p.active()) {
        if !next.iter().any(|q| q.active() && q.info == p.info) {
            runtime::invalidate(&p.info.id)
        }
    }
    Some(next)
}
impl Update {
    pub fn apply(self) -> Shared {
        publish(self.next, Some(&self.previous)).unwrap_or_else(refresh)
    }
}
pub fn refresh() -> Shared {
    let next = Arc::new(Store::local().list());
    publish(next, None).expect("unconditional refresh")
}
/// Probe capabilities without cloning a plugin manifest or its paths.
pub fn has(kind: Kind) -> bool {
    current()
        .iter()
        .any(|p| p.active() && p.info.kind.provides(kind))
}

/// Worker dispatch must match the exact protocol, unlike dependency resolution.
pub fn by_kind(kind: Kind) -> Option<Plugin> {
    current()
        .iter()
        .find(|p| p.active() && p.info.kind == kind)
        .cloned()
}

#[cfg(test)]
#[path = "plugin_tests.rs"]
mod tests;
