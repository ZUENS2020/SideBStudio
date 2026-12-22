//! An API 2 source is both the dispatch target and the maximum network scope.
use super::*;

/// The manifest declares a protocol, never a particular implementation ID.
/// Invalid is only a placeholder for damaged packages in the settings list.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    #[serde(skip)]
    Invalid,
    Decoder,
    Lyrics,
    Translation,
    Effects,
    Javascript,
    Provider,
    JsProvider,
    JsCommand,
    JsUi,
    JsLyrics,
    Sidecar,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Invalid => "插件",
            Self::Decoder => "音频解码器",
            Self::Lyrics => "歌词来源",
            Self::Translation => "译文对齐",
            Self::Effects => "音效宿主",
            Self::Javascript => "JavaScript 引擎",
            Self::Provider => "音乐来源",
            Self::JsProvider => "在线歌词",
            Self::JsCommand => "脚本命令",
            Self::JsUi => "界面扩展",
            Self::JsLyrics => "歌词脚本",
            Self::Sidecar => "歌词文件关联",
        }
    }
    pub fn provides(self, requested: Self) -> bool {
        self == requested
            || (requested == Self::Lyrics && matches!(self, Self::JsProvider | Self::JsLyrics))
    }
    pub fn affects_lyrics(self) -> bool {
        self.provides(Self::Lyrics)
            || matches!(self, Self::Sidecar | Self::Translation | Self::Javascript)
    }
}

