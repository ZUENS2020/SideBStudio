//! Built-in page composition. The manifest mounts synchronously without a script.
//! Only explicit control events enter the sandbox; stale replies cannot edit another page.
use super::*;

#[derive(Default)]
pub(super) struct Mounted {
    route: Option<i32>,
    account: slint::SharedString,
    source: slint::SharedString,
    owner: Option<(usize, usize)>,
    ticket: u64,
    state: Value,
}

fn target(page: i32) -> Option<&'static str> {
    Some(match page {
        12 => "page-home",
        19 => "page-source",
        0 => "page-recent",
        1 => "page-songs",
        9 => "page-albums",
        10 => "page-artists",
        11 => "page-album",
        _ => return None,
    })
}

fn resolve(extensions: &[Plugin], browser: i32, account: &str) -> Option<(usize, usize)> {
    let view = target(browser)?;
    let provider = account.split_once('/').map(|p| p.0);
    let mut best = None;
    for (i, p) in extensions.iter().enumerate() {
        for (j, m) in p
            .info
            .placements
            .iter()
            .enumerate()
            .filter(|(_, m)| m.layout.is_some())
        {
            let rank = if p.info.kind == Kind::Provider {
                if view != "page-source" || provider != Some(p.info.id.as_str()) {
                    continue;
                }
                3
            } else if m.target == view {
                2
            } else if m.target == "page-library" && matches!(browser, 0 | 1 | 9 | 10 | 11) {
                1
            } else {
                continue;
            };
            if best.is_none_or(|(old, _, _)| rank > old) {
                best = Some((rank, i, j));
            }
        }
    }
    best.map(|(_, i, j)| (i, j))
}
pub(super) fn reset(u: &Studio) {
    INLINE_LYRICS.set(false);
    u.set_inline_heading("".into());
    u.set_inline_lines(0);
    u.set_inline_blocks(ModelRc::default());
    u.set_featured_rank(0);
    u.set_recent_rank(1);
    u.set_custom_rank(-1);
    u.set_content_rank(0);
}
fn render(u: &Studio, cells: Vec<Block>) {
    INLINE_LYRICS.set(cells.iter().any(uses_line));
    let (model, lines) = blocks(cells);
    u.set_inline_blocks(model);
    u.set_inline_lines(lines);
}
impl Mounted {
    pub(super) fn mount(&mut self, u: &Studio, extensions: &[Plugin]) {
        let browser = u.get_browser();
        if self.route == Some(browser)
            && (browser != 19
                || (self.account == u.get_source_mount() && self.source == u.get_source_key()))
        {
            return;
        }
        let old = self.owner.take();
        self.ticket += 1;
        self.state = Value::Null;
        self.route = Some(browser);
        self.account = u.get_source_mount();
        self.source = u.get_source_key();
        self.owner = resolve(extensions, browser, &self.account);
        let Some((i, j)) = self.owner else {
            if old.is_some() {
                reset(u);
            }
            return;
        };
        let layout = extensions[i].info.placements[j].layout.as_ref().unwrap();
        let rank = |name: &str| {
            layout
                .order
                .iter()
                .position(|s| s == name)
                .map_or(-1, |v| v as i32)
        };
        u.set_featured_rank(rank("featured"));
        u.set_recent_rank(rank("recent"));
        u.set_custom_rank(rank("custom"));
        u.set_content_rank(rank("content"));
        u.set_inline_heading(layout.heading.as_deref().unwrap_or_default().into());
        render(u, layout.blocks.clone());
    }
    pub(super) fn accept(&mut self, u: &Studio, ticket: u64, value: Presentation) {
        if self.owner.is_none()
            || self.ticket != ticket
            || self.route != Some(u.get_browser())
            || (self.route == Some(19)
                && (self.account != u.get_source_mount() || self.source != u.get_source_key()))
        {
            return;
        }
        if !value.blocks.is_empty() {
            if self.route != Some(12) && value.blocks.iter().any(|b| b.row >= 2) {
                return;
            }
            render(u, value.blocks);
        }
        self.state = value.state;
    }
}

pub(super) fn bind(u: &Studio) {
    let weak = u.as_weak();
    u.on_inline_event(move |k, v| {
        let Some(u) = weak.upgrade() else {
            return;
        };
        let Some(control) = k.strip_prefix("event:") else {
            u.invoke_plugin_action(k, v);
            return;
        };
        if !layout::short(&v, 512) {
            return;
        }
        HUB.with_borrow_mut(|state| {
            let Some(h) = state.as_mut() else {
                return;
            };
            let page = &mut h.mounted;
            let Some((i, j)) = page.owner else {
                return;
            };
            let plugin = &h.extensions[i];
            let m = &plugin.info.placements[j];
            let mut data = APP.with_borrow(|app| context(&u, &app.d, "ui.input", false));
            data["target"] = json!(m.target);
            data["id"] = json!(m.id);
            data["control"] = json!(control);
            data["value"] = json!(v.as_str());
            data["state"] = page.state.clone();
            if plugin.info.kind == Kind::Provider {
                data["sourceKey"] = json!(page.source.as_str());
            }
            let ticket = page.ticket + 1;
            if h.send
                .try_send(Job {
                    plugin: plugin.clone(),
                    input: data,
                    key: "@page".into(),
                    ticket,
                })
                .is_ok()
            {
                page.ticket = ticket;
            }
        });
    });
}
