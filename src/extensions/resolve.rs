//! Resolve only when the store is open. A row offers a concrete next step,
//! never a blanket "install all" or a silent replacement of another provider.
use super::*;

pub(super) type Steps = BTreeMap<String, Vec<String>>;

#[derive(Clone, Copy)]
struct Build<'a> {
    key: &'a str,
    info: &'a Manifest,
}

/// Build once on opening the store. A large number of unrelated manifests
/// must not consume a dependency search's backtracking budget.
#[derive(Default)]
struct Index<'a> {
    packages: BTreeMap<&'a str, Vec<Build<'a>>>,
    providers: BTreeMap<Kind, Vec<Build<'a>>>,
}

impl<'a> Index<'a> {
    fn insert(&mut self, build: Build<'a>) {
        let m = build.info;
        self.packages.entry(&m.id).or_default().push(build);
        self.providers.entry(m.kind).or_default().push(build);
        if m.kind != Kind::Lyrics && m.kind.provides(Kind::Lyrics) {
            self.providers.entry(Kind::Lyrics).or_default().push(build);
        }
    }
}

enum Need<'a> {
    Package(&'a Manifest, &'a str),
    Capability(&'a plugins::Requirement),
}

impl Need<'_> {
    fn candidates<'a, 'b>(&self, index: &'b Index<'a>) -> &'b [Build<'a>] {
        match *self {
            Self::Package(_, id) => index.packages.get(id),
            Self::Capability(req) => index.providers.get(&req.kind()),
        }
        .map(Vec::as_slice)
        .unwrap_or_default()
    }

    fn matches(&self, candidate: &Manifest) -> bool {
        match *self {
            Self::Package(m, id) => plugins::version(&candidate.version)
                .is_some_and(|version| m.depends[id].matches(&version)),
            Self::Capability(req) => req.matches(candidate),
        }
    }
}

struct Search<'a, 'b> {
    installed: &'a [Plugin],
    index: &'b Index<'a>,
    budget: usize,
}

fn missing<'a>(available: &Available, m: &'a Manifest) -> Option<Need<'a>> {
    if let Some(id) = available.missing_package(m) {
        return Some(Need::Package(m, id));
    }
    available.missing(m).map(Need::Capability)
}

fn eligible(m: &Manifest, installed: &[Plugin]) -> bool {
    m.incompatible().is_none()
        && m.conflict(installed).is_none()
        && installed
            .iter()
            .find(|p| p.info.id == m.id)
            .is_none_or(|p| {
                (!p.active() && p.info == *m)
                    || p.info.kind == Kind::Invalid
                    || p.problem.contains("校验失败")
                    || upgrade(&p.info, m)
            })
}

impl<'a> Search<'a, '_> {
    /// Explore one version per ID. Backtrack if two branches need incompatible
    /// versions, or an upgrade would strand a plugin already in the profile.
    fn step(&mut self, plan: &mut Vec<Build<'a>>) -> Option<Build<'a>> {
        if plan.len() > 32 || self.budget == 0 {
            return None;
        }
        self.budget -= 1;
        let active = self
            .installed
            .iter()
            .filter(|p| p.active() && !plan.iter().any(|b| b.info.id == p.info.id))
            .map(|p| &p.info)
            .chain(plan.iter().map(|b| b.info));
        let resolved = Available::from_enabled(active.clone());
        // Look at the newest prerequisite first. Admission through Available
        // ensures a cycle cannot make itself look complete.
        let unresolved = active.rev().find_map(|m| missing(&resolved, m));
        if let Some(needs) = unresolved {
            for &next in needs.candidates(self.index) {
                if self.budget == 0 {
                    break;
                }
                self.budget -= 1;
                if !needs.matches(next.info)
                    || plan
                        .iter()
                        .any(|p| p.info.id == next.info.id || p.info.conflicts_with(next.info))
                {
                    continue;
                }
                plan.push(next);
                let result = self.step(plan);
                plan.pop();
                if result.is_some() {
                    return result;
                }
            }
            return None;
        }
        plan.iter()
            .skip(1)
            .copied()
            .find(|b| plugins::check_change(self.installed, b.info).is_ok())
    }
}

