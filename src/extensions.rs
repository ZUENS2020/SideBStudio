//! The library, player and settings are built into Side B. Discovery reads
//! manifests only, and installs from files always start disabled.
use super::*;
use plugins::{Available, Kind, Manifest, Plugin, Store};
use std::{collections::BTreeMap, path::PathBuf};

type Offers = BTreeMap<String, (Manifest, PathBuf)>;
fn folder(store: &Store) -> PathBuf {
    let here = store.catalog.parent().unwrap_or(std::path::Path::new("."));
    let local = here.join("Plugins");
    if local.is_dir() {
        return local;
    }
    #[cfg(target_os = "macos")]
    if here.ends_with("Contents/Resources")
        && let Some(parent) = here.ancestors().nth(3)
    {
        return parent.join("Plugins");
    }
    local
}
#[cfg(feature = "view-tests")]
fn fixtures(store: &Store) -> Offers {
    std::fs::read_dir(folder(store))
        .into_iter()
        .flatten()
        .flatten()
        .take(256)
        .filter(|f| f.file_type().is_ok_and(|ty| ty.is_file()))
        .filter_map(|f| {
            let path = f.path();
            if path.extension()?.to_str()? != "sbp" {
                return None;
            }
            let meta = store.inspect(&path).ok()?;
            if path.file_stem()?.to_str()? != meta.id {
                return None;
            }
            Some((meta.id.clone(), (meta, path)))
        })
        .collect()
}
fn upgrade(current: &Manifest, candidate: &Manifest) -> bool {
    if current == candidate || current.id != candidate.id || current.kind != candidate.kind {
        return false;
    }
    if current.signature.is_some() && candidate.signature.is_none() {
        return false;
    }
    match (
        plugins::version(&current.version),
        plugins::version(&candidate.version),
    ) {
        (Some(a), Some(b)) => b >= a,
        _ => false,
    }
}
fn group(kind: Kind) -> (u8, &'static str, &'static str) {
    match kind {
        Kind::Lyrics | Kind::Sidecar | Kind::JsLyrics => (0, "歌词", "lyrics"),
        Kind::Translation => (1, "翻译", "translate"),
        Kind::JsProvider => (2, "在线歌词", "lyrics"),
        Kind::Decoder => (3, "音频", "vol"),
        Kind::Javascript | Kind::JsCommand => (4, "脚本", "plugin"),
        Kind::Effects => (5, "音效", "eq"),
        Kind::JsUi => (6, "界面", "grid"),
        Kind::Provider => (7, "音乐来源", "folder"),
        Kind::Invalid => (8, "插件", "plugin"),
    }
}
// Only upgrade an unambiguous, previously enabled provider on explicit click.
// Never select a new author, install a missing plugin or grant a permission here.
fn dependency_update<'a>(
    known: &'a [Plugin],
    offers: &Offers,
    req: &plugins::Requirement,
    available: &Available,
) -> Option<&'a Plugin> {
    let mut choices = known.iter().filter(|p| {
        p.enabled
            && p.info.kind.provides(req.kind())
            && offers.get(&p.info.id).is_some_and(|(m, _)| {
                m.incompatible().is_none()
                    && req.matches(m)
                    && upgrade(&p.info, m)
                    && available.missing(m).is_none()
            })
    });
    let only = choices.next()?;
    choices.next().is_none().then_some(only)
}
fn rows(known: &[Plugin], offers: &Offers, online: bool) -> Vec<Addon> {
    let available = Available::resolve(known);
    let mut ids = offers
        .keys()
        .chain(known.iter().filter(|_| !online).map(|p| &p.info.id))
        .collect::<Vec<_>>();
    ids.sort();
    ids.dedup();
    let mut entries = ids
        .into_iter()
        .map(|id| {
            let local = known.iter().find(|p| &p.info.id == id);
            let offer = offers.get(id).map(|(m, _)| m);
            let broken = local
                .is_some_and(|p| p.info.kind == Kind::Invalid || p.problem.contains("校验失败"));
            let m = offer
                .filter(|_| online)
                .or_else(|| local.map(|p| &p.info).filter(|_| !broken).or(offer))
                .or_else(|| local.map(|p| &p.info))
                .unwrap();
            let (rank, kind, icon) = group(m.kind);
            let enabled = local.is_some_and(|p| p.enabled);
            let active = local.is_some_and(Plugin::active);
            let problem = local.map(|p| p.problem.as_str()).unwrap_or("");
            let update = online && local.zip(offer).is_some_and(|(p, m)| upgrade(&p.info, m));
            let incompatible = m.incompatible();
            let missing = available.missing(m);
            let dependency =
                missing.and_then(|req| dependency_update(known, offers, req, &available));
            let hint = incompatible.clone().or_else(|| {
                missing.map(|r| {
                    format!(
                        "需要{}{}",
                        r.label(),
                        dependency
                            .map(|p| format!(" · 更新{}", p.info.name))
                            .unwrap_or_else(|| " · 请先安装或启用".into())
                    )
                })
            });
            let info = if broken && offer.is_some() {
                "已安装的版本与播放器不匹配，可重新安装。".to_owned()
            } else if !problem.is_empty() {
                problem.to_owned()
            } else {
                m.description.clone()
            };
            let badge = if active {
                "已启用"
            } else if local.is_none() {
                "未安装"
            } else if !problem.is_empty() {
                "待处理"
            } else {
                "已停用"
            };
            (
                rank,
                Addon {
                    blocked: incompatible.is_some(),
                    dependency: dependency.map(|p| p.info.id.as_str()).unwrap_or("").into(),
                    id: id.as_str().into(),
                    category: kind.into(),
                    source: Default::default(),
                    permissions: m.domains.join("、").into(),
                    needs: m
                        .compatibility
                        .iter()
                        .map(|c| format!("Side B {}", c.host))
                        .chain(m.requires.iter().map(|s| s.label()))
                        .collect::<Vec<_>>()
                        .join("、")
                        .into(),
                    description: hint
                        .as_ref()
                        .map(|h| format!("{h}。{}", m.description))
                        .unwrap_or_else(|| m.description.clone())
                        .into(),
                    signed: m.signature.is_some(),
                    name: m.name.as_str().into(),
                    summary: if let Some(message) = hint.filter(|_| online) {
                        message.into()
                    } else if online {
                        m.description
                            .split(['。', '；', '，'])
                            .next()
                            .unwrap_or("")
                            .trim()
                            .into()
                    } else {
                        info.into()
                    },
                    icon: icon.into(),
                    detail: format!("{kind} · {} · {badge}", m.version).into(),
                    active,
                    installed: local.is_some(),
                    enabled,
                    repair: (broken || update) && offer.is_some(),
                    network: local.is_some_and(|p| !p.info.domains.is_empty()),
                    bad: !problem.is_empty(),
                },
            )
        })
        .collect::<Vec<_>>();
    // Preserve the stable ID order within each category, including third-party providers.
    entries.sort_by_key(|(rank, _)| *rank);
    entries.into_iter().map(|(_, row)| row).collect()
}
fn change(
    store: &Store,
    op: &str,
    id: &str,
    host: &str,
    files: Option<Vec<PathBuf>>,
) -> media::Result<String> {
    match op {
        "browse" | "local" | "reload" => (),
        "market" => return market::refresh(store),
        "install" => {
            let Some(paths) = files else {
                return Ok(String::new());
            };
            let mut installed = 0;
            let mut issues = vec![];
            for path in paths {
                match store.install(&path) {
                    Ok(_) => installed += 1,
                    Err(e) => issues.push(e.to_string()),
                }
            }
            if !issues.is_empty() {
                return Ok(format!(
                    "已安装 {installed} 个，{} 个失败 · {}",
                    issues.len(),
                    issues[0]
                ));
            }
            return Ok(format!("已安装 {installed} 个插件，请选择要启用的功能"));
        }
        "get" | "download" => {
            let selected = if op == "download" {
                market::cached().remove(id)
            } else {
                None
            };
            #[cfg(feature = "view-tests")]
            let catalog = if op == "get" && std::env::var_os("SIDEB_FIXTURES").is_some() {
                fixtures(store)
            } else {
                Offers::new()
            };
            #[cfg(not(feature = "view-tests"))]
            let catalog = Offers::new();
            let meta = if op == "download" {
                &selected.as_ref().ok_or("请刷新插件市场")?.0
            } else {
                &catalog.get(id).ok_or("未找到插件包，请从文件安装")?.0
            };
            if let Some(reason) = meta.incompatible() {
                return Err(reason.into());
            }
            let current = store.list();
            let local = current.iter().find(|p| p.info.id == id);
            let repairing = local
                .is_some_and(|p| p.info.kind == Kind::Invalid || p.problem.contains("校验失败"));
            if let Some(p) = local
                && !repairing
                && (op == "get" || !upgrade(&p.info, meta))
            {
                return Err("已安装此版本或更新的版本，请刷新列表".into());
            }
            // Only allow explicit activation of the item shown. Dependencies
            // are separate user choices. No network permission is implied.
            if let Some(dep) = Available::resolve(&current).missing(meta) {
                return Err(format!("请先安装或启用{}", dep.label()).into());
            }
            let installed = if let Some((m, pin)) = selected {
                market::install(store, &m, &pin)?
            } else {
                store.install(&catalog[id].1)?
            };
            if installed.id != id {
                return Err("安装期间插件已发生改变，请重试".into());
            }
            if local.is_some_and(|p| !p.enabled) {
                return Ok(format!("已更新{}，保持停用", installed.name));
            }
            store.enable(id, true)?;
            return Ok(if installed.domains.is_empty() {
                format!("已启用{}", installed.name)
            } else {
                format!(
                    "{}已安装，联网仍关闭。点击「联网权限」授权。",
                    installed.name
                )
            });
        }
        "on" | "off" => store.enable(id, op == "on")?,
        "remove" => {
            store.uninstall(id)?;
            return Ok("已移除插件，音乐文件保持不变".into());
        }
        "grant" | "revoke" => store.permit(id, host, op == "grant")?,
        _ => return Err("未知插件操作".into()),
    }
    Ok(String::new())
}
fn source_names(manifest: &Manifest, host: &str) -> String {
    manifest
        .sources
        .iter()
        .filter(|source| source.domains.iter().any(|domain| domain == host))
        .map(|source| source.name.as_str())
        .collect::<Vec<_>>()
        .join("、")
}
fn access(u: &Studio, id: &str, all: &[Plugin]) {
    if let Some(p) = all
        .iter()
        .find(|p| p.info.id == id && !p.info.domains.is_empty())
    {
        let granted = p.grants();
        let items = p
            .info
            .domains
            .iter()
            .map(|host| Access {
                host: host.as_str().into(),
                sources: source_names(&p.info, host).into(),
                allowed: granted.contains(host),
            })
            .collect::<Vec<_>>();
        u.set_domains(ModelRc::new(VecModel::from(items)));
        u.set_permission_title(format!("{} · 联网权限", p.info.name).into());
        u.set_permission_text(if p.info.kind==Kind::Provider{
            "账号域名用于扫码、读取音乐及提交你在此来源的编辑。媒体域名及其子域仅用于音频播放。只授权你信任的来源。"
        }else if p.info.kind==Kind::JsProvider{
            "允许后，缺少本地时间轴时会自动向所选域名发送曲名、歌手、专辑和时长。不会发送音频文件或本地路径。"
        }else{"允许后，手动运行脚本时可向所选域名发送歌曲信息。每次运行最多一次 HTTPS 请求。"}.into());
        u.set_inspector(id.into())
    } else {
        u.set_inspector("".into())
    }
}
// A manifest-only change (new extensions, priority or sources) must also
// invalidate consumers. Compare the snapshots directly, without copying files.
fn changed(before: &[Plugin], after: &[Plugin], affects: fn(Kind) -> bool) -> bool {
    fn active(all: &[Plugin], affects: fn(Kind) -> bool) -> impl Iterator<Item = &Manifest> {
        all.iter()
            .filter(move |p| p.active() && affects(p.info.kind))
            .map(|p| &p.info)
    }
    active(before, affects).ne(active(after, affects))
}
pub fn refresh_features(u: &Studio) {
    crate::hooks::configure(u);
    u.set_has_providers(plugins::has(Kind::Provider));
    crate::sources::refresh_sidebar(u);
    u.set_can_read(side_b::lyrics::enabled());
    u.set_can_script(plugins::has(Kind::JsCommand));
    u.set_can_effect(plugins::has(Kind::Effects));
}
pub fn manage(u: &Studio, op: String, id: String, host: String, paths: Option<Vec<PathBuf>>) {
    if u.get_installing() {
        return;
    }
    if op == "connect" {
        crate::sources::open(u, &id);
        return;
    }
    if op == "access" {
        access(u, &id, &plugins::current());
        return;
    }
    let online = op == "market"
        || (u.get_market_open() && !matches!(op.as_str(), "local" | "browse" | "install"));
    if online != u.get_market_open() {
        u.set_addons(ModelRc::default());
    }
    u.set_market_open(online);
    u.set_installing(true);
    if op != "reload" {
        u.set_addon_notice(
            if op == "market" {
                "正在从 GitHub 读取市场…"
            } else {
                "正在处理…"
            }
            .into(),
        );
    }
    u.set_removing("".into());
    let weak = u.as_weak();
    let before = plugins::current();
    std::thread::spawn(move || {
        let store = Store::local();
        let paths = if op == "install" && paths.is_none() {
            rfd::FileDialog::new()
                .set_title("安装 Side B 功能插件")
                .set_directory(folder(&store))
                .add_filter("Side B 插件", &["sbp"])
                .pick_files()
        } else {
            paths
        };
        let msg = change(&store, &op, &id, &host, paths).unwrap_or_else(|e| e.to_string());
        let all = plugins::refresh();
        let mut sources = BTreeMap::new();
        let catalog: Offers = if online {
            market::cached()
                .into_iter()
                .map(|(id, (m, pin))| {
                    sources.insert(
                        id.clone(),
                        format!("{} @ {}", pin.repository, &pin.commit[..10]),
                    );
                    (id, (m, PathBuf::new()))
                })
                .collect()
        } else {
            Offers::new()
        };

        for old in before.iter().filter(|p| p.info.kind == Kind::Provider) {
            if (op == "revoke" && old.info.id == id)
                || !all.iter().any(|p| p.active() && p.info == old.info)
            {
                side_b::provider::revoke(&old.info.id);
            }
        }
        let audio = changed(&before, &all, |k| k == Kind::Decoder);
        let lyrics = changed(&before, &all, Kind::affects_lyrics)
            || matches!(op.as_str(), "grant" | "revoke" | "install");
        let _ = weak.upgrade_in_event_loop(move |u| {
            u.set_installing(false);
            if op != "reload" {
                u.set_addon_notice(if !msg.is_empty() {
                    msg.clone().into()
                } else if online {
                    "Side B 插件市场 · 安装不会授予联网权限".into()
                } else {
                    "插件默认离线 · 联网权限可按域名授权".into()
                });
            }
            let mut entries = rows(&all, &catalog, online);
            for row in &mut entries {
                if let Some(source) = sources.get(row.id.as_str()) {
                    row.source = source.as_str().into();
                }
            }
            u.set_addons(ModelRc::new(VecModel::from(entries)));
            if !u.get_inspector().is_empty() {
                access(&u, &u.get_inspector(), &all);
            }
            refresh_features(&u);
            APP.with_borrow_mut(|a| {
                if !msg.is_empty() && !online {
                    let weak = u.as_weak();
                    let notice = msg.clone();
                    Timer::single_shot(Duration::from_secs(4), move || {
                        if let Some(u) = weak.upgrade() {
                            APP.with_borrow_mut(|a| {
                                if a.d.error == notice {
                                    a.d.error.clear();
                                    if !a.scanning {
                                        u.set_status("".into())
                                    }
                                }
                            })
                        }
                    });
                }
                if !online {
                    a.d.error = msg;
                }
                if !u.get_can_effect() {
                    a.d.effect = None;
                }
                if lyrics || audio {
                    side_b::lyrics::invalidate();
                    u.set_matching(false);
                    a.d.lyric_id = None;
                    a.d.revision = a.d.revision.wrapping_add(1);
                    a.d.sheet = Default::default();
                    a.d.refresh_lyric_filter();
                    if !a.d.s.roots.is_empty() {
                        rescan(&u, a);
                    }
                }
                sync(&u, a)
            });
        });
    });
}
pub fn bind(u: &Studio) {
    let watch = u.as_weak();
    Timer::single_shot(Duration::from_millis(1400), move || {
        if watch.upgrade().is_some() {
            std::thread::spawn(move || watch_plugins(watch));
        }
    });
    let w = u.as_weak();
    u.on_filter_addons(|items, query, category| {
        let q = query.trim().to_lowercase();
        let result = items
            .iter()
            .filter(|p| {
                if category == -1 {
                    return p.id == query;
                }
                let matches = match category {
                    1 => matches!(p.category.as_str(), "音频" | "音效"),
                    2 => matches!(p.category.as_str(), "歌词" | "在线歌词" | "翻译"),
                    3 => p.category == "界面",
                    4 => p.category == "脚本",
                    5 => p.category == "音乐来源",
                    6 => p.repair,
                    _ => true,
                };
                matches
                    && (q.is_empty()
                        || [
                            &p.id,
                            &p.name,
                            &p.category,
                            &p.description,
                            &p.source,
                            &p.permissions,
                        ]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&q)))
            })
            .collect::<Vec<_>>();
        ModelRc::new(VecModel::from(result))
    });
    u.on_manage(move |op, id, host| {
        if let Some(u) = w.upgrade() {
            manage(&u, op.into(), id.into(), host.into(), None)
        }
    });
}

