//! Extension points are additive. The native window always owns navigation,
//! hit-testing and actions. Events can update a badge, but never initiate
//! playback, navigation, requests, or redraws on every audio tick.
use super::*;
mod navigation;
mod pages;
use plugins::{
    Plugin,
    layout::{self, Block},
};
use serde::Deserialize;
use serde_json::{Value, json};
use side_b::plugins::Kind;
use std::{
    collections::BTreeMap,
    sync::mpsc::{self, SyncSender},
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Presentation {
    page: bool,
    title: String,
    summary: String,
    badge: String,
    state: Value,
    reactive: bool,
    blocks: Vec<Block>,
    rows: Vec<Detail>,
    actions: Vec<Choice>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Detail {
    label: String,
    value: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    label: String,
    kind: String,
    #[serde(default)]
    value: String,
}
impl Presentation {
    fn valid(&self) -> bool {
        let short =
            |s: &str, len: usize| s.chars().count() <= len && !s.chars().any(char::is_control);
        short(&self.title, 72)
            && short(&self.summary, 280)
            && short(&self.badge, 12)
            && layout::valid(&self.blocks, None)
            && (self.state.is_null()
                || serde_json::to_vec(&self.state).is_ok_and(|v| v.len() <= 2048))
            && self.rows.len() <= 48
            && self
                .rows
                .iter()
                .all(|r| short(&r.label, 20) && short(&r.value, 144))
            && self.actions.len() <= 12
            && self.actions.iter().all(|a| {
                !a.label.trim().is_empty()
                    && short(&a.label, 14)
                    && short(&a.value, 192)
                    && match a.kind.as_str() {
                        "search" | "source-list" => !a.value.is_empty(),
                        "toggle" | "listen" | "queue" | "close" | "next" | "previous" | "mode"
                        | "mute" | "like-now" | "mini" | "full" => a.value.is_empty(),
                        "navigate" => matches!(
                            a.value.as_str(),
                            "songs"
                                | "albums"
                                | "artists"
                                | "home"
                                | "plugins"
                                | "settings"
                                | "eq"
                                | "display"
                                | "playback"
                                | "favorites"
                                | "recent"
                        ),
                        _ => false,
                    }
            })
    }
}
#[derive(Default)]
struct History {
    initialized: bool,
    track: Option<usize>,
    playing: bool,
    page: i32,
    cursor: usize,
    count: usize,
    lyrics: u64,
}
struct Job {
    plugin: Plugin,
    input: Value,
    key: String,
    ticket: u64,
}
struct Hub {
    mounted: pages::Mounted,
    extensions: Vec<Plugin>,
    send: std::cell::LazyCell<SyncSender<Job>, Box<dyn FnOnce() -> SyncSender<Job>>>,
    last: History,
    badges: BTreeMap<String, String>,
    ticket: u64,
    actions: Vec<Choice>,
    state: Value,
    reactive: bool,
    generation: u64,
}
thread_local! {
    static INLINE_LYRICS:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static SLOT_LYRICS:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static PANEL_LYRICS:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static READY:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static HUB:RefCell<Option<Hub>>=const{RefCell::new(None)};
    static GENERATION:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};
}
fn context(u: &Studio, d: &Deck, event: &str, selected: bool) -> Value {
    let index = if selected {
        d.preview()
    } else {
        d.current_or_preview()
    };
    let track = index.and_then(|i| {
        d.tracks.get(i).map(|t| {
            json!({
                "title":t.title,"artist":t.artist,"album":t.album,"seconds":t.seconds,
                "plays":d.s.counts.get(&i).copied().unwrap_or(0),
                "favorite":d.favorite(i)
            })
        })
    });
    json!({"api":2,"event":event,"page":u.get_page(),"track":track,
       "playback":{"playing":d.playing(),"position":d.playback_time(),"volume":d.s.volume,"speed":d.speed()},
       "queue":{"count":d.s.queue.len(),"index":d.s.cursor},
       "library":{"tracks":d.tracks.len(),"playlists":d.s.lists.len()+d.s.rules.len()},
       "lyrics":{"count":d.sheet.cues.len(),"timed":!d.sheet.cues.is_empty()&&!d.sheet.plain,"bilingual":d.sheet.bilingual()}
    })
}
fn invoke(worker: &Plugin, plugin: &Plugin, input: &Value) -> media::Result<Presentation> {
    // The worker's "ui" route never accepts HTTP requests, including if a
    // script happens to contain a command-provider response.
    let data = json!({"source":plugin.script_text()?,"input":input});
    let raw = worker.request(
        &["ui"],
        serde_json::to_vec(&data)?,
        8192,
        Duration::from_secs(2),
    )?;
    let out: Presentation = serde_json::from_slice(&raw)?;
    if !out.valid() {
        return Err("界面扩展返回了不支持的字段".into());
    }
    Ok(out)
}
fn entries(h: &Hub, target: &str) -> Vec<Widget> {
    let mut list = vec![];
    for p in &h.extensions {
        for m in p.info.placements.iter().filter(|m| m.target == target) {
            list.push(Widget {
                key: format!("{}.{}", p.info.id, m.id).into(),
                title: m.title.as_str().into(),
                badge: h
                    .badges
                    .get(&p.info.id)
                    .map(String::as_str)
                    .unwrap_or_default()
                    .into(),
            });
        }
    }
    list
}
fn publish(u: &Studio, h: &Hub) {
    u.set_home_tools(ModelRc::new(VecModel::from(entries(h, "home"))));
    u.set_widgets_side(ModelRc::new(VecModel::from(entries(h, "sidebar"))));
}

fn set_placements(u: &Studio, extensions: &[Plugin]) {
    let has = |target: &str| {
        extensions
            .iter()
            .any(|p| p.info.placements.iter().any(|entry| entry.target == target))
    };
    u.set_widgets_player(has("player"));
    u.set_widgets_track(has("track"));
    u.set_widgets_selection(has("selection"));
    u.set_widgets_playlist(has("playlist"));
    u.set_widgets_album(has("album"));
    u.set_widgets_cache(has("cache"));
    u.set_widgets_settings(has("settings"));
}
fn blocks(items: Vec<Block>) -> (ModelRc<UiBlock>, i32) {
    let lines = items
        .iter()
        .map(|b| i32::from(b.row) + 1)
        .max()
        .unwrap_or_default();
    if lines == 0 {
        return (ModelRc::default(), 0);
    }
    let model = items
        .into_iter()
        .map(|b| UiBlock {
            col: b.col.into(),
            line: b.row.into(),
            span: b.span.into(),
            kind: b.kind.into(),
            label: b.label.into(),
            value: b.value.into(),
            bind: b.bind.into(),
            action: b.action.into(),
            options: if b.options.is_empty() {
                ModelRc::default()
            } else {
                ModelRc::new(VecModel::from(
                    b.options
                        .into_iter()
                        .map(slint::SharedString::from)
                        .collect::<Vec<_>>(),
                ))
            },
        })
        .collect::<Vec<_>>();
    (ModelRc::new(VecModel::from(model)), lines)
}
pub fn live_metadata(u: &Studio, d: &Deck) {
    let track = d.current_or_preview().and_then(|i| d.tracks.get(i));
    let artist = track.map(|t| t.artist.as_str()).unwrap_or_default();
    let album = track.map(|t| t.album.as_str()).unwrap_or_default();
    if u.get_live_artist() != artist {
        u.set_live_artist(artist.into());
    }
    if u.get_live_album() != album {
        u.set_live_album(album.into());
    }
}
pub fn needs_line() -> bool {
    SLOT_LYRICS.get() || PANEL_LYRICS.get() || INLINE_LYRICS.get()
}
fn uses_line(b: &Block) -> bool {
    matches!(b.bind.as_str(), "lyric" | "translation")
}
fn clear_panel(u: &Studio) {
    PANEL_LYRICS.set(false);
    u.set_widget_page(false);
    u.set_widget_lines(0);
    u.set_widget_blocks(ModelRc::default());
    u.set_widget_rows(ModelRc::default());
    u.set_widget_actions(ModelRc::default());
    u.set_widget_choices(ModelRc::default());
    u.set_widget_title("".into());
    u.set_widget_summary("".into());
}
fn apply_style(u: &Studio, skin: &plugins::Appearance) {
    use slint::Global;
    let theme = ui::Skin::get(u);
    let mut style = skin.style.as_deref().cloned().unwrap_or_default();
    theme.set_plugin_gap(style.gap.unwrap_or(10) as f32);
    theme.set_plugin_radius(skin.radius.unwrap_or(15) as f32);
    theme.set_plugin_shadow(style.shadow.unwrap_or(32) as f32);
    theme.set_motion_ms(style.duration.unwrap_or(210).into());
    theme.set_motion(style.motion.as_deref().unwrap_or("slide").into());
    theme.set_material(style.material.as_deref().unwrap_or("glass").into());
    u.set_plugin_font(style.font.unwrap_or_default().into());
    SLOT_LYRICS.set(style.slots.values().flatten().any(uses_line));
    let (cover, lines) = blocks(style.slots.remove("cover").unwrap_or_default());
    u.set_cover_layout(cover);
    u.set_cover_lines(lines);
    let (lyrics, lines) = blocks(style.slots.remove("lyrics").unwrap_or_default());
    u.set_lyrics_layout(lyrics);
    u.set_lyric_lines(lines);
    u.set_dock_layout(blocks(style.slots.remove("dock").unwrap_or_default()).0);
}
pub fn configure(u: &Studio) {
    let extensions: Vec<_> = plugins::current()
        .iter()
        .filter(|p| {
            p.active()
                && (!p.info.placements.is_empty() || p.info.appearance.is_some())
                && matches!(p.info.kind, Kind::JsUi | Kind::Provider)
        })
        .cloned()
        .collect();
    if extensions.is_empty() && HUB.with_borrow(|s| s.is_none()) {
        return;
    }
    if HUB.with_borrow(|s| {
        s.as_ref().is_some_and(|h| {
            h.extensions.len() == extensions.len()
                && h.extensions
                    .iter()
                    .zip(&extensions)
                    .all(|(a, b)| a.info == b.info)
        })
    }) {
        return;
    }
    let generation = GENERATION.with(|g| {
        g.set(g.get() + 1);
        g.get()
    });
    let reopen = (u.get_widget_target(), u.get_widget_key());
    HUB.with_borrow_mut(|h| *h = None);
    clear_panel(u);
    pages::reset(u);
    u.set_widget_key("".into());
    u.set_home_tools(ModelRc::default());
    let skin = extensions
        .iter()
        .find_map(|p| p.info.appearance.clone())
        .unwrap_or_default();
    navigation::apply(u, &extensions);
    apply_style(u, &skin);
    let rgb = |v: u32| slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8);
    use slint::Global;
    ui::Skin::get(u).set_accent(rgb(skin.accent.unwrap_or(0xe52346)));
    u.set_skin_canvas(rgb(skin.canvas.unwrap_or(0xffffff)));
    u.set_skin_side(rgb(skin.sidebar.unwrap_or(0xf4f4f6)));
    u.set_skin_width(skin.sidebar_width.unwrap_or(0).into());
    u.set_skin_tile(skin.tile_width.unwrap_or(208).into());
    u.set_skin_radius(skin.radius.unwrap_or(14).into());
    u.set_skin_heading(skin.heading.unwrap_or_else(|| "为你精选".into()).into());
    u.set_widgets_side(ModelRc::default());
    set_placements(u, &extensions);
    if extensions.is_empty() {
        return;
    }
    let weak = u.as_weak();
    let start: Box<dyn FnOnce() -> SyncSender<Job>> = Box::new(move || {
        let (send, rx) = mpsc::sync_channel::<Job>(24);
        std::thread::spawn(move || {
            while let Ok(job) = rx.recv() {
                let current = plugins::current();
                if !current.iter().any(|p| {
                    p.active() && p.info.id == job.plugin.info.id && p.info == job.plugin.info
                }) {
                    continue;
                }
                let Some(worker) = job.plugin.info.javascript(&current) else {
                    continue;
                };
                let value =
                    invoke(worker, &job.plugin, &job.input).unwrap_or_else(|e| Presentation {
                        title: job.plugin.info.name.clone(),
                        summary: format!("无法显示此扩展 · {e}"),
                        ..Default::default()
                    });
                let id = job.plugin.info.id;
                if weak
                    .upgrade_in_event_loop(move |u| {
                        HUB.with_borrow_mut(|s| {
                            let Some(h) = s.as_mut().filter(|h| h.generation == generation) else {
                                return;
                            };
                            if job.key == "@page" {
                                h.mounted.accept(&u, job.ticket, value);
                                return;
                            }
                            if !value.badge.is_empty() && h.badges.get(&id) != Some(&value.badge) {
                                h.badges.insert(id, value.badge);
                                publish(&u, h)
                            }
                            if job.key.is_empty()
                                || u.get_widget_key() != job.key
                                || h.ticket != job.ticket
                            {
                                return;
                            }
                            u.set_widget_page(value.page);
                            PANEL_LYRICS.set(value.blocks.iter().any(uses_line));
                            let (model, lines) = blocks(value.blocks);
                            u.set_widget_lines(lines);
                            u.set_widget_blocks(model);
                            h.state = value.state;
                            h.reactive = value.reactive;
                            u.set_widget_title(value.title.into());
                            u.set_widget_summary(value.summary.into());
                            u.set_widget_rows(ModelRc::new(VecModel::from(
                                value
                                    .rows
                                    .into_iter()
                                    .map(|r| FieldValue {
                                        label: r.label.into(),
                                        value: r.value.into(),
                                    })
                                    .collect::<Vec<_>>(),
                            )));
                            u.set_widget_actions(ModelRc::new(VecModel::from(
                                value
                                    .actions
                                    .iter()
                                    .map(|a| slint::SharedString::from(a.label.as_str()))
                                    .collect::<Vec<_>>(),
                            )));
                            h.actions = value.actions;
                        })
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        send
    });
    let mut h = Hub {
        mounted: Default::default(),
        extensions,
        send: std::cell::LazyCell::new(start),
        last: Default::default(),
        badges: Default::default(),
        ticket: 0,
        actions: vec![],
        state: Value::Null,
        reactive: false,
        generation,
    };
    h.mounted.mount(u, &h.extensions);
    publish(u, &h);
    HUB.with_borrow_mut(|s| *s = Some(h));
    if !reopen.1.is_empty() {
        let weak = u.as_weak();
        Timer::single_shot(Duration::ZERO, move || {
            if GENERATION.get() == generation
                && let Some(u) = weak.upgrade()
                && u.get_widget_key().is_empty()
            {
                select(&u, &reopen.0, &reopen.1);
            }
        });
    }
}
pub fn notify(u: &Studio, d: &Deck, extra: Option<&'static str>) {
    HUB.with_borrow_mut(|state| {
        let Some(h) = state.as_mut() else { return };
        h.mounted.mount(u, &h.extensions);
        if !READY.get() {
            return;
        }
        let mut events = vec![];
        let old = &h.last;
        let track = d.current_or_preview();
        if !old.initialized {
            events.push("app.ready");
        }
        if track != old.track {
            events.push("track.changed")
        }
        if old.playing != d.playing() {
            events.push(if d.playing() {
                "playback.play"
            } else {
                "playback.pause"
            })
        }
        if old.page != u.get_page() {
            events.push("page.changed")
        }
        if old.cursor != d.s.cursor || old.count != d.s.queue.len() {
            events.push("queue.changed")
        }
        if d.revision != old.lyrics && !d.sheet.cues.is_empty() {
            events.push("lyrics.loaded")
        }
        if let Some(k) = extra {
            events.push(k)
        }
        h.last = History {
            initialized: true,
            track,
            playing: d.playing(),
            cursor: d.s.cursor,
            count: d.s.queue.len(),
            page: u.get_page(),
            lyrics: d.revision,
        };
        for event in events {
            for p in &h.extensions {
                if p.info.hooks.iter().any(|k| k == event) {
                    let mut input = context(u, d, event, false);
                    let mut key = String::new();
                    if h.reactive
                        && let Some((owner, id)) = u.get_widget_key().split_once('.')
                        && owner == p.info.id
                    {
                        input["event"] = json!("ui.refresh");
                        input["trigger"] = json!(event);
                        input["state"] = h.state.clone();
                        input["id"] = json!(id);
                        input["target"] = json!(u.get_widget_target().as_str());
                        key = u.get_widget_key().to_string();
                    }
                    let _ = h.send.try_send(Job {
                        plugin: p.clone(),
                        input,
                        key,
                        ticket: h.ticket,
                    });
                }
            }
        }
    })
}
fn select(u: &Studio, target: &str, key: &str) {
    HUB.with_borrow_mut(|state| {
        let Some(h) = state.as_mut() else { return };
        let list = entries(h, target);
        let Some(item) = list.iter().find(|m| key.is_empty() || m.key == key) else {
            return;
        };
        let key = item.key.to_string();
        let Some((id, command)) = key.split_once('.') else {
            return;
        };
        let Some(p) = h.extensions.iter().find(|p| p.info.id == id) else {
            return;
        };
        let mut input = APP.with_borrow(|a| {
            live_metadata(u, &a.d);
            let mut input = context(u, &a.d, "ui.open", target == "track");
            match target {
                "selection" => {
                    let tracks =
                        a.d.view
                            .iter()
                            .filter(|i| a.files.marked.contains(*i))
                            .take(100)
                            .filter_map(|i| a.d.tracks.get(*i))
                            .map(|t| json!({"artist":t.artist,"title":t.title,"album":t.album}))
                            .collect::<Vec<_>>();
                    input["selection"] = json!({"count":a.files.marked.len(),"tracks":tracks});
                }
                "playlist" | "album" => {
                    input["group"] = json!({"name":a.d.kind,"count":a.d.view.len()})
                }
                "cache" => input["cache"] = json!({"count":u.get_cache_names().row_count()}),
                _ => {}
            }
            input
        });
        input["id"] = json!(command);
        input["target"] = json!(target);
        u.set_widget_target(target.into());
        u.set_widget_page(false);
        u.set_widget_lines(0);
        u.set_widget_blocks(ModelRc::default());
        u.set_widget_title(item.title.clone());
        u.set_widget_summary("正在读取…".into());
        u.set_widget_rows(ModelRc::default());
        u.set_widget_actions(ModelRc::default());
        u.set_widget_key(key.as_str().into());
        u.set_widget_choices(ModelRc::new(VecModel::from(list)));
        h.ticket += 1;
        h.state = Value::Null;
        h.reactive = false;
        h.actions.clear();
        if h.send
            .try_send(Job {
                plugin: p.clone(),
                input,
                key,
                ticket: h.ticket,
            })
            .is_err()
        {
            u.set_widget_summary("扩展繁忙，请稍后再试。".into());
        }
    })
}
fn input(u: &Studio, event: &str, name: &str, value: &str) {
    if !layout::short(value, 512) {
        return;
    }
    HUB.with_borrow_mut(|state| {
        let Some(h) = state.as_mut() else { return };
        let key = u.get_widget_key().to_string();
        let Some((id, command)) = key.split_once('.') else {
            return;
        };
        let Some(plugin) = h.extensions.iter().find(|p| p.info.id == id) else {
            return;
        };
        let mut data =
            APP.with_borrow(|a| context(u, &a.d, event, u.get_widget_target() == "track"));
        data["id"] = json!(command);
        data["target"] = json!(u.get_widget_target().as_str());
        data["control"] = json!(name);
        data["value"] = json!(value);
        data["state"] = h.state.clone();
        let ticket = h.ticket + 1;
        if h.send
            .try_send(Job {
                plugin: plugin.clone(),
                input: data,
                key,
                ticket,
            })
            .is_ok()
        {
            h.ticket = ticket;
        } else {
            u.set_widget_summary("扩展繁忙，请稍后再试。".into());
        }
    });
}
pub fn bind(u: &Studio) {
    pages::bind(u);
    let weak = u.as_weak();
    u.on_plugin_action(move |k, v| {
        let Some(u) = weak.upgrade() else { return };
        match k.as_str() {
            "toggle" | "mode" | "like-now" | "mute" | "listen" => dispatch(&u, &k, 0),
            "queue" => dispatch(&u, "panel", 0),
            "previous" | "next" => dispatch(&u, "next", if k == "next" { 1 } else { -1 }),
            _ => {
                if let Some(name) = k.strip_prefix("event:") {
                    input(&u, "ui.input", name, &v);
                }
            }
        }
    });
    let weak = u.as_weak();
    u.on_release_panel(move || {
        if let Some(u) = weak.upgrade()
            && u.get_widget_key().is_empty()
        {
            clear_panel(&u);
            HUB.with_borrow_mut(|hub| {
                if let Some(h) = hub.as_mut() {
                    h.ticket += 1;
                    h.actions.clear();
                    h.state = Value::Null;
                }
            });
        }
    });
    let initial = u.as_weak();
    Timer::single_shot(Duration::from_millis(1250), move || {
        READY.set(true);
        if let Some(u) = initial.upgrade() {
            APP.with_borrow(|a| notify(&u, &a.d, None))
        }
    });
    let weak = u.as_weak();
    u.on_widget(move |target, key| {
        if let Some(u) = weak.upgrade() {
            select(&u, &target, &key)
        }
    });
    let weak = u.as_weak();
    u.on_choose_widget(move |index| {
        let Some(u) = weak.upgrade() else { return };
        if u.get_widget_key().is_empty() {
            return;
        }
        let action = HUB.with_borrow(|s| {
            let a = s.as_ref()?.actions.get(index as usize)?;
            Some((a.kind.clone(), a.value.clone()))
        });
        let owner = u.get_widget_key();
        u.set_widget_key("".into());
        if let Some((kind, value)) = action {
            match kind.as_str() {
                "toggle" | "mode" | "mute" | "like-now" => dispatch(&u, &kind, 0),
                "full" => {
                    if u.get_page() != 2 {
                        dispatch(&u, "listen", 0)
                    }
                    dispatch(&u, "full", 0)
                }
                "next" | "previous" => dispatch(&u, "next", if kind == "next" { 1 } else { -1 }),
                "mini" => dispatch(&u, "page", 4),
                "queue" => {
                    if !u.get_panel() {
                        dispatch(&u, "panel", 0)
                    }
                }
                "listen" => {
                    if u.get_page() != 2 {
                        dispatch(&u, "listen", 0)
                    }
                }
                "source-list" => {
                    if let Some((id, _)) = owner.split_once('.') {
                        let links = u.get_source_links();
                        let mut matches = links.iter().enumerate().filter(|(_, r)| {
                            !r.section
                                && !r.retry
                                && r.key == value
                                && r.mount.split_once('/').is_some_and(|(p, _)| p == id)
                        });
                        if let Some((i, row)) = matches.next() {
                            let active = u.get_source_mount();
                            let index = if row.mount == active {
                                Some(i)
                            } else {
                                match matches.next() {
                                    None => Some(i),
                                    Some((j, r)) if r.mount == active => Some(j),
                                    Some(_) => {
                                        matches.find(|(_, r)| r.mount == active).map(|(n, _)| n)
                                    }
                                }
                            };
                            if let Some(index) = index {
                                u.invoke_source_command("sidebar".into(), index as i32, "".into());
                                return;
                            }
                        }
                        crate::sources::open(&u, id);
                    }
                }
                "search" => {
                    if u.get_page() == 2 {
                        dispatch(&u, "listen", 0)
                    }
                    u.set_query(value.as_str().into());
                    u.invoke_named("search".into(), value.into())
                }
                "navigate" => {
                    if u.get_page() == 2 {
                        dispatch(&u, "listen", 0)
                    }
                    if let Some(page) = match value.as_str() {
                        "plugins" => Some(15),
                        "settings" => Some(16),
                        "eq" => Some(3),
                        "display" => Some(14),
                        "playback" => Some(8),
                        _ => None,
                    } {
                        dispatch(&u, "page", page)
                    } else {
                        dispatch(
                            &u,
                            "nav",
                            match value.as_str() {
                                "songs" => 3,
                                "albums" => 2,
                                "artists" => 1,
                                "favorites" => 4,
                                "recent" => 5,
                                _ => 7,
                            },
                        )
                    }
                }
                _ => (),
            }
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extensions_cannot_describe_shell_or_automatic_actions() {
        let mut v = Presentation {
            actions: vec![Choice {
                kind: "shell".into(),
                label: "run".into(),
                value: "cmd".into(),
            }],
            ..Default::default()
        };
        assert!(!v.valid());
        v.actions[0].kind = "search".into();
        assert!(v.valid());
        v.actions[0].value = "a\nb".into();
        assert!(!v.valid());
        assert!(serde_json::from_str::<Presentation>(r#"{"autoRun":"play"}"#).is_err());
    }
}
