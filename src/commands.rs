//! Contextual actions shared by the more buttons and secondary clicks.
//! Unsupported operations are omitted before laying out the menu.
use super::*;

pub(super) fn show(u: &Studio, a: &mut App, track: bool, index: i32) {
    let d = &mut a.d;
    let mut items = Vec::new();
    let mut add = |key: &str, label: &str, icon: &str, split: bool| {
        items.push(MenuEntry {
            key: key.into(),
            label: label.into(),
            icon: icon.into(),
            split,
        })
    };
    let custom = !LISTS.contains(&d.kind.as_str());
    let ordinary = d.s.lists.contains_key(&d.kind) && custom;
    if track {
        if d.view.get(index as usize).is_none() {
            return;
        }
        d.focus = index as usize;
        add("insert", "下一首播放", "next", false);
        add("add", "添加到播放队列", "queue", false);
        add("save", "添加到播放列表…", "list", true);
        add("copy-song", "复制到音乐文件夹…", "folder", false);
        if !u.get_wall_active() {
            add("pick", "选择多首歌曲", "check", false);
        }
        if !a.files.marked.is_empty() && u.get_widgets_selection() {
            add("selection", "所选歌曲扩展…", "plugin", true);
        }
        if u.get_widgets_track() {
            add("widget", "歌曲扩展…", "plugin", true);
        }
        if ordinary && d.query.is_empty() {
            if d.focus > 0 {
                add("up", "上移", "up", true);
            }
            if d.focus + 1 < d.view.len() {
                add("down", "下移", "down", d.focus == 0);
            }
            add("remove", "从播放列表移除", "minus", true);
        } else if d.kind == "播放队列"
            && d.query.is_empty()
            && !(d.current().is_some() && d.focus == d.s.cursor)
        {
            add("unqueue", "从队列移除", "minus", true);
        }
    } else {
        if u.get_widgets_album() && u.get_page() == 11 {
            add("album-tools", "专辑扩展…", "plugin", true);
        }
        if u.get_widgets_playlist() && ordinary {
            add("playlist-tools", "列表扩展…", "plugin", true);
        }
        if matches!(u.get_page(), 1 | 11) && !d.view.is_empty() {
            add("pick", "选择多首歌曲", "check", false);
            add("mark-all", "全选", "grid", false);
        }
        if !d.view.is_empty() {
            add("batch", "全部添加到播放列表…", "list", true);
        }
        if !d.query.trim().is_empty() {
            add("smart", "保存为智能播放列表…", "star", false);
        }
        if custom {
            add("rename", "重命名播放列表…", "edit", false);
        }
        add("import", "导入播放列表…", "down", true);
        if !d.view.is_empty() {
            add("export", "导出播放列表…", "up", false);
        }
        add("folders", "管理音乐文件夹…", "folder", true);
        add("scan", "重新扫描", "repeat", false);
        if custom {
            add("delete", "删除播放列表…", "minus", true);
        }
    }
    let subject = if track && actions::all().iter().any(|e| e.at("track")) {
        d.preview().and_then(|i| hooks::Subject::song(d, i))
    } else {
        None
    };
    actions::menu_subject(subject);
    actions::append(u, if track { "track" } else { "library" }, &mut items);
    u.set_command_items(ModelRc::new(VecModel::from(items)));
    u.set_menu_title(if track {
        d.preview()
            .map(|i| d.tracks[i].title.as_str())
            .unwrap_or("")
            .into()
    } else {
        u.get_heading()
    });
    u.set_menu_cursor(-1);
    u.set_drawer(true);
}

pub(super) fn editor(u: &Studio, a: &mut App, op: &str) {
    let ids = match op {
        "marked" => {
            a.d.view
                .iter()
                .copied()
                .filter(|i| a.files.marked.contains(i))
                .collect()
        }
        "save" => a.d.preview().into_iter().collect(),
        "batch" => a.d.view.clone(),
        _ => Vec::new(),
    };
    choose(u, a, op, ids);
}

