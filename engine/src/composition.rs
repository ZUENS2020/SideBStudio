//! Native command declarations. The host owns every invocation and keyboard binding.
use super::*;
use layout::short;

/// A column is a host binding, not a script run for every visible song.
/// Field names also act as stable ordering anchors across packages.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Column {
    pub field: String,
    pub title: String,
    #[serde(default)]
    pub badge: bool,
    #[serde(default)]
    pub before: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}

impl Column {
    const FIELDS: &[&str] = &["format", "plays", "number", "lyrics", "favorite"];
    fn valid(&self) -> bool {
        Self::FIELDS.contains(&self.field.as_str())
            && short(&self.title, 10)
            && !self.title.trim().is_empty()
            && !(self.before.is_some() && self.after.is_some())
            && self
                .before
                .iter()
                .chain(&self.after)
                .all(|x| x != &self.field && Self::FIELDS.contains(&x.as_str()))
    }
}

const SURFACES: &[&str] = &[
    "track",
    "library",
    "sidebar",
    "player",
    "mini",
    "queue",
    "lyrics",
    "double-click",
];
pub const ACTIONS: &[&str] = &[
    "toggle",
    "previous",
    "next",
    "volume-up",
    "volume-down",
    "mute",
    "mini",
    "like-now",
    "lyrics",
    "translation",
    "queue",
    "listen",
    "mode",
    "full",
    "stop",
    "home",
    "songs",
    "albums",
    "artists",
    "recent",
    "favorites",
    "settings",
    "plugins",
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandSpec {
    pub id: String,
    pub title: String,
    pub action: String,
    #[serde(default)]
    pub surfaces: Vec<String>,
    #[serde(default)]
    pub when: String,
    #[serde(default)]
    pub shortcut: String,
}

pub fn shortcut(key: &str) -> bool {
    if key.is_empty() {
        return true;
    }
    let mut parts = key;
    let ctrl = parts.starts_with("Ctrl+");
    if ctrl {
        parts = &parts[5..];
    }
    let alt = parts.starts_with("Alt+");
    if alt {
        parts = &parts[4..];
    }
    let key = parts.strip_prefix("Shift+").unwrap_or(parts);
    (ctrl || alt)
        && key.len() == 1
        && (key.as_bytes()[0].is_ascii_uppercase() || key.as_bytes()[0].is_ascii_digit())
}

impl CommandSpec {
    fn valid(&self, m: &Manifest) -> bool {
        valid_id(&self.id)
            && short(&self.title, 32)
            && !self.title.trim().is_empty()
            && matches!(
                self.when.as_str(),
                "" | "playing" | "paused" | "track" | "selection"
            )
            && self.surfaces.len() <= SURFACES.len()
            && self
                .surfaces
                .iter()
                .enumerate()
                .all(|(i, k)| SURFACES.contains(&k.as_str()) && !self.surfaces[..i].contains(k))
            && shortcut(&self.shortcut)
            && (ACTIONS.contains(&self.action.as_str())
                || self.action.strip_prefix("widget:").is_some_and(|id| {
                    m.placements
                        .iter()
                        .any(|p| p.id == id && p.layout.is_none())
                }))
    }
}

impl Manifest {
    pub(crate) fn valid_composition(&self) -> bool {
        if self
            .session_protocol
            .is_some_and(|p| p != 1 || self.kind != Kind::Javascript)
        {
            return false;
        }
        if !self.columns.is_empty()
            && (self.kind != Kind::JsUi
                || self.columns.len() > Column::FIELDS.len()
                || self.columns.iter().enumerate().any(|(i, c)| {
                    !c.valid() || self.columns[..i].iter().any(|prev| prev.field == c.field)
                }))
        {
            return false;
        }
        if !self.commands.is_empty()
            && (self.kind != Kind::JsUi
                || self.commands.len() > 16
                || self.commands.iter().enumerate().any(|(i, c)| {
                    !c.valid(self) || self.commands[..i].iter().any(|old| old.id == c.id)
                }))
        {
            return false;
        }
        let valid_block = |b: &layout::Block| {
            if let Some(id) = b.action.strip_prefix("command:") {
                return self.commands.iter().any(|c| c.id == id);
            }
            !self.declarative || !b.action.starts_with("event:")
        };
        if !self.placements.iter().all(|p| match &p.layout {
            Some(layout) => {
                layout
                    .before
                    .iter()
                    .chain(&layout.after)
                    .all(|key| key != &self.id)
                    && layout.blocks.iter().all(valid_block)
            }
            None => !self.declarative,
        }) || self
            .appearance
            .as_ref()
            .and_then(|a| a.style.as_ref())
            .is_some_and(|s| !s.slots.values().flatten().all(valid_block))
        {
            return false;
        }
        if !self.declarative {
            return true;
        }
        let allowed = self.kind == Kind::JsUi
            || (self.kind == Kind::Provider
                && self
                    .provider
                    .as_ref()
                    .and_then(|p| p.vfs.as_ref())
                    .is_some_and(|v| v.backend == "directory"));
        allowed
            && self.files.is_empty()
            && self.hooks.is_empty()
            && self.requires.iter().all(|r| r.kind() != Kind::Javascript)
            && self.domains.is_empty()
            && self.extensions.is_empty()
            && self.suffixes.is_empty()
            && self.platforms.is_empty()
            && self.skip_with_marker.is_empty()
            && self.priority == 0
            && !self.fallback
    }
}