/// Admit only providers whose dependencies are already satisfied. A cycle
/// cannot bootstrap itself. Store versions, never cloned manifests.
#[derive(Default)]
pub struct Available(Vec<(Kind, semver::Version, String)>);
impl Available {
    pub fn missing<'a>(&self, m: &'a Manifest) -> Option<&'a Requirement> {
        m.requires
            .iter()
            .find(|req| !self.0.iter().any(|(k, v, _)| req.accepts(*k, v)))
    }
    pub fn missing_package<'a>(&self, m: &'a Manifest) -> Option<&'a str> {
        m.depends
            .iter()
            .find(|(id, range)| {
                !self
                    .0
                    .iter()
                    .any(|(_, v, name)| *id == name && range.matches(v))
            })
            .map(|(id, _)| id.as_str())
    }
    pub fn add(&mut self, m: &Manifest) -> bool {
        if self.missing(m).is_some()
            || self.missing_package(m).is_some()
            || m.incompatible().is_some()
        {
            return false;
        }
        let Some(v) = version(&m.version) else {
            return false;
        };
        let entry = (m.kind, v, m.id.clone());
        if self.0.contains(&entry) {
            return false;
        }
        self.0.push(entry);
        true
    }
    pub fn resolve(plugins: &[Plugin]) -> Self {
        Self::from_enabled(plugins.iter().filter(|p| p.active()).map(|p| &p.info))
    }

    /// The market can simulate a profile using borrowed manifests. The caller
    /// supplies at most one version per enabled plugin ID.
    pub fn from_enabled<'a>(enabled: impl Iterator<Item = &'a Manifest>) -> Self {
        // Installed snapshots have unique IDs. Admit the common, independent
        // case once without the historical-version de-duplication used by the market.
        let mut result = Self(Vec::with_capacity(enabled.size_hint().0));
        let mut pending = Vec::new();
        for m in enabled {
            if m.incompatible().is_some() {
                continue;
            }
            let Some(v) = version(&m.version) else {
                continue;
            };
            if m.depends.is_empty() && m.requires.is_empty() {
                result.0.push((m.kind, v, m.id.clone()));
            } else {
                pending.push((m, v));
            }
        }
        while !pending.is_empty() {
            let before = pending.len();
            pending.retain(|(m, v)| {
                if result.missing(m).is_some() || result.missing_package(m).is_some() {
                    return true;
                }
                result.0.push((m.kind, v.clone(), m.id.clone()));
                false
            });
            if pending.len() == before {
                break;
            }
        }
        result
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub domains: Vec<String>,
    pub capabilities: Vec<String>,
    pub outputs: Vec<String>,
}
fn subset(items: &[String], allowed: &[&str]) -> bool {
    !items.is_empty()
        && items.len() <= allowed.len()
        && items
            .iter()
            .enumerate()
            .all(|(i, x)| allowed.contains(&x.as_str()) && !items[..i].contains(x))
}
impl Source {
    pub fn supports(&self, operation: &str) -> bool {
        self.capabilities.iter().any(|s| s == operation)
    }
    pub fn can_supplement(&self) -> bool {
        self.supports("lyrics.supplement") && self.outputs.iter().any(|s| s == "translation")
    }
}
pub(super) fn validate(m: &Manifest) -> bool {
    if let Some(spec) = &m.provider {
        return m.kind == Kind::Provider
            && m.sources.is_empty()
            && spec.vfs.as_ref().is_none_or(|v| v.valid())
            && (if spec.vfs.as_ref().is_some_and(|v| v.backend == "directory") {
                m.domains.is_empty()
                    && spec.network.is_none()
                    && spec.auth == "none"
                    && spec.actions.is_empty()
            } else {
                !m.domains.is_empty()
            })
            && spec.network.as_ref().is_none_or(|groups| {
                let roles = ["auth", "catalog", "write", "media"];
                groups.len() == roles.len()
                    && roles.iter().all(|role| {
                        groups.get(*role).is_some_and(|hosts| {
                            hosts.len() <= m.domains.len()
                                && hosts
                                    .iter()
                                    .enumerate()
                                    .all(|(i, d)| m.domains.contains(d) && !hosts[..i].contains(d))
                        })
                    })
                    && !groups["auth"].is_empty()
                    && m.domains
                        .iter()
                        .all(|d| groups.values().any(|hosts| hosts.contains(d)))
            })
            && spec.protocol == 1
            && matches!(spec.auth.as_str(), "qr" | "none")
            && spec.actions.len() <= 16
            && spec
                .actions
                .iter()
                .enumerate()
                .all(|(i, a)| valid_id(a) && !spec.actions[..i].contains(a));
    }
    if m.kind == Kind::Provider {
        return false;
    }
    if m.kind != Kind::JsProvider {
        return m.sources.is_empty();
    }
    let mut used = BTreeSet::new();
    let mut ids = BTreeSet::new();
    (1..=8).contains(&m.sources.len())
        && m.sources.iter().all(|s| {
            valid_id(&s.id)
                && ids.insert(&s.id)
                && !s.name.trim().is_empty()
                && s.name.chars().count() <= 64
                && !s.name.chars().any(char::is_control)
                && (1..=8).contains(&s.domains.len())
                && s.domains.iter().enumerate().all(|(i, d)| {
                    used.insert(d);
                    m.domains.contains(d) && !s.domains[..i].contains(d)
                })
                && subset(
                    &s.capabilities,
                    &["lyrics.fetch", "lyrics.refresh", "lyrics.supplement"],
                )
                && s.supports("lyrics.fetch")
                && (!s.supports("lyrics.supplement") || s.can_supplement())
                && subset(&s.outputs, &["line", "word", "translation"])
                && s.outputs.iter().any(|x| x != "translation")
        })
        && used.len() == m.domains.len()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceKey {
    pub plugin: String,
    pub source: String,
    pub domains: Vec<String>,
}

pub struct Provider<'a> {
    pub plugin: &'a Plugin,
    pub source: &'a Source,
}
impl Provider<'_> {
    pub fn key(&self) -> SourceKey {
        SourceKey {
            plugin: self.plugin.info.id.clone(),
            source: self.source.id.clone(),
            domains: self.source.domains.clone(),
        }
    }
    pub fn label(&self) -> String {
        format!("{} · {}", self.source.name, self.plugin.info.name)
    }
}

/// Read grants only on a lyrics request or when opening the cache, never on startup.
pub fn providers(snapshot: &[Plugin]) -> Vec<Provider<'_>> {
    if !snapshot
        .iter()
        .any(|p| p.active() && p.info.kind == Kind::Javascript)
    {
        return Vec::new();
    }
    let mut entries = Vec::new();
    for plugin in snapshot
        .iter()
        .filter(|p| p.active() && !p.info.sources.is_empty())
    {
        let grants = plugin.grants();
        for source in &plugin.info.sources {
            if source.domains.iter().all(|d| grants.contains(d)) {
                entries.push(Provider { plugin, source });
            }
        }
    }
    entries
}