pub(super) fn choose(u: &Studio, a: &mut App, op: &str, ids: Vec<usize>) {
    if ids.iter().any(|&id| side_b::catalog::online(id)) {
        a.d.error = "请在音乐来源内选择目标歌单".into();
        return;
    }
    // The view, queue and index order can all change while the picker is open.
    a.playlist_paths = ids
        .iter()
        .filter_map(|&i| a.d.tracks.get(i).map(|t| t.path.clone()))
        .collect();
    let label = if ids.len() == 1 {
        a.d.tracks
            .get(ids[0])
            .map(|t| t.title.clone())
            .unwrap_or_default()
    } else {
        format!("已选择 {} 首歌曲", ids.len())
    };
    u.set_playlist_source(label.into());
    u.set_drawer(false);
    u.set_editor(op.into());
    u.set_form_error("".into());
    u.set_target(if op == "rename" {
        a.d.kind.as_str().into()
    } else {
        "".into()
    });
    let lists =
        a.d.s
            .lists
            .keys()
            .filter(|k| *k != FAV && !(op == "batch" && **k == a.d.kind))
            .map(slint::SharedString::from)
            .collect::<Vec<_>>();
    u.set_editable_lists(ModelRc::new(VecModel::from(lists)));
    u.set_create(true);
}

pub(super) fn submit(u: &Studio, a: &mut App) {
    let op = u.get_editor();
    let raw = u.get_target();
    let name = raw.trim();
    let result = apply(a, op.as_str(), name);
    match result {
        Err(e) => u.set_form_error(e.into()),
        Ok(()) => {
            if op == "create" {
                u.set_page(1);
                u.set_query("".into());
                a.shelf.chunk = 0;
            }
            u.set_create(false);
            u.set_form_error("".into());
        }
    }
}

fn apply(a: &mut App, op: &str, name: &str) -> Result<(), String> {
    let d = &mut a.d;
    if op == "delete" {
        d.arrange("delete", "").map_err(|e| e.to_string())?;
        a.shelf.chunk = 0;
        a.files.clear_selection();
        return Ok(());
    }
    if name.is_empty() {
        return Err("请输入播放列表名称".into());
    }
    if LISTS.contains(&name) {
        return Err("此名称由资料库使用，请换一个名称".into());
    }
    if d.s.rules.contains_key(name) {
        return Err("已有同名智能播放列表".into());
    }
    if matches!(op, "create" | "rename" | "smart") && d.s.lists.contains_key(name) {
        return Err("已有同名播放列表".into());
    }
    match op {
        "create" => {
            d.s.lists.insert(name.to_owned(), Vec::new());
            d.query.clear();
            d.select(name);
            a.files.clear_selection();
        }
        "save" | "marked" | "batch" => {
            let index: std::collections::HashMap<_, _> = d
                .tracks
                .iter()
                .enumerate()
                .map(|(i, t)| (t.path.as_str(), i))
                .collect();
            let ids = a
                .playlist_paths
                .iter()
                .map(|p| index.get(p.as_str()).copied())
                .collect::<Option<Vec<_>>>()
                .ok_or("曲库已更改，请重新选择歌曲")?;
            if ids.is_empty() {
                return Err("请先选择歌曲".into());
            }
            let list = d.s.lists.entry(name.into()).or_default();
            let mut seen = list
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>();
            let before = list.len();
            list.extend(ids.into_iter().filter(|i| seen.insert(*i)));
            let added = list.len() - before;
            a.playlist_paths.clear();
            if op == "marked" {
                a.files.clear_selection();
            }
            d.error = if added == 0 {
                format!("歌曲已在「{name}」中")
            } else {
                format!("已添加 {added} 首歌曲到「{name}」")
            };
        }
        "rename" | "smart" => d.arrange(op, name).map_err(|e| e.to_string())?,
        _ => return Err("请重新选择操作".into()),
    }
    d.s.playlists_collapsed = false;
    d.save();
    Ok(())
}
