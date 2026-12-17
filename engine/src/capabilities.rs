//! An API 2 source is both the dispatch target and the maximum network scope.
use super::*;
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
    if m.kind != "js-provider" {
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
        .any(|p| p.active() && p.info.kind == "javascript")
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
