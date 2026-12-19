//! Shared contract for packaged component overrides and live panels.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub col: u8,
    pub row: u8,
    pub span: u8,
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub bind: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub options: Vec<String>,
}
pub fn short(s: &str, limit: usize) -> bool {
    s.chars().count() <= limit && !s.chars().any(char::is_control)
}
pub fn valid(blocks: &[Block], slot: Option<&str>) -> bool {
    let rows = match slot {
        Some("dock") => 1,
        Some("cover" | "lyrics") => 6,
        None => 20,
        _ => return false,
    };
    if slot.is_some() && blocks.is_empty() {
        return false;
    }
    if slot == Some("dock")
        && !blocks
            .iter()
            .any(|b| b.kind == "button" && b.action == "toggle")
    {
        return false;
    }
    blocks.len() <= 48
        && blocks.iter().enumerate().all(|(i, b)| {
            let interactive = matches!(b.kind.as_str(), "input" | "menu" | "slider" | "switch");
            let clickable = b.kind == "button";
            let local = matches!(
                b.action.as_str(),
                "toggle" | "previous" | "next" | "mute" | "listen" | "queue" | "mode" | "like-now"
            );
            let callback = b.action.strip_prefix("event:").is_some_and(super::valid_id);
            (1..=12).contains(&b.span)
                && b.col <= 12 - b.span
                && b.row < rows
                && short(&b.label, 48)
                && short(&b.value, 144)
                && matches!(
                    b.bind.as_str(),
                    "" | "title"
                        | "artist"
                        | "album"
                        | "elapsed"
                        | "remaining"
                        | "lyric"
                        | "translation"
                        | "playing"
                        | "volume"
                )
                && if interactive {
                    slot.is_none() && callback
                } else if clickable {
                    local
                        || b.action
                            .strip_prefix("command:")
                            .is_some_and(super::valid_id)
                        || slot.is_none() && callback
                } else {
                    b.action.is_empty()
                        && matches!(
                            b.kind.as_str(),
                            "metric" | "text" | "volume" | "progress" | "art"
                        )
                }
                && if b.kind == "menu" {
                    (1..=12).contains(&b.options.len())
                        && b.options
                            .iter()
                            .all(|s| !s.trim().is_empty() && short(s, 32))
                } else {
                    b.options.is_empty()
                }
                && (b.kind != "slider" || b.value.parse::<u8>().is_ok_and(|v| v <= 100))
                && !blocks[..i]
                    .iter()
                    .any(|a| a.row == b.row && a.col < b.col + b.span && b.col < a.col + a.span)
        })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    pub font: Option<String>,
    pub gap: Option<u8>,
    pub shadow: Option<u8>,
    pub material: Option<String>,
    pub motion: Option<String>,
    pub duration: Option<u16>,
    pub slots: std::collections::BTreeMap<String, Vec<Block>>,
}
impl Style {
    pub fn valid(&self) -> bool {
        self.font
            .as_ref()
            .is_none_or(|s| !s.trim().is_empty() && short(s, 64))
            && self.gap.is_none_or(|n| n <= 24)
            && self.shadow.is_none_or(|n| n <= 40)
            && self.duration.is_none_or(|n| n <= 600)
            && matches!(
                self.material.as_deref(),
                None | Some("glass" | "solid" | "tint")
            )
            && matches!(
                self.motion.as_deref(),
                None | Some("spring" | "slide" | "fade" | "none")
            )
            && self.slots.iter().all(|(k, v)| valid(v, Some(k)))
    }
}