/// Only the chosen version of each candidate is linked. A historic pin has
/// a distinct store key but always maps to the same installed package ID.
pub(super) fn suggestions(known: &[Plugin], offers: &Offers) -> Steps {
    if offers.is_empty() {
        return Steps::new();
    }
    let available = Available::resolve(known);
    let mut builds = offers
        .iter()
        .filter(|(_, (m, _))| eligible(m, known))
        .map(|(key, (info, _))| Build { key, info })
        .collect::<Vec<_>>();
    builds.sort_by_cached_key(|b| {
        (
            !known.iter().any(|p| p.info.id == b.info.id),
            missing(&available, b.info).is_some(),
            b.info.id.as_str(),
            std::cmp::Reverse(plugins::version(&b.info.version)),
        )
    });
    let mut index = Index::default();
    for b in builds {
        index.insert(b);
    }
    let mut search = Search {
        installed: known,
        index: &index,
        budget: 100_000,
    };
    let mut steps = Steps::new();
    for (key, (root, _)) in offers {
        if search.budget == 0 {
            break;
        }
        let Some(needs) = missing(&available, root) else {
            continue;
        };
        let mut options = Vec::<String>::new();
        let mut found = std::collections::BTreeSet::new();
        let mut plan = vec![Build { key, info: root }];
        for &b in needs.candidates(&index) {
            if search.budget == 0 {
                break;
            }
            if b.info.id == root.id
                || !needs.matches(b.info)
                || b.info.conflicts_with(root)
                || found.contains(&b.info.id)
            {
                continue;
            }
            plan.push(b);
            if let Some(step) = search.step(&mut plan) {
                found.insert(&b.info.id);
                if !options.iter().any(|k| k == step.key) {
                    options.push(step.key.to_owned());
                }
            }
            plan.pop();
        }
        steps.insert(key.clone(), options);
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog(data: &[(&str, &[(&str, &str)])]) -> Offers {
        data.iter()
            .map(|&(key, links)| {
                let (id, ver) = key.split_once('@').unwrap_or((key, "2.0.0"));
                let m = Manifest {
                    kind: Kind::JsUi,
                    id: id.into(),
                    version: ver.into(),
                    name: id.into(),
                    depends: links
                        .iter()
                        .map(|&(k, v)| (k.to_string(), v.parse().unwrap()))
                        .collect(),
                    ..Default::default()
                };
                (key.to_string(), (m, PathBuf::new()))
            })
            .collect()
    }
    fn enabled(offers: &Offers, id: &str) -> Plugin {
        Plugin {
            info: offers[id].0.clone(),
            dir: PathBuf::new(),
            enabled: true,
            problem: String::new(),
        }
    }

    #[test]
    fn shared_chain_scales_independently_of_unrelated_packages() {
        let mut store = catalog(&[
            ("z-base", &[]),
            ("z-middle", &[("z-base", "^2.0.0")]),
            ("z-adapter", &[("z-middle", "^2.0.0")]),
        ]);
        for n in 0..1024 {
            let id = format!("demo-{n:04}");
            store.extend(catalog(&[(&id, &[("z-adapter", "^2.0.0")])]));
        }
        let steps = suggestions(&[], &store);
        for n in 0..1024 {
            assert_eq!(steps[&format!("demo-{n:04}")], ["z-base"]);
        }
    }

    #[test]
    fn paused_script_provider_can_supply_lyrics_after_installing_its_engine() {
        let mut store = catalog(&[
            ("consumer", &[]),
            ("lyrics-x", &[("engine", "^2.0.0")]),
            ("engine", &[]),
        ]);
        store.get_mut("consumer").unwrap().0.requires = vec![Kind::Lyrics.into()];
        store.get_mut("lyrics-x").unwrap().0.kind = Kind::JsProvider;
        let mut provider = enabled(&store, "lyrics-x");
        provider.problem = "请安装 engine".into();
        assert_eq!(suggestions(&[provider], &store)["consumer"], ["engine"]);
    }

    #[test]
    fn pinned_version_is_hidden_except_when_requested() {
        let store = catalog(&[
            ("client", &[("base", "^1.0.0")]),
            ("base", &[]),
            ("base@1.4.0", &[]),
            ("base@1.11.0", &[]),
        ]);
        assert_eq!(suggestions(&[], &store)["client"], ["base@1.11.0"]);
        let current = enabled(&store, "base");
        assert!(
            suggestions(&[current], &store)["client"].is_empty(),
            "never downgrade a working installation"
        );
        let rows = rows(&[], &store, true);
        let old = rows.iter().find(|r| r.key == "base@1.11.0").unwrap();
        assert_eq!(old.id, "base");
        assert_eq!(rows.iter().filter(|r| r.id == r.key).count(), 2);
    }

    #[test]
    fn backtracks_to_the_common_version_then_rechecks_the_profile() {
        let mut store = catalog(&[
            ("client", &[("left", "^2.0.0"), ("right", "^2.0.0")]),
            ("left", &[("base", ">=1.0.0")]),
            ("right", &[("base", "<2.0.0")]),
            ("base", &[]),
            ("base@1.2.0", &[]),
        ]);
        assert_eq!(suggestions(&[], &store)["client"], ["base@1.2.0"]);
        let mut installed = vec![enabled(&store, "base@1.2.0")];
        assert_eq!(suggestions(&installed, &store)["client"], ["left"]);
        installed.push(enabled(&store, "left"));
        assert_eq!(suggestions(&installed, &store)["client"], ["right"]);
        installed.push(enabled(&store, "right"));
        assert!(!suggestions(&installed, &store).contains_key("client"));
        store.remove("base@1.2.0");
        assert!(suggestions(&[], &store)["client"].is_empty());
    }

    #[test]
    fn cycle_and_conflicting_siblings_have_no_action() {
        let mut store = catalog(&[
            ("root", &[("left", "^2.0.0"), ("right", "^2.0.0")]),
            ("left", &[]),
            ("right", &[]),
        ]);
        store
            .get_mut("right")
            .unwrap()
            .0
            .conflicts
            .insert("left".into(), ">=1.0.0".parse().unwrap());
        assert!(suggestions(&[], &store)["root"].is_empty());
        let cycle = catalog(&[("a", &[("b", "^2.0.0")]), ("b", &[("a", "^2.0.0")])]);
        assert!(suggestions(&[], &cycle)["a"].is_empty());
    }
}
