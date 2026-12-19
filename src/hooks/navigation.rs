//! Compile once per plugin generation. Route identities never depend on translated labels.
use super::*;
const LABELS: [&str; 10] = [
    "最近添加",
    "艺人",
    "专辑",
    "全部歌曲",
    "喜欢的歌曲",
    "最近播放",
    "常听歌曲",
    "主页",
    "",
    "歌词缓存",
];
const ICONS: [&str; 10] = [
    "time", "artist", "album", "music", "heart", "list", "star", "grid", "", "lyrics",
];
pub(super) fn apply(u: &Studio, extensions: &[Plugin]) {
    let selected = extensions
        .iter()
        .find_map(|p| Some((p, p.info.appearance.as_ref()?.navigation.as_deref()?)));
    let rank = |key: &str, default: i32| {
        selected.map_or(default, |(_, nav)| {
            nav.order
                .iter()
                .position(|k| k == key)
                .map_or(-1, |i| i as i32)
        })
    };
    u.set_online_rank(rank("online", 0));
    u.set_library_rank(rank("library", 1));
    u.set_folders_rank(rank("folders", 2));
    u.set_lists_rank(rank("lists", 3));
    u.set_extensions_rank(rank("extensions", 4));
    u.set_nav_custom(selected.is_some());
    u.set_nav_home(selected.is_none());
    u.set_home_label("主页".into());
    u.set_home_icon("grid".into());
    let Some((plugin, nav)) = selected else {
        u.set_nav_rows(Default::default());
        return;
    };
    let mut rows = Vec::with_capacity(nav.items.len());
    for item in &nav.items {
        let mut row = ui::NavigationRow {
            route: -1,
            title: item.title.as_str().into(),
            icon: item.icon.as_str().into(),
            ..Default::default()
        };
        if let Some(i) = layout::NAV_KEYS.iter().position(|&k| k == item.key) {
            row.route = i as i32;
            if item.title.is_empty() {
                row.title = LABELS[i].into()
            }
            if item.icon.is_empty() {
                row.icon = ICONS[i].into()
            }
            if i == 7 {
                u.set_nav_home(true);
                u.set_home_label(row.title);
                u.set_home_icon(row.icon);
                continue;
            }
        } else if let Some(id) = item.key.strip_prefix("widget:") {
            let Some(p) = plugin
                .info
                .placements
                .iter()
                .find(|p| p.target == "sidebar" && p.id == id)
            else {
                continue;
            };
            row.route = -2;
            row.widget = format!("{}.{}", plugin.info.id, id).into();
            if item.title.is_empty() {
                row.title = p.title.as_str().into()
            }
            if item.icon.is_empty() {
                row.icon = "plugin".into()
            }
        }
        rows.push(row)
    }
    u.set_nav_rows(ModelRc::new(VecModel::from(rows)));
}
