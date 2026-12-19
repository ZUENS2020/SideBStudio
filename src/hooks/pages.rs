//! A page has one layout order and as many contributing blocks as fit the
//! bounded native model. Component state and reply tickets belong to the owner.
use super::*;
use std::rc::Rc;

struct Part {
    plugin: usize,
    placement: usize,
    key: String,
    ticket: u64,
    state: Value,
    cells: Vec<Block>,
}

#[derive(Default)]
pub(super) struct Mounted {
    route: Option<i32>,
    account: slint::SharedString,
    source: slint::SharedString,
    parts: Vec<Part>,
    next: u64,
    remount: bool,
    model: Option<Rc<VecModel<UiBlock>>>,
    cells: Vec<Block>,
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

/// Each optional anchor contributes one ordering edge. Reject only edges
/// that would close a cycle, leaving the rest of the page mounted.
pub(super) fn anchored_order(anchors: &[(&str, Option<(&str, bool)>)]) -> (Vec<usize>, bool) {
    use std::collections::{BTreeMap, BTreeSet};
    let by_name: BTreeMap<_, _> = anchors
        .iter()
        .enumerate()
        .map(|(i, (id, _))| (*id, i))
        .collect();
    let mut successors = vec![Vec::<usize>::new(); anchors.len()];
    let mut incoming = vec![0; anchors.len()];
    let mut cycle = false;
    let mut visited = vec![0; anchors.len()];
    let mut path = Vec::new();
    for (i, (_, anchor)) in anchors.iter().enumerate() {
        let Some((key, before)) = anchor else {
            continue;
        };
        let Some(&j) = by_name.get(key) else { continue };
        let (from, to) = if *before { (i, j) } else { (j, i) };
        path.clear();
        path.push(to);
        while let Some(p) = path.pop() {
            if visited[p] == i + 1 {
                continue;
            }
            visited[p] = i + 1;
            path.extend(successors[p].iter().copied());
        }
        if visited[from] == i + 1 {
            cycle = true;
        } else {
            successors[from].push(to);
            incoming[to] += 1;
        }
    }
    let mut ready: BTreeSet<usize> = (0..anchors.len()).filter(|&i| incoming[i] == 0).collect();
    let mut order = Vec::with_capacity(anchors.len());
    while let Some(index) = ready.pop_first() {
        order.push(index);
        for &next in &successors[index] {
            incoming[next] -= 1;
            if incoming[next] == 0 {
                ready.insert(next);
            }
        }
    }
    (order, cycle)
}

fn resolve(
    extensions: &[Plugin],
    plan: &compose::Plan,
    browser: i32,
    account: &str,
) -> Vec<(usize, usize)> {
    let Some(view) = target(browser) else {
        return vec![];
    };
    let provider = account.split_once('/').map(|p| p.0);
    let mut parts = vec![];
    for (i, p) in extensions.iter().enumerate() {
        let rank = |entry: &plugins::Placement| {
            if p.info.kind == Kind::Provider {
                if view == "page-source" && provider == Some(&p.info.id) {
                    3
                } else {
                    0
                }
            } else if entry.target == view {
                2
            } else if entry.target == "page-library" && matches!(browser, 0 | 1 | 9 | 10 | 11) {
                1
            } else {
                0
            }
        };
        let Some((j, entry)) = p
            .info
            .placements
            .iter()
            .enumerate()
            .filter(|(_, m)| m.layout.is_some() && rank(m) > 0)
            .max_by_key(|(_, m)| rank(m))
        else {
            continue;
        };
        let score = if entry.layout.as_ref().unwrap().append {
            0
        } else {
            rank(entry) * 2 + i32::from(plan.preferred(&entry.target, i))
        };
        parts.push((score, i, j));
    }
    parts.sort_by_key(|(rank, _, _)| std::cmp::Reverse(*rank));
    parts.into_iter().map(|(_, i, j)| (i, j)).collect()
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

impl Mounted {
    pub(super) fn retain(&mut self, old: &[Plugin], new: &[Plugin]) {
        self.parts
            .retain(|part| new.iter().any(|p| p.info == old[part.plugin].info));
        self.remount = true;
    }

    fn current(&self, u: &Studio) -> bool {
        self.route == Some(u.get_browser())
            && (self.route != Some(19)
                || (self.account == u.get_source_mount() && self.source == u.get_source_key()))
    }

    pub(super) fn mount(&mut self, u: &Studio, extensions: &[Plugin], plan: &compose::Plan) {
        let current = self.current(u);
        if current && !self.remount {
            return;
        }
        let mut old = std::mem::take(&mut self.parts);
        let dirty = self.remount || !old.is_empty();
        self.remount = false;
        if !current {
            old.clear()
        }
        let browser = u.get_browser();
        self.route = Some(browser);
        self.account = u.get_source_mount();
        self.source = u.get_source_key();
        let mut matches = resolve(extensions, plan, browser, &self.account);
        let Some(&(i, j)) = matches.first() else {
            if dirty {
                self.model = None;
                self.cells.clear();
                reset(u)
            }
            return;
        };
        let layout = extensions[i].info.placements[j].layout.as_ref().unwrap();
        let base = if browser == 12 {
            &["featured", "custom", "recent"][..]
        } else {
            &["custom", "content"][..]
        };
        let rank = |key: &str| {
            if layout.append {
                base.iter().position(|s| *s == key)
            } else {
                layout.order.iter().position(|s| s == key)
            }
            .map_or(-1, |n| n as i32)
        };
        u.set_featured_rank(rank("featured"));
        u.set_recent_rank(rank("recent"));
        u.set_content_rank(rank("content"));
        u.set_inline_heading(layout.heading.as_deref().unwrap_or_default().into());
        if matches.len() > 1
            && matches.iter().any(|&(i, j)| {
                let spec = extensions[i].info.placements[j].layout.as_ref().unwrap();
                spec.before.is_some() || spec.after.is_some()
            })
        {
            let keys = matches
                .iter()
                .map(|&(i, j)| {
                    let owner = &extensions[i].info;
                    let spec = owner.placements[j].layout.as_ref().unwrap();
                    let anchor = spec
                        .before
                        .as_deref()
                        .map(|id| (id, true))
                        .or_else(|| spec.after.as_deref().map(|id| (id, false)));
                    (owner.id.as_str(), anchor)
                })
                .collect::<Vec<_>>();
            let (order, cycle) = anchored_order(&keys);
            if cycle {
                u.set_status("扩展排序出现循环，已忽略冲突的顺序要求".into());
            }
            matches = order.into_iter().map(|i| matches[i]).collect();
        }
        for (plugin, placement) in matches {
            let p = &extensions[plugin].info;
            let m = &p.placements[placement];
            let key = format!("{}.{}", p.id, m.id);
            let part = if let Some(index) = old.iter().position(|a| a.key == key) {
                Part {
                    plugin,
                    placement,
                    ..old.swap_remove(index)
                }
            } else {
                Part {
                    plugin,
                    placement,
                    key,
                    ticket: 0,
                    state: Value::Null,
                    cells: m.layout.as_ref().unwrap().blocks.clone(),
                }
            };
            self.parts.push(part);
        }
        u.set_custom_rank(
            if rank("custom") < 0 && self.parts.iter().any(|p| !p.cells.is_empty()) {
                3
            } else {
                rank("custom")
            },
        );
        self.render(u);
    }

    fn render(&mut self, u: &Studio) {
        let mut row = 0;
        let mut cells = vec![];
        for part in &self.parts {
            let height = part
                .cells
                .iter()
                .map(|b| usize::from(b.row) + 1)
                .max()
                .unwrap_or(0);
            if row + height > 160 || cells.len() + part.cells.len() > 384 {
                u.set_status("当前页面扩展过多，请在插件设置中调整".into());
                break;
            }
            let id = part.key.split_once('.').unwrap().0;
            for mut b in part.cells.iter().cloned() {
                b.row += row as u8;
                if let Some(control) = b.action.strip_prefix("event:") {
                    b.action = format!("event:{id}:{control}");
                } else {
                    compose::scope_action(&mut b, id)
                }
                cells.push(b);
            }
            row += height;
        }
        INLINE_LYRICS.set(cells.iter().any(uses_line));
        // Keep the same repeater model when another extension changes.
        // A local insert/remove moves siblings with their input and focus.
        if let Some(model) = &self.model {
            let first = self
                .cells
                .iter()
                .zip(&cells)
                .take_while(|(a, b)| a == b)
                .count();
            if first == cells.len() && first == self.cells.len() {
                return;
            }
            let tail = self.cells[first..]
                .iter()
                .rev()
                .zip(cells[first..].iter().rev())
                .take_while(|(a, b)| a.action == b.action && a.kind == b.kind && a.label == b.label)
                .count();
            let old = self.cells.len() - tail;
            let new = cells.len() - tail;
            for _ in new..old {
                model.remove(new);
            }
            for (i, cell) in cells.iter().enumerate().take(new).skip(old) {
                model.insert(i, ui_block(cell.clone()));
            }
            for (i, cell) in cells.iter().enumerate().skip(first) {
                let prev = if i < new { i } else { old + (i - new) };
                if !(old..new).contains(&i) && self.cells.get(prev) != Some(cell) {
                    model.set_row_data(i, ui_block(cell.clone()));
                }
            }
        } else {
            let model = Rc::new(VecModel::from(
                cells.iter().cloned().map(ui_block).collect::<Vec<_>>(),
            ));
            u.set_inline_blocks(model.clone().into());
            self.model = Some(model);
        }
        self.cells = cells;
        u.set_inline_lines(row as i32);
    }
    pub(super) fn accept(&mut self, u: &Studio, ticket: u64, value: Presentation) {
        if !self.current(u) {
            return;
        }
        let Some(part) = self
            .parts
            .iter_mut()
            .find(|p| p.ticket == ticket && ticket != 0)
        else {
            return;
        };
        if !value.blocks.is_empty() {
            if self.route != Some(12) && value.blocks.iter().any(|b| b.row >= 2) {
                return;
            }
            part.cells = value.blocks;
        }
        part.state = value.state;
        self.render(u);
    }
}

pub(super) fn bind(u: &Studio) {
    let weak = u.as_weak();
    u.on_inline_event(move |k, v| {
        let Some(u) = weak.upgrade() else { return };
        let Some(event) = k.strip_prefix("event:") else {
            u.invoke_plugin_action(k, v);
            return;
        };
        if !layout::short(&v, 512) {
            return;
        }
        HUB.with_borrow_mut(|state| {
            let Some(h) = state.as_mut() else { return };
            let page = &mut h.mounted;
            if !page.current(&u) {
                return;
            }
            let (owner, control) = event
                .split_once(':')
                .map_or((None, event), |(o, c)| (Some(o), c));
            let single = page.parts.len() == 1;
            let Some(part) = page
                .parts
                .iter_mut()
                .find(|part| owner.map_or(single, |id| h.extensions[part.plugin].info.id == id))
            else {
                return;
            };
            let plugin = &h.extensions[part.plugin];
            let m = &plugin.info.placements[part.placement];
            if plugin.info.declarative
                || !part
                    .cells
                    .iter()
                    .any(|b| b.action.strip_prefix("event:") == Some(control))
            {
                return;
            }
            let mut data = APP.with_borrow(|app| context(&u, &app.d, "ui.input", false));
            data["target"] = json!(m.target);
            data["id"] = json!(m.id);
            data["control"] = json!(control);
            data["value"] = json!(v.as_str());
            data["state"] = part.state.clone();
            if plugin.info.kind == Kind::Provider {
                data["sourceKey"] = json!(page.source.as_str());
            }
            page.next += 1;
            let ticket = page.next;
            if h.send
                .try_send(Job {
                    plugin: plugin.clone(),
                    input: data,
                    key: "@page".into(),
                    ticket,
                })
                .is_ok()
            {
                part.ticket = ticket;
            } else {
                u.set_status("扩展繁忙，请稍后再试".into());
            }
        });
    });
}

#[cfg(test)]
#[test]
fn anchors_keep_missing_neighbors_and_break_only_cycles() {
    let after = |id| Some((id, false));
    assert_eq!(
        anchored_order(&[("a", after("b")), ("b", after("c")), ("c", None)]),
        (vec![2, 1, 0], false)
    );
    assert_eq!(
        anchored_order(&[("a", after("absent")), ("b", None)]),
        (vec![0, 1], false)
    );
    assert_eq!(
        anchored_order(&[("a", after("b")), ("b", after("a")), ("c", after("a"))]),
        (vec![1, 0, 2], true)
    );
}