fn watch_plugins(weak: slint::Weak<Studio>) {
    use notify::{EventKind, RecursiveMode, Watcher};
    let store = Store::local();
    let root = store.root().to_owned();
    if std::fs::create_dir_all(&root).is_err() {
        return;
    }
    let (send, recv) = std::sync::mpsc::sync_channel(1);
    // Reconcile once after registration. Changes made between the initial
    // manifest scan and this deferred watcher would otherwise be missed.
    let _ = send.try_send(());
    let Ok(mut watcher) = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
        if let Ok(e) = ev
            && matches!(
                e.kind,
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
            )
        {
            let _ = send.try_send(());
        }
    }) else {
        return;
    };
    if watcher.watch(&root, RecursiveMode::Recursive).is_err() {
        return;
    }
    while recv.recv().is_ok() {
        while recv.recv_timeout(Duration::from_millis(400)).is_ok() {}
        let previous = plugins::current();
        let fresh = store.list();
        if (fresh.len() != previous.len()
            || fresh
                .iter()
                .zip(previous.iter())
                .any(|(a, b)| a.info != b.info || a.enabled != b.enabled || a.problem != b.problem))
            && weak
                .upgrade_in_event_loop(|u| {
                    manage(&u, "reload".into(), String::new(), String::new(), None)
                })
                .is_err()
        {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacing_metadata_refreshes_only_its_consumers() {
        let mut p = Plugin {
            info: Manifest {
                kind: Kind::Decoder,
                id: "third-party".into(),
                ..Default::default()
            },
            dir: PathBuf::new(),
            enabled: true,
            problem: String::new(),
        };
        let before = [p.clone()];
        p.info.extensions.push("demo".into());
        let after = [p];
        assert!(changed(&before, &after, |k| k == Kind::Decoder));
        assert!(!changed(&before, &after, Kind::affects_lyrics));
    }
    #[test]
    fn permission_labels_follow_manifest_domains() {
        let m: Manifest = serde_json::from_value(serde_json::json!({
            "api":2, "id":"demo", "name":"Demo", "kind":"js-provider", "version":"2.0.0", "description":"Demo",
            "sources":[
                {"id":"a","name":"甲","domains":["a.example","common.example"],"capabilities":["lyrics.fetch"],"outputs":["line"]},
                {"id":"b","name":"乙","domains":["b.example","common.example"],"capabilities":["lyrics.fetch"],"outputs":["line"]}
            ]
        })).unwrap();
        assert_eq!(source_names(&m, "a.example"), "甲");
        assert_eq!(source_names(&m, "common.example"), "甲、乙");
        assert_eq!(source_names(&m, "unknown.example"), "");
    }
    #[test]
    fn dependency_action_only_targets_a_unique_enabled_upgrade() {
        let engine = Plugin {
            info: Manifest {
                id: "engine".into(),
                name: "Engine".into(),
                kind: Kind::Javascript,
                version: "1.0.0".into(),
                ..Default::default()
            },
            dir: Default::default(),
            enabled: true,
            problem: String::new(),
        };
        let mut updated = engine.info.clone();
        updated.version = "2.0.0".into();
        let app = Manifest {
            id: "app".into(),
            kind: Kind::JsCommand,
            version: "1.0.0".into(),
            requires: serde_json::from_str(r#"[{"capability":"javascript","version":">=2.0.0"}]"#)
                .unwrap(),
            ..Default::default()
        };
        let offers = Offers::from([
            ("app".into(), (app, PathBuf::new())),
            ("engine".into(), (updated, PathBuf::new())),
        ]);
        let action = |known: &[Plugin]| {
            rows(known, &offers, true)
                .into_iter()
                .find(|r| r.id == "app")
                .unwrap()
                .dependency
        };
        assert_eq!(action(std::slice::from_ref(&engine)), "engine");
        assert!(action(&[]).is_empty());
        assert!(
            action(&[Plugin {
                enabled: false,
                ..engine
            }])
            .is_empty()
        );
    }
    #[test]
    fn offline_packages_do_not_offer_rollback() {
        let mut latest = Manifest {
            id: "demo".into(),
            kind: Kind::JsCommand,
            version: "1.2.0".into(),
            ..Default::default()
        };
        let mut old = latest.clone();
        old.version = "1.1.0".into();
        assert!(upgrade(&old, &latest));
        assert!(!upgrade(&latest, &old));
        assert!(!upgrade(&latest, &latest));
        let p = Plugin {
            info: latest.clone(),
            dir: Default::default(),
            enabled: true,
            problem: String::new(),
        };
        let offers = Offers::from([("demo".into(), (old.clone(), PathBuf::new()))]);
        assert!(!rows(&[p], &offers, false)[0].repair);
        latest.signature = Some("signed".into());
        old.version = latest.version.clone();
        assert!(!upgrade(&latest, &old));
    }
    #[test]
    #[ignore = "uses a disposable profile and the live plugin marketplace"]
    fn live_upgrade() {
        let root = std::path::PathBuf::from(std::env::var_os("SIDEB_UPGRADE_FIXTURE").unwrap());
        assert!(root.join("isolated-test").is_file());
        let s = Store::at(root.join("Plugins"), root.join("App/sideb.catalog.json"));
        let offline = Offers::new();
        market::refresh(&s).unwrap();
        let listings = market::cached();
        for name in [
            "iris",
            "track-inspector",
            "local-karaoke",
            "lines-json",
            "find-artist",
        ] {
            assert!(!listings.contains_key(name));
        }
        for key in [
            "lyrics",
            "translation",
            "javascript",
            "cloudmusic",
            "converter",
            "effects",
            "lrclib",
            "aggregate-lyrics",
            "ncm",
        ] {
            let (m, _) = &listings[key];
            if !s.list().iter().any(|p| &p.info == m) {
                let status =
                    change(&s, "download", key, "", None).unwrap_or_else(|e| panic!("{key} {e}"));
                println!("{key} {status}");
            } else {
                println!("{key} matches");
            }
            let all = s.list();
            let p = all.iter().find(|p| p.info.id == key).unwrap();
            assert_eq!(&p.info, m);
            assert!(p.active(), "{}", p.problem);
            assert!(
                !rows(&all, &offline, false)
                    .iter()
                    .find(|r| r.id == key)
                    .unwrap()
                    .repair
            );
            assert!(change(&s, "get", key, "", None).is_err());
        }
    }
}
