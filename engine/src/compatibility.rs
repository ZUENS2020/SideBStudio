//! API 2 uses stable SemVer releases. A bare capability accepts any release.
use super::*;
use semver::{Version, VersionReq};

pub fn version(raw: &str) -> Option<Version> {
    let v = Version::parse(raw).ok()?;
    (raw.len() <= 32 && v.pre.is_empty() && v.build.is_empty()).then_some(v)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Compatibility {
    pub host: VersionReq,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged, deny_unknown_fields)]
pub enum Requirement {
    Any(Kind),
    Versioned {
        capability: Kind,
        version: VersionReq,
    },
}
impl From<Kind> for Requirement {
    fn from(k: Kind) -> Self {
        Self::Any(k)
    }
}
impl Requirement {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Any(k) | Self::Versioned { capability: k, .. } => *k,
        }
    }
    pub fn label(&self) -> String {
        match self {
            Self::Any(k) => k.label().to_owned(),
            Self::Versioned {
                capability,
                version,
            } => format!("{} {version}", capability.label()),
        }
    }
    pub fn accepts(&self, kind: Kind, v: &Version) -> bool {
        kind.provides(self.kind())
            && match self {
                Self::Any(_) => true,
                Self::Versioned { version, .. } => version.matches(v),
            }
    }
    pub fn matches(&self, m: &Manifest) -> bool {
        version(&m.version).is_some_and(|v| self.accepts(m.kind, &v))
    }
}
fn valid(req: &VersionReq) -> bool {
    (1..=8).contains(&req.comparators.len())
        && req
            .comparators
            .iter()
            .all(|c| c.patch.is_some() && c.pre.is_empty())
}

// Only official IDs have a minimum supported build. Third-party providers
// can implement the same protocol with independent release numbering.
fn minimum(id: &str) -> Option<Version> {
    match id {
        "netease-lyrics" => Some(Version::new(2, 2, 1)),
        "lyrics" | "translation" | "javascript" | "aggregate-lyrics" | "lrclib" | "effects"
        | "ncm" | "converter" | "cloudmusic" => Some(Version::new(2, 0, 0)),
        _ => None,
    }
}
impl Manifest {
    pub(super) fn valid_versions(&self) -> bool {
        version(&self.version).is_some()
            && self.depends.len() <= 16
            && self.conflicts.len() <= 16
            && self
                .depends
                .iter()
                .chain(&self.conflicts)
                .all(|(key, range)| key != &self.id && valid_id(key) && valid(range))
            && !self
                .depends
                .keys()
                .any(|key| self.conflicts.contains_key(key))
            && self.compatibility.as_ref().is_none_or(|c| valid(&c.host))
            && self.requires.iter().all(|r| match r {
                Requirement::Any(_) => true,
                Requirement::Versioned { version, .. } => valid(version),
            })
    }
    pub fn incompatible(&self) -> Option<String> {
        if let Some(c) = &self.compatibility
            && !c
                .host
                .matches(&Version::parse(env!("CARGO_PKG_VERSION")).expect("workspace version"))
        {
            return Some(format!(
                "需要 Side B {}，当前版本 {}，请检查客户端更新",
                c.host,
                env!("CARGO_PKG_VERSION")
            ));
        }
        if let Some(min) = minimum(&self.id)
            && version(&self.version).is_none_or(|v| v < min)
        {
            return Some(format!("请更新{}至 {min} 或更高版本", self.name));
        }
        None
    }
    pub fn javascript<'a>(&self, all: &'a [Plugin]) -> Option<&'a Plugin> {
        let req = self
            .requires
            .iter()
            .find(|r| r.kind() == Kind::Javascript)?;
        all.iter().find(|p| p.active() && req.matches(&p.info))
    }
}
