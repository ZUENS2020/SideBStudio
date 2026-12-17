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

/// Start with no capabilities. Only fully resolved providers enter the set,
/// so a dependency cycle cannot enable itself. No cloning of IDs or manifests.
#[derive(Default)]
pub struct Available(u16);
impl Available {
    fn contains(&self, kind: Kind) -> bool {
        self.0 & (1 << kind as u8) != 0
    }
    pub fn missing(&self, m: &Manifest) -> Option<Kind> {
        m.requires.iter().copied().find(|k| !self.contains(*k))
    }
    pub fn resolve(plugins: &[Plugin]) -> Self {
        let mut result = Self::default();
        loop {
            let before = result.0;
            for plugin in plugins {
                let m = &plugin.info;
                if plugin.active() && result.missing(m).is_none() {
                    result.0 |= 1 << m.kind as u8;
                    if m.kind.provides(Kind::Lyrics) {
                        result.0 |= 1 << Kind::Lyrics as u8;
                    }
                }
            }
            if result.0 == before {
                return result;
            }
        }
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
}
pub(super) fn validate(m: &Manifest) -> bool {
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
                && subset(&s.capabilities, &["lyrics.fetch", "lyrics.refresh"])
                && s.supports("lyrics.fetch")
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
