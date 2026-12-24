//! A contiguous playlist window. Browsing elsewhere never changes this cursor.
use crate::{
    deck::Deck,
    media::{Result, Track},
};
pub const MAX_PAGE: usize = 64;

/// A token belongs to a specific list traversal, never to an entire session.
/// The queue snapshots the browser's boundaries so browsing cannot move playback.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cursor {
    pub offset: usize,
    pub token: Option<String>,
}
impl Cursor {
    pub fn following(&self, reply: &serde_json::Value, count: usize) -> Result<Option<Self>> {
        if count > MAX_PAGE {
            return Err("来源返回的列表过长".into());
        }
        let token = match reply.get("nextCursor") {
            None | Some(serde_json::Value::Null) => None,
            Some(v) => Some(
                v.as_str()
                    .filter(|s| (1..=512).contains(&s.len()))
                    .ok_or("来源分页标记无效")?
                    .to_owned(),
            ),
        };
        if token.is_none() && reply["more"] != true {
            return Ok(None);
        }
        let offset = self.offset.checked_add(count).ok_or("分页越界")?;
        if count == 0 || offset >= 100_000 || (token.is_some() && token == self.token) {
            return Err("来源分页没有前进或超出上限".into());
        }
        Ok(Some(Self { offset, token }))
    }
}
#[derive(Clone, Debug, Default)]
pub struct Pagination {
    pub current: Cursor,
    pub next: Option<Cursor>,
    previous: Vec<Cursor>,
}
impl Pagination {
    pub fn at(current: Cursor) -> Self {
        Self {
            current,
            ..Default::default()
        }
    }
    pub fn advance(&mut self) -> Result<()> {
        let next = self.next.take().ok_or("没有下一页")?;
        self.previous
            .push(std::mem::replace(&mut self.current, next));
        Ok(())
    }
    pub fn back(&mut self) -> Result<()> {
        self.current = self.previous.pop().ok_or("没有上一页")?;
        self.next = None;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub mount: String,
    pub key: String,
    pub cursor: Cursor,
    revision: u64,
}
#[derive(Default)]
pub struct Window {
    mount: String,
    key: String,
    start: usize,
    previous: Vec<Cursor>,
    next: Option<Cursor>,
    revision: u64,
    fetching: bool,
    failure: bool,
    pending: Option<i32>,
}
impl Window {
    pub fn clear(&mut self) {
        *self = Self {
            revision: self.revision.wrapping_add(1),
            ..Self::default()
        }
    }
    pub fn begin(&mut self, mount: &str, key: &str, pages: &Pagination) {
        self.clear();
        self.mount = mount.into();
        self.key = key.into();
        self.start = pages.current.offset;
        self.previous.clone_from(&pages.previous);
        self.next.clone_from(&pages.next);
    }
    pub fn defer(&mut self, cursor: usize, len: usize, delta: i32, shuffle: bool) -> bool {
        if self.mount.is_empty() {
            return false;
        }
        let at_edge = if delta > 0 {
            cursor + 1 >= len
        } else {
            cursor == 0
        };
        if (shuffle || at_edge) && self.incomplete() {
            self.pending = Some(delta);
            self.failure = false;
            return true;
        }
        self.pending = None;
        false
    }
    pub fn request(&mut self, cursor: usize, len: usize, shuffle: bool) -> Option<Page> {
        if self.mount.is_empty() || self.fetching || self.failure {
            return None;
        }
        let all = shuffle || self.pending.is_some();
        let forward = self.next.is_some() && (all || cursor + 4 >= len);
        let backward = self.start > 0 && (all || cursor < 3);
        let cursor = if backward && (!forward || self.pending.is_some_and(|d| d < 0)) {
            self.previous.last()?.clone()
        } else if forward {
            self.next.clone()?
        } else {
            return None;
        };
        self.fetching = true;
        Some(Page {
            mount: self.mount.clone(),
            key: self.key.clone(),
            cursor,
            revision: self.revision,
        })
    }
    pub fn accepts(&self, page: &Page) -> bool {
        self.fetching && self.revision == page.revision
    }
    pub fn fail(&mut self) {
        self.fetching = false;
        self.failure = true;
        self.pending = None;
    }
    pub fn remaining(&self) -> bool {
        self.next.is_some()
    }
    pub(crate) fn incomplete(&self) -> bool {
        self.start > 0 || self.next.is_some()
    }
}
impl Deck {
    pub fn extend_source(
        &mut self,
        page: &Page,
        items: Vec<Track>,
        count: usize,
        next: Option<Cursor>,
    ) -> Result<()> {
        if !self.window.accepts(page) {
            return Ok(());
        }
        self.window.fetching = false;
        let before = page.cursor.offset < self.window.start;
        if count > MAX_PAGE
            || (next.is_some() && count == 0)
            || (before && page.cursor.offset + count != self.window.start)
            || self.s.queue.len() + items.len() > 100_000
        {
            return Err("歌单分页已变化，请重新打开歌单".into());
        }
        let ids = self.index_online(items);
        if before {
            self.window.previous.pop();
            self.window.start = page.cursor.offset;
            self.s.cursor += ids.len();
            self.s.queue.splice(0..0, ids);
        } else {
            self.window.next = next;
            self.s.queue.extend(ids);
        }
        self.prepare_order();
        if self.kind == "播放队列" {
            self.refresh()
        }
        if let Some(delta) = self.window.pending.take() {
            self.skip(delta)?
        }
        Ok(())
    }
}
#[test]
fn crosses_page_boundaries_and_ignores_late_responses() {
    let mut d = Deck::load(rusqlite::Connection::open_in_memory().unwrap());
    let (tx, _rx) = std::sync::mpsc::channel();
    d.loader = Some(tx);
    let tracks = |range: std::ops::Range<usize>| {
        range
            .map(|n| Track {
                path: format!("sideb-source:demo/a/{n}"),
                ..Default::default()
            })
            .collect()
    };
    d.play_source(tracks(15..30), 14).unwrap();
    let mut pages = Pagination::default();
    pages.next = pages
        .current
        .following(&serde_json::json!({"nextCursor":"B"}), 15)
        .unwrap();
    pages.advance().unwrap();
    pages.next = pages
        .current
        .following(&serde_json::json!({"nextCursor":"C"}), 15)
        .unwrap();
    d.window.begin("demo/a", "mix", &pages);
    pages.back().unwrap();
    d.skip(1).unwrap();
    let next = d
        .window
        .request(d.s.cursor, d.s.queue.len(), false)
        .unwrap();
    assert_eq!(next.cursor.offset, 30);
    d.extend_source(&next, tracks(30..32), 2, None).unwrap();
    assert_eq!(
        d.tracks[d.current().unwrap()].path,
        "sideb-source:demo/a/30"
    );
    d.action("queued", 0).unwrap();
    d.skip(-1).unwrap();
    let prev = d.window.request(0, 17, false).unwrap();
    assert_eq!(prev.cursor.offset, 0);
    d.extend_source(&prev, tracks(0..15), 15, None).unwrap();
    assert_eq!(d.s.cursor, 14);
    assert_eq!(d.s.queue.len(), 32);
    d.play_source(tracks(40..43), 0).unwrap();
    d.extend_source(&prev, tracks(0..15), 15, None).unwrap();
    assert_eq!(d.s.queue.len(), 3);
}

#[test]
fn partial_pages_preserve_exact_boundaries() {
    let mut pages = Pagination::default();
    for (count, key) in [(7, "a"), (3, "b"), (19, "c")] {
        pages.next = pages
            .current
            .following(&serde_json::json!({"nextCursor":key}), count)
            .unwrap();
        pages.advance().unwrap();
    }
    assert_eq!(pages.current.offset, 29);
    assert!(
        pages
            .current
            .following(&serde_json::json!({"nextCursor":"c"}), 1)
            .is_err()
    );
    assert!(
        pages
            .current
            .following(&serde_json::json!({"more":true}), 0)
            .is_err()
    );
    pages.back().unwrap();
    assert_eq!(pages.current.token.as_deref(), Some("b"));
    assert_eq!(pages.current.offset, 10);
    pages.back().unwrap();
    assert_eq!(pages.current.offset, 7);
}
