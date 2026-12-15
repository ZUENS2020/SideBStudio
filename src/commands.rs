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
        add("pick", "选择多首歌曲", "check", false);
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

pub(super) fn editor(u: &Studio, a: &App, op: &str) {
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
        "save" => {
            if d.preview().is_none() {
                return Err("请先选择歌曲".into());
            }
            d.edit(name, false)
        }
        "marked" => {
            let mut selected = d
                .view
                .iter()
                .filter(|v| a.files.marked.contains(v))
                .copied()
                .peekable();
            if selected.peek().is_none() {
                return Err("请先选择歌曲".into());
            }
            let list = d.s.lists.entry(name.into()).or_default();
            let mut seen = list
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>();
            list.extend(selected.filter(|id| seen.insert(*id)));
            a.files.clear_selection();
        }
        "rename" | "batch" | "smart" => d.arrange(op, name).map_err(|e| e.to_string())?,
        _ => return Err("请重新选择操作".into()),
    }
    d.s.playlists_collapsed = false;
    d.save();
    Ok(())
}
