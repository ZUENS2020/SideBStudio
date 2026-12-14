//! Extension points are additive. The native window always owns navigation,
//! hit-testing and actions. Events can update a badge, but never initiate
//! playback, navigation, requests, or redraws on every audio tick.
use super::*;
use plugins::Plugin;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::mpsc::{self, SyncSender},
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Presentation {
    title: String,
    summary: String,
    badge: String,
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
            && self.rows.len() <= 8
            && self
                .rows
                .iter()
                .all(|r| short(&r.label, 20) && short(&r.value, 144))
            && self.actions.len() <= 3
            && self.actions.iter().all(|a| {
                !a.label.trim().is_empty()
                    && short(&a.label, 14)
                    && short(&a.value, 192)
                    && match a.kind.as_str() {
                        "search" => !a.value.is_empty(),
                        "toggle" | "listen" | "queue" | "close" => a.value.is_empty(),
                        "navigate" => matches!(
                            a.value.as_str(),
                            "songs" | "albums" | "artists" | "home" | "plugins"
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
    extensions: Vec<Plugin>,
    send: SyncSender<Job>,
    last: History,
    badges: BTreeMap<String, String>,
    ticket: u64,
    actions: Vec<Choice>,
    generation: u64,
}
thread_local! {
    static HUB:RefCell<Option<Hub>>=const{RefCell::new(None)};
    static GENERATION:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};
}
fn context(u: &Studio, d: &Deck, event: &str, selected: bool) -> Value {
    let index = if selected {
        d.preview()
    } else {
        d.current().or(d.preview())
    };
    let track = index.and_then(|i| {
        d.tracks.get(i).map(|t| {
            json!({
                "title":t.title,"artist":t.artist,"album":t.album,"seconds":t.seconds,
                "plays":d.s.counts.get(&i).copied().unwrap_or(0),
                "favorite":d.s.lists.get(FAV).is_some_and(|l|l.contains(&i))
            })
        })
    });
    json!({"api":1,"event":event,"page":u.get_page(),"track":track,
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
    u.set_widgets_side(ModelRc::new(VecModel::from(entries(h, "sidebar"))));
    u.set_widgets_player(!entries(h, "player").is_empty());
    u.set_widgets_track(!entries(h, "track").is_empty());
    u.set_widgets_settings(!entries(h, "settings").is_empty());
}
pub fn configure(u: &Studio) {
    let extensions: Vec<_> = plugins::current()
        .iter()
        .filter(|p| p.active() && p.info.kind == "js-ui")
        .cloned()
        .collect();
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
    HUB.with_borrow_mut(|h| *h = None);
    u.set_widget_key("".into());
    u.set_widgets_side(ModelRc::default());
    u.set_widgets_track(false);
    u.set_widgets_player(false);
    u.set_widgets_settings(false);
    if extensions.is_empty() {
        return;
    }
    let Some(worker) = plugins::by_kind("javascript") else {
        return;
    };
    let (send, rx) = mpsc::sync_channel::<Job>(24);
    let weak = u.as_weak();
    std::thread::spawn(move || {
        while let Ok(job) = rx.recv() {
            if !plugins::current().iter().any(|p| {
                p.active()
                    && p.info.id == job.plugin.info.id
                    && p.info.files == job.plugin.info.files
            }) {
                continue;
            }
            let value = invoke(&worker, &job.plugin, &job.input).unwrap_or_else(|e| Presentation {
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
    let h = Hub {
        extensions,
        send,
        last: Default::default(),
        badges: Default::default(),
        ticket: 0,
        actions: vec![],
        generation,
    };
    publish(u, &h);
    HUB.with_borrow_mut(|s| *s = Some(h));
}
pub fn notify(u: &Studio, d: &Deck, extra: Option<&'static str>) {
    HUB.with_borrow_mut(|state| {
        let Some(h) = state.as_mut() else { return };
        let mut events = vec![];
        let old = &h.last;
        let track = d.current().or(d.preview());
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
                    let _ = h.send.try_send(Job {
                        plugin: p.clone(),
                        input: context(u, d, event, false),
                        key: String::new(),
                        ticket: 0,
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
        let mut input = APP.with_borrow(|a| context(u, &a.d, "ui.open", target == "track"));
        input["id"] = json!(command);
        input["target"] = json!(target);
        u.set_widget_target(target.into());
        u.set_widget_title(item.title.clone());
        u.set_widget_summary("正在读取…".into());
        u.set_widget_rows(ModelRc::default());
        u.set_widget_actions(ModelRc::default());
        u.set_widget_key(key.as_str().into());
        u.set_widget_choices(ModelRc::new(VecModel::from(list)));
        h.ticket += 1;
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
pub fn bind(u: &Studio) {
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
        u.set_widget_key("".into());
        if let Some((kind, value)) = action {
            match kind.as_str() {
                "toggle" => dispatch(&u, "toggle", 0),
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
                    if value == "plugins" {
                        dispatch(&u, "page", 15)
                    } else {
                        dispatch(
                            &u,
                            "nav",
                            match value.as_str() {
                                "songs" => 3,
                                "albums" => 2,
                                "artists" => 1,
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
