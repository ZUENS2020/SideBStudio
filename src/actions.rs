//! One set of command identities for hotkeys, menus and native extension buttons.
//! Never evaluate plugin text as host dispatch keys.
use super::*;
use plugins::{Plugin, composition::CommandSpec};
use std::rc::Rc;

pub const CORE: &[(&str, &str)] = &[
    ("toggle", "播放 / 暂停"),
    ("previous", "上一首"),
    ("next", "下一首"),
    ("volume-up", "增大音量"),
    ("volume-down", "减小音量"),
    ("mini", "切换小窗"),
    ("like-now", "喜欢歌曲"),
    ("lyrics", "显示 / 隐藏歌词"),
    ("translation", "切换译文"),
];

#[derive(Clone, PartialEq)]
pub struct Entry {
    pub key: String,
    pub name: String,
    pub spec: CommandSpec,
    widget: Option<(String, String)>,
}

thread_local! {
    static MENU:RefCell<Option<hooks::Subject>>=const {RefCell::new(None)};
    static ENTRIES:RefCell<Rc<Vec<Entry>>>=RefCell::new(Rc::new(Vec::new()));
}

pub fn command_key(plugin: &str, command: &str) -> String {
    format!("cmd:{plugin}.{command}")
}
pub fn all() -> Rc<Vec<Entry>> {
    ENTRIES.with_borrow(Clone::clone)
}

pub fn configure(u: &Studio, plugins: &[Plugin]) {
    let mut entries = vec![];
    for p in plugins {
        for c in &p.info.commands {
            let widget = c
                .action
                .strip_prefix("widget:")
                .and_then(|id| p.info.placements.iter().find(|m| m.id == id))
                .map(|m| (m.target.clone(), format!("{}.{}", p.info.id, m.id)));
            entries.push(Entry {
                key: command_key(&p.info.id, &c.id),
                name: format!("{} · {}", p.info.name, c.title),
                spec: c.clone(),
                widget,
            });
        }
    }
    if ENTRIES.with_borrow(|v| **v == entries) {
        return;
    }
    let surface = |name: &str| entries.iter().any(|e| e.at(name));
    u.set_mini_commands(surface("mini"));
    u.set_player_commands(surface("player"));
    u.set_queue_commands(surface("queue"));
    u.set_line_commands(surface("lyrics"));
    menu_subject(None);
    u.set_drawer(false);
    u.set_recording(-1);
    ENTRIES.set(Rc::new(entries));
    u.invoke_refresh_keys();
}

impl Entry {
    pub fn at(&self, name: &str) -> bool {
        self.spec.surfaces.iter().any(|s| s == name)
    }
    fn allowed(&self, u: &Studio, targeted: bool) -> bool {
        match self.spec.when.as_str() {
            "" => true,
            "playing" => u.get_playing(),
            "paused" => !u.get_playing(),
            "track" => targeted || !u.get_actual().is_empty(),
            "selection" => u.get_marks() > 0,
            _ => false,
        }
    }
}

pub fn symbol(key: &str) -> &'static str {
    let entries;
    let action = if key.starts_with("cmd:") {
        entries = all();
        entries
            .iter()
            .find(|e| e.key == key)
            .map_or("", |e| e.spec.action.as_str())
    } else {
        key
    };
    match action {
        "toggle" => "toggle",
        "next" => "next",
        "previous" => "prev",
        "queue" => "queue",
        "like-now" | "favorites" => "heart",
        "mode" => "repeat",
        "mute" => "mute",
        "stop" => "stop",
        "full" => "expand",
        "translation" => "translate",
        "volume-up" | "volume-down" => "vol",
        "artists" => "artist",
        "songs" => "music",
        "albums" => "album",
        "recent" | "history" => "time",
        "listen" | "lyrics" => "lyrics",
        "settings" => "settings",
        "mini" => "mini",
        "plugins" => "plugin",
        "home" => "home",
        _ => "plugin",
    }
}

pub fn append(u: &Studio, location: &str, items: &mut Vec<MenuEntry>) {
    let initial = items.len();
    for entry in all()
        .iter()
        .filter(|e| e.at(location) && e.allowed(u, matches!(location, "track" | "lyrics")))
    {
        items.push(MenuEntry {
            key: entry.key.as_str().into(),
            label: entry.spec.title.as_str().into(),
            icon: match symbol(&entry.spec.action) {
                "toggle" if u.get_playing() => "pause",
                "toggle" => "play",
                icon => icon,
            }
            .into(),
            split: items.len() == initial,
        });
    }
}

