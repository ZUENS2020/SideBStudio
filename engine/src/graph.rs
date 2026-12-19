//! Resolve capability and named package edges together. Only a fully admitted
//! dependency can satisfy another plugin. A cycle has no seed.
use super::*;

impl Manifest {
    pub fn conflicts_with(&self, other: &Self) -> bool {
        fn declares(a: &Manifest, b: &Manifest) -> bool {
            a.conflicts
                .get(&b.id)
                .is_some_and(|r| version(&b.version).is_some_and(|v| r.matches(&v)))
        }
        declares(self, other) || declares(other, self)
    }
    pub fn conflict<'a>(&self, all: &'a [Plugin]) -> Option<&'a Plugin> {
        all.iter()
            .find(|p| p.enabled && p.info.id != self.id && self.conflicts_with(&p.info))
    }

    pub fn missing_reason<'a>(
        &'a self,
        all: &'a [Plugin],
        available: &Available,
    ) -> Option<String> {
        if available.missing_package(self).is_none() && available.missing(self).is_none() {
            return None;
        }
        let mut node = self;
        let mut path: Vec<&str> = Vec::new();
        // Do not recurse over arbitrary manifests. Follow the first unsatisfied
        // edge to the actual missing, disabled or mismatched dependency.
        let explanation = loop {
            if let Some(index) = path.iter().position(|&key| key == node.id) {
                path.push(&node.id);
                return Some(format!("循环依赖：{}", path[index..].join(" → ")));
            }
            if path.len() >= 32 {
                break "依赖链过长，请检查插件配置".into();
            }
            path.push(&node.id);
            let (name, candidate) = if let Some(id) = available.missing_package(node) {
                let req = &node.depends[id];
                let label = format!("{id} {req}");
                let p = all.iter().find(|p| p.info.id == id);
                if let Some(p) = p
                    && !version(&p.info.version).is_some_and(|v| req.matches(&v))
                {
                    break format!("需要 {label}，已安装 {}", p.info.version);
                }
                (label, p)
            } else if let Some(req) = available.missing(node) {
                let p = all
                    .iter()
                    .filter(|p| req.matches(&p.info))
                    .max_by_key(|p| p.active());
                if p.is_none()
                    && let Some(installed) = all.iter().find(|p| p.info.kind.provides(req.kind()))
                {
                    break format!("需要{}，已安装 {}", req.label(), installed.info.version);
                }
                (req.label(), p)
            } else {
                break "依赖尚未就绪".into();
            };
            node = match candidate {
                None => break format!("请安装 {name}"),
                Some(p) if !p.enabled => break format!("请启用 {name}"),
                Some(p) if !p.problem.is_empty() => break format!("{name} 不可用 · {}", p.problem),
                Some(p) => &p.info,
            };
        };
        Some(if path.len() > 1 {
            format!("{} · {explanation}", path[1..].join(" → "))
        } else {
            explanation
        })
    }
}

pub(super) fn resolve(mut all: Vec<Plugin>) -> Vec<Plugin> {
    // A conflict from outside the installer has no user-selected winner.
    // Quarantine both until the user explicitly disables one.
    let mut collisions = Vec::new();
    for p in all
        .iter()
        .filter(|p| p.active() && !p.info.conflicts.is_empty())
    {
        for q in all
            .iter()
            .filter(|q| q.active() && p.info.conflicts.contains_key(&q.info.id))
        {
            if p.info.conflicts_with(&q.info) {
                collisions.push((p.info.id.clone(), q.info.id.clone()));
            }
        }
    }
    for (a, b) in collisions {
        for p in &mut all {
            if p.info.id == a || p.info.id == b {
                p.problem = format!(
                    "与 {} 冲突，请停用其中一个",
                    if p.info.id == a { &b } else { &a }
                );
            }
        }
    }
    let available = Available::resolve(&all);
    let pending = all
        .iter()
        .enumerate()
        .filter(|(_, p)| p.active())
        .filter_map(|(i, p)| {
            p.info
                .missing_reason(&all, &available)
                .map(|reason| (i, reason))
        })
        .collect::<Vec<_>>();
    for (i, reason) in pending {
        all[i].problem = reason
    }
    all
}

/// Simulate an update before touching the old directory. Recompute all edges,
/// so replacing one of several providers is safe if another can take over.
pub fn check_change(before: &[Plugin], next: &Manifest) -> Result<()> {
    if let Some(p) = next.conflict(before) {
        return Err(format!("与 {} 冲突，请先停用其中一个", p.info.name).into());
    }
    let mut candidates = before
        .iter()
        .filter(|p| p.active() && p.info.id != next.id)
        .cloned()
        .collect::<Vec<_>>();
    candidates.push(Plugin {
        info: next.clone(),
        dir: PathBuf::new(),
        enabled: true,
        problem: String::new(),
    });
    let available = Available::resolve(&candidates);
    if let Some(reason) = next.missing_reason(&candidates, &available) {
        return Err(format!("{reason}，保留原插件").into());
    }
    for p in candidates.iter().filter(|p| p.info.id != next.id) {
        if let Some(reason) = p.info.missing_reason(&candidates, &available) {
            return Err(format!("更新会影响 {} · {reason}，保留原插件", p.info.name).into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(id: &str, dep: &str) -> Plugin {
        let mut info = Manifest {
            id: id.to_owned(),
            name: id.to_owned(),
            version: "1.0.0".into(),
            kind: Kind::JsUi,
            ..Default::default()
        };
        if !dep.is_empty() {
            info.depends.insert(dep.into(), "^1.0.0".parse().unwrap());
        }
        Plugin {
            info,
            dir: PathBuf::new(),
            problem: String::new(),
            enabled: true,
        }
    }
    #[test]
    fn blocking_is_transitive_and_reversible() {
        let mut graph = vec![item("a", "b"), item("b", "c"), item("c", "")];
        assert!(resolve(graph.clone()).iter().all(Plugin::active));
        let mut update = graph[2].info.clone();
        update.version = "2.0.0".into();
        assert!(check_change(&graph, &update).is_err());
        graph[2].enabled = false;
        let p = resolve(graph.clone());
        assert!(p[1].problem.contains("启用"));
        assert!(p[0].problem.contains("b · 请启用 c"));
        assert!(!p.iter().any(Plugin::active));
        graph[2] = item("c", "a");
        let p = resolve(graph);
        assert!(p.iter().all(|p| p.problem.contains("循环")));
        assert_eq!(p[0].problem, "循环依赖：a → b → c → a");
    }
    #[test]
    fn conflicts_are_symmetric_and_versioned() {
        let mut a = item("a", "");
        let mut b = item("b", "");
        a.info
            .conflicts
            .insert("b".into(), "<2.0.0".parse().unwrap());
        assert!(check_change(&[a.clone()], &b.info).is_err());
        assert!(check_change(&[b.clone()], &a.info).is_err());
        assert!(
            !resolve(vec![a.clone(), b.clone()])
                .iter()
                .any(Plugin::active)
        );
        b.info.version = "2.0.0".into();
        assert!(resolve(vec![a, b]).iter().all(Plugin::active));
    }
}
