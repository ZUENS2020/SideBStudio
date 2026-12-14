//! The library, player and settings are built into Side B. Discovery reads
//! manifests only, and installs from files always start disabled.
use super::*;
use plugins::{Manifest, Plugin, Store};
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
fn offers(store: &Store) -> Offers {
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
fn group(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "decoder" => ("音频", "vol"),
        "lyrics" | "sidecar" | "js-lyrics" => ("歌词", "lyrics"),
        "js-provider" => ("在线歌词", "lyrics"),
        "translation" => ("翻译", "translate"),
        "effects" => ("音效", "vol"),
        "js-ui" => ("界面", "grid"),
        "javascript" | "scripts" | "js-command" => ("脚本", "plugin"),
        _ => ("插件", "plugin"),
    }
}
fn rows(known: &[Plugin], offers: &Offers) -> Vec<Addon> {
    let mut ids = offers
        .keys()
        .chain(known.iter().map(|p| &p.info.id))
        .collect::<Vec<_>>();
    ids.sort();
    ids.dedup();
    let order = [
        "lyrics",
        "translation",
        "cloudmusic",
        "lrclib",
        "ncm",
        "converter",
        "javascript",
        "track-inspector",
        "scripts",
        "effects",
    ];
    ids.sort_by_key(|id| order.iter().position(|k| k == id).unwrap_or(99));
    ids.into_iter()
        .map(|id| {
            let local = known.iter().find(|p| &p.info.id == id);
            let offer = offers.get(id).map(|(m, _)| m);
            let broken = local.is_some_and(|p| p.info.kind.is_empty());
            let m = local
                .map(|p| &p.info)
                .filter(|_| !broken)
                .or(offer)
                .or_else(|| local.map(|p| &p.info))
                .unwrap();
            let (kind, icon) = group(&m.kind);
            let enabled = local.is_some_and(|p| p.enabled);
            let active = local.is_some_and(Plugin::active);
            let problem = local.map(|p| p.problem.as_str()).unwrap_or("");
            let info = if broken && offer.is_some() {
                "已安装的版本与播放器不匹配，可重新安装。".to_owned()
            } else if !problem.is_empty() {
                problem
                    .replace("javascript", "JavaScript 引擎")
                    .replace("lyrics", "本地歌词")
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
            Addon {
                id: id.as_str().into(),
                name: m.name.as_str().into(),
                summary: info.into(),
                icon: icon.into(),
                detail: format!("{kind} · {} · {badge}", m.version).into(),
                active,
                installed: local.is_some(),
                enabled,
                repair: broken && offer.is_some(),
                network: local.is_some_and(|p| !p.info.domains.is_empty()),
                bad: !problem.is_empty(),
            }
        })
        .collect()
}
fn change(
    store: &Store,
    op: &str,
    id: &str,
    host: &str,
    files: Option<Vec<PathBuf>>,
) -> media::Result<String> {
    match op {
        "browse" => (),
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
        "get" => {
            let catalog = offers(store);
            let (meta, path) = catalog.get(id).ok_or("未找到插件包，请从文件安装")?;
            // Only allow explicit activation of the item shown. Dependencies
            // are separate user choices. No network permission is implied.
            if let Some(dep) = meta
                .requires
                .iter()
                .find(|dep| !has_kind(&store.list(), dep))
            {
                return Err(format!("请先启用{}", dependency(dep)).into());
            }
            let installed = store.install(path)?;
            if installed.id != id {
                return Err("安装期间插件已发生改变，请重试".into());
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
fn dependency(kind: &str) -> &str {
    match kind {
        "javascript" => " JavaScript 引擎",
        "lyrics" => "本地歌词或其他歌词来源",
        other => other,
    }
}
fn has_kind(all: &[Plugin], kind: &str) -> bool {
    all.iter().any(|p| {
        p.active()
            && (p.info.kind == kind
                || (kind == "lyrics"
                    && matches!(p.info.kind.as_str(), "js-lyrics" | "js-provider")))
    })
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
                allowed: granted.contains(host),
            })
            .collect::<Vec<_>>();
        u.set_domains(ModelRc::new(VecModel::from(items)));
        u.set_permission_title(format!("{} · 联网权限", p.info.name).into());
        u.set_permission_text(if p.info.kind=="js-provider"{
            "允许后，缺少本地时间轴时会自动向所选域名发送曲名、歌手、专辑和时长。不会发送音频文件或本地路径。"
        }else{"允许后，手动运行脚本时可向所选域名发送歌曲信息。每次运行最多一次 HTTPS 请求。"}.into());
        u.set_inspector(id.into())
    } else {
        u.set_inspector("".into())
    }
}
fn signature(all: &[Plugin], audio: bool) -> Vec<(String, String)> {
    all.iter()
        .filter(|p| {
            p.active()
                && if audio {
                    p.info.kind == "decoder"
                } else {
                    matches!(
                        p.info.kind.as_str(),
                        "lyrics"
                            | "translation"
                            | "sidecar"
                            | "js-lyrics"
                            | "js-provider"
                            | "javascript"
                    )
                }
        })
        .map(|p| (p.info.id.clone(), p.info.version.clone()))
        .collect()
}
pub fn refresh_features(u: &Studio) {
    crate::hooks::configure(u);
    u.set_can_read(side_b::lyrics::enabled());
    u.set_can_script(!scripts::available().is_empty());
    u.set_can_effect(plugins::by_kind("effects").is_some());
}
pub fn manage(u: &Studio, op: String, id: String, host: String, paths: Option<Vec<PathBuf>>) {
    if u.get_installing() {
        return;
    }
    if op == "access" {
        access(u, &id, &plugins::current());
        return;
    }
    u.set_installing(true);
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
        let catalog = offers(&store);
        let audio = signature(&before, true) != signature(&all, true);
        let lyrics = signature(&before, false) != signature(&all, false)
            || matches!(op.as_str(), "grant" | "revoke" | "install");
        let _ = weak.upgrade_in_event_loop(move |u| {
            u.set_installing(false);
            u.set_addons(ModelRc::new(VecModel::from(rows(&all, &catalog))));
            if !u.get_inspector().is_empty() {
                access(&u, &u.get_inspector(), &all);
            }
            refresh_features(&u);
            APP.with_borrow_mut(|a| {
                if !msg.is_empty() {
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
                a.d.error = msg;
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
    let w = u.as_weak();
    u.on_manage(move |op, id, host| {
        if let Some(u) = w.upgrade() {
            manage(&u, op.into(), id.into(), host.into(), None)
        }
    });
}