pub fn menu_subject(subject: Option<hooks::Subject>) {
    MENU.set(subject)
}
pub fn from_menu(u: &Studio, key: &str) -> bool {
    let bound = MENU.take();
    if !key.starts_with("cmd:") {
        return false;
    }
    execute(u, key, bound);
    true
}
pub fn activate(u: &Studio, index: i32, id: i32) {
    let command = u.get_double_command();
    if command.is_empty()
        || u.get_marks() > 0
        || !all()
            .iter()
            .any(|c| c.key == command.as_str() && c.at("double-click"))
    {
        return;
    }
    let target = APP.with_borrow(|a| {
        let current = *a.d.view.get(index as usize)?;
        if current != id as usize {
            return None;
        }
        hooks::Subject::song(&a.d, current)
    });
    if let Some(target) = target {
        execute(u, &command, Some(target));
    }
}
pub fn verse(u: &Studio, line: usize) {
    let target = APP.with_borrow(|a| hooks::Subject::verse(&a.d, line));
    if target.is_none() || !u.get_line_commands() {
        return;
    }
    menu_subject(target);
    show_menu(u, "lyrics")
}
pub fn menu(u: &Studio, location: &str) {
    menu_subject(None);
    show_menu(u, location)
}
fn show_menu(u: &Studio, location: &str) {
    let mut items = vec![];
    append(u, location, &mut items);
    if items.len() == 1 && location != "lyrics" {
        run(u, &items[0].key);
        return;
    }
    if items.is_empty() {
        u.set_status("当前没有可用的扩展命令".into());
        return;
    }
    u.set_command_items(ModelRc::new(VecModel::from(items)));
    u.set_menu_cursor(-1);
    u.set_menu_title(
        match location {
            "queue" => "播放队列",
            "lyrics" => "歌词行操作",
            _ => "扩展命令",
        }
        .into(),
    );
    u.set_drawer(true);
}

pub fn run(u: &Studio, key: &str) {
    execute(u, key, None)
}
fn execute(u: &Studio, key: &str, bound: Option<hooks::Subject>) {
    if key.starts_with("cmd:") {
        let entries = all();
        let Some(entry) = entries
            .iter()
            .find(|e| e.key == key && e.allowed(u, bound.is_some()))
        else {
            u.set_status("命令已停用或当前条件不满足".into());
            return;
        };
        if let Some((target, key)) = &entry.widget {
            if u.get_page() == 4 {
                dispatch(u, "restore", 0)
            }
            let bound = bound.or_else(|| {
                (target == "track")
                    .then(|| {
                        APP.with_borrow(|a| {
                            a.d.current_or_preview()
                                .and_then(|i| hooks::Subject::song(&a.d, i))
                        })
                    })
                    .flatten()
            });
            hooks::select_bound(u, target, key, bound);
        } else {
            native(u, &entry.spec.action)
        }
    } else {
        native(u, key)
    }
}

fn native(u: &Studio, key: &str) {
    match key {
        "toggle" | "mode" | "mute" | "like-now" | "translation" => dispatch(u, key, 0),
        "previous" | "next" => dispatch(u, "next", if key == "next" { 1 } else { -1 }),
        "volume-up" | "volume-down" => dispatch(
            u,
            "volume",
            ((u.get_volume() * 100.).round() as i32 + if key == "volume-up" { 5 } else { -5 })
                .clamp(0, 100),
        ),
        "mini" => {
            if u.get_page() == 4 {
                dispatch(u, "restore", 0)
            } else {
                dispatch(u, "page", 4)
            }
        }
        "lyrics" => {
            if u.get_page() == 4 {
                dispatch(u, "restore", 0)
            }
            if u.get_page() != 2 {
                dispatch(u, "listen", 0);
                u.set_show_words(true);
            } else if u.get_panel() {
                u.set_panel(false);
                u.set_show_words(true);
            } else {
                u.set_show_words(!u.get_show_words());
            }
        }
        "stop" => {
            if u.get_playing() {
                dispatch(u, "toggle", 0)
            }
            if APP.with_borrow(|a| a.d.current().is_some()) {
                dispatch(u, "seek", 0)
            }
        }
        "listen" | "queue" | "full" => {
            if u.get_page() == 4 {
                dispatch(u, "restore", 0)
            }
            if key == "queue" {
                dispatch(u, "panel", 0)
            } else {
                if key == "listen" || u.get_page() != 2 {
                    dispatch(u, "listen", 0)
                }
                if key == "full" {
                    dispatch(u, "full", 0)
                }
            }
        }
        page => {
            let target = match page {
                "home" => ("nav", 7),
                "recent" => ("nav", 0),
                "history" => ("nav", 5),
                "eq" => ("page", 3),
                "display" => ("page", 14),
                "playback" => ("page", 8),
                "artists" => ("nav", 1),
                "albums" => ("nav", 2),
                "songs" => ("nav", 3),
                "favorites" => ("nav", 4),
                "settings" => ("page", 16),
                "plugins" => ("page", 15),
                _ => return,
            };
            if u.get_page() == 4 {
                dispatch(u, "restore", 0)
            }
            if u.get_page() == 2 {
                dispatch(u, "listen", 0)
            }
            dispatch(u, target.0, target.1);
        }
    }
}