/// Inline page contributions live inside the host's real scroll and navigation tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub append: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    pub order: Vec<String>,
    #[serde(default)]
    pub blocks: Vec<Block>,
    #[serde(default)]
    pub heading: Option<String>,
}
impl Page {
    pub fn valid(&self, target: &str) -> bool {
        let home = target == "page-home";
        let allowed: &[&str] = match target {
            "page-home" => &["featured", "recent", "custom"],
            "page-source" | "page-library" | "page-songs" | "page-album" | "page-recent"
            | "page-artists" | "page-albums" => &["content", "custom"],
            _ => return false,
        };
        self.heading
            .as_ref()
            .is_none_or(|s| !s.trim().is_empty() && short(s, 48))
            && (!self.append || (self.order == ["custom"] && self.heading.is_none()))
            && (self.before.is_none() || self.after.is_none())
            && self
                .before
                .iter()
                .chain(&self.after)
                .all(|key| self.append && super::valid_id(key))
            && !self.order.is_empty()
            && self.order.len() <= allowed.len()
            && self
                .order
                .iter()
                .enumerate()
                .all(|(i, key)| allowed.contains(&key.as_str()) && !self.order[..i].contains(key))
            && self.order.iter().any(|k| k == "custom") != self.blocks.is_empty()
            && self.blocks.iter().all(|b| home || b.row < 2)
            && valid(&self.blocks, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_order_matches_native_regions() {
        let mut p = Page {
            append: false,
            before: None,
            after: None,
            order: vec!["recent".into(), "featured".into()],
            heading: None,
            blocks: vec![],
        };
        assert!(p.valid("page-home"));
        assert!(!p.valid("page-library"));
        p.order.push("custom".into());
        assert!(!p.valid("page-home"));
        p.order = vec!["content".into(), "content".into()];
        assert!(!p.valid("page-source"));
    }
    #[test]
    fn bounded_native_slots() {
        let mut block = Block {
            span: 6,
            kind: "button".into(),
            action: "toggle".into(),
            ..Default::default()
        };
        assert!(valid(&[block.clone()], Some("dock")));
        assert!(!valid(&[block.clone(), block.clone()], None));
        block.action = "event:sort".into();
        assert!(valid(&[block.clone()], None));
        assert!(!valid(&[block.clone()], Some("cover")));
        block.action = "shell".into();
        assert!(!valid(&[block], None));
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub key: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub icon: String,
}
impl Link {
    fn valid(&self) -> bool {
        short(&self.title, 32)
            && (self.title.is_empty() || !self.title.trim().is_empty())
            && matches!(
                self.icon.as_str(),
                "" | "grid"
                    | "folder"
                    | "music"
                    | "album"
                    | "artist"
                    | "list"
                    | "heart"
                    | "star"
                    | "time"
                    | "lyrics"
                    | "plugin"
            )
    }
}
pub const NAV_KEYS: [&str; 10] = [
    "recent",
    "artists",
    "albums",
    "songs",
    "favorites",
    "history",
    "frequent",
    "home",
    "",
    "cache",
];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Navigation {
    pub order: Vec<String>,
    pub items: Vec<Link>,
}
impl Navigation {
    pub fn valid(&self, placements: &[super::Placement]) -> bool {
        !self.order.is_empty()
            && self.order.len() <= 5
            && self.order.iter().enumerate().all(|(i, k)| {
                matches!(
                    k.as_str(),
                    "online" | "library" | "folders" | "lists" | "extensions"
                ) && !self.order[..i].contains(k)
            })
            && self.items.len() <= 32
            && self.items.iter().enumerate().all(|(i, l)| {
                l.valid()
                    && !l.key.is_empty()
                    && (if l.key == "group" {
                        !l.title.is_empty()
                    } else {
                        !self.items[..i].iter().any(|v| v.key == l.key)
                            && (NAV_KEYS.contains(&l.key.as_str())
                                || l.key.strip_prefix("widget:").is_some_and(|id| {
                                    placements
                                        .iter()
                                        .any(|p| p.id == id && p.target == "sidebar")
                                }))
                    })
            })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vfs {
    pub backend: String,
    pub roots: Vec<Link>,
}
impl Vfs {
    pub fn valid(&self) -> bool {
        (1..=16).contains(&self.roots.len())
            && self.roots.iter().enumerate().all(|(i, r)| {
                r.valid()
                    && !r.title.is_empty()
                    && (1..=128).contains(&r.key.len())
                    && r.key
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
                    && !self.roots[..i].iter().any(|v| v.key == r.key)
            })
            && match self.backend.as_str() {
                "directory" => self.roots.len() == 1 && self.roots[0].key == "root",
                "remote" => true,
                _ => false,
            }
    }
}
