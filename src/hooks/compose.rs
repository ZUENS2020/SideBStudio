//! Compile conflicts once per manifest change. Independent properties merge;
//! only overlapping properties or exclusive surfaces need a preference.
use super::*;
type Preferences = BTreeMap<String, String>;

#[derive(Default)]
pub(super) struct Plan {
    preferred: Preferences,
    conflicts: Vec<(String, Vec<usize>)>,
    gestures: Vec<OwnerOption>,
}

fn label(slot: &str) -> &str {
    match slot {
        "navigation" => "侧栏顺序",
        "theme.accent" => "强调色",
        "theme.sidebar" => "侧栏背景",
        "theme.canvas" => "内容背景",
        "theme.sidebar_width" => "侧栏宽度",
        "theme.tile_width" => "精选封面尺寸",
        "theme.radius" => "圆角",
        "theme.heading" => "精选标题",
        "theme.font" => "字体",
        "theme.gap" => "控件间距",
        "theme.shadow" => "面板阴影",
        "theme.material" => "面板材质",
        "theme.motion" => "转场动效",
        "theme.duration" => "动效时长",
        "column.plays" => "播放次数列",
        "column.number" => "曲目序号列",
        "column.favorite" => "喜欢状态列",
        "column.lyrics" => "歌词状态列",
        "column.format" => "文件格式列",
        "dock" => "播放栏",
        "lyrics" => "歌词组件",
        "cover" => "封面组件",
        "page-home" => "主页布局",
        "page-library" => "资料库布局",
        "page-recent" => "最近添加布局",
        "page-artists" => "艺人布局",
        "page-albums" => "专辑布局",
        "page-songs" => "歌曲布局",
        "page-album" => "专辑详情布局",
        "page-source" => "来源布局",
        _ => slot,
    }
}

pub(super) fn scope_action(b: &mut Block, id: &str) {
    if let Some(key) = b.action.strip_prefix("command:") {
        b.action = format!("cmd:{id}.{key}")
    }
}

impl Plan {
    pub fn compile(extensions: &[Plugin]) -> Self {
        let mut candidates: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut gestures = Vec::new();
        for (i, p) in extensions.iter().enumerate() {
            let mut claim = |key: &str| candidates.entry(key.to_string()).or_default().push(i);
            if let Some(a) = &p.info.appearance {
                if a.navigation.is_some() {
                    claim("navigation")
                }
                macro_rules! claim_fields {
                    ($obj:ident,$($field:ident),*)=>{$(if $obj.$field.is_some(){claim(concat!("theme.",stringify!($field)));})*};
                }
                claim_fields!(
                    a,
                    accent,
                    sidebar,
                    canvas,
                    sidebar_width,
                    tile_width,
                    radius,
                    heading
                );
                if let Some(style) = a.style.as_deref() {
                    claim_fields!(style, font, gap, shadow, material, motion, duration);
                    for key in style.slots.keys() {
                        claim(key)
                    }
                }
            }
            if p.info.kind == Kind::JsUi {
                for column in &p.info.columns {
                    claim(&format!("column.{}", column.field))
                }
                for command in &p.info.commands {
                    if command.surfaces.iter().any(|s| s == "double-click") {
                        gestures.push(OwnerOption {
                            key: actions::command_key(&p.info.id, &command.id).into(),
                            title: format!("{} · {}", p.info.name, command.title).into(),
                        })
                    }
                }
                for m in &p.info.placements {
                    if m.layout.as_ref().is_some_and(|layout| !layout.append) {
                        claim(&m.target)
                    }
                }
            }
        }
        candidates.retain(|_, ids| ids.len() > 1);
        if candidates.is_empty() && gestures.is_empty() {
            return Self::default();
        }
        let preferred: Preferences = std::fs::read(home().join("ui-owners.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        // Gesture takeover is always opt-in, even with a single provider.
        if !gestures.is_empty() {
            gestures.insert(
                0,
                OwnerOption {
                    key: "default".into(),
                    title: "单击播放（默认）".into(),
                },
            );
            if let Some(id) = preferred.get("double-click") {
                gestures.sort_by_key(|option| option.key.as_str() != id);
            }
        }
        let mut plan = Self {
            preferred,
            gestures,
            conflicts: candidates.into_iter().collect(),
        };
        for (slot, ids) in &mut plan.conflicts {
            if let Some(chosen) = plan.preferred.get(slot) {
                ids.sort_by_key(|i| &extensions[*i].info.id != chosen);
            }
        }
        plan
    }
    pub fn preferred(&self, slot: &str, index: usize) -> bool {
        self.conflicts
            .iter()
            .find(|(k, _)| k == slot)
            .is_some_and(|(_, ids)| ids[0] == index)
    }
    pub fn publish(&self, u: &Studio, extensions: &[Plugin]) {
        self.publish_columns(u, extensions);
        u.set_double_command(
            self.gestures
                .first()
                .filter(|v| v.key != "default")
                .map(|v| v.key.clone())
                .unwrap_or_default(),
        );
        if self.conflicts.is_empty() && self.gestures.is_empty() {
            u.set_ui_choices(ModelRc::default());
            return;
        }
        let mut rows = self
            .conflicts
            .iter()
            .map(|(slot, ids)| {
                let options = ids
                    .iter()
                    .map(|&i| {
                        let info = &extensions[i].info;
                        OwnerOption {
                            key: info.id.as_str().into(),
                            title: info.name.as_str().into(),
                        }
                    })
                    .collect::<Vec<_>>();
                OwnerChoice {
                    slot: slot.as_str().into(),
                    label: label(slot).into(),
                    options: ModelRc::new(VecModel::from(options)),
                }
            })
            .collect::<Vec<_>>();
        if !self.gestures.is_empty() {
            rows.push(OwnerChoice {
                slot: "double-click".into(),
                label: "歌曲双击操作".into(),
                options: ModelRc::new(VecModel::from(self.gestures.clone())),
            })
        }
        u.set_ui_choices(ModelRc::new(VecModel::from(rows)));
    }
    // A menu can outlive a hot reload. Match both stable identifiers, never
    // apply a stale row index to a different surface or plugin.
    pub fn choose(&self, u: &Studio, slot: &str, id: &str, extensions: &[Plugin]) -> bool {
        let valid = if slot == "double-click" {
            self.gestures.iter().skip(1).any(|o| o.key == id)
        } else {
            self.conflicts
                .iter()
                .find(|(k, _)| k == slot)
                .is_some_and(|(_, ids)| ids.iter().skip(1).any(|&i| extensions[i].info.id == id))
        };
        if !valid {
            return false;
        }
        let mut prefs = self.preferred.clone();
        prefs.insert(slot.to_owned(), id.to_owned());
        if platform::save_json(&home().join("ui-owners.json"), &prefs).is_err() {
            u.set_addon_notice("无法保存界面优先项".into());
            return false;
        }
        true
    }
    fn publish_columns(&self, u: &Studio, extensions: &[Plugin]) {
        let mut columns: Vec<&plugins::composition::Column> = vec![];
        for (i, p) in extensions.iter().enumerate() {
            for c in &p.info.columns {
                match columns.iter_mut().find(|old| old.field == c.field) {
                    None => columns.push(c),
                    Some(slot) if self.preferred(&format!("column.{}", c.field), i) => *slot = c,
                    _ => {}
                }
            }
        }
        if columns.is_empty() {
            u.set_track_columns(ModelRc::default());
            return;
        }
        let anchors = columns
            .iter()
            .map(|c| {
                (
                    c.field.as_str(),
                    c.before
                        .as_deref()
                        .map(|s| (s, true))
                        .or_else(|| c.after.as_deref().map(|s| (s, false))),
                )
            })
            .collect::<Vec<_>>();
        let (order, cycle) = pages::anchored_order(&anchors);
        if cycle {
            u.set_status("歌曲列排序存在循环，已忽略重复约束".into());
        }
        let values = order
            .into_iter()
            .map(|i| {
                let c = columns[i];
                ui::TrackColumn {
                    field: c.field.as_str().into(),
                    title: c.title.as_str().into(),
                    badge: c.badge,
                }
            })
            .collect::<Vec<_>>();
        u.set_track_columns(ModelRc::new(VecModel::from(values)));
    }
    pub fn appearance(&self, extensions: &[Plugin]) -> plugins::Appearance {
        let mut out = plugins::Appearance::default();
        let mut style = layout::Style::default();
        for (i, p) in extensions.iter().enumerate() {
            let Some(a) = p.info.appearance.as_ref() else {
                continue;
            };
            macro_rules! merge {
                ($dst:ident,$src:ident,$($key:ident),*)=>{$(
                    if $src.$key.is_some() && ($dst.$key.is_none() || self.preferred(concat!("theme.",stringify!($key)),i)){
                        $dst.$key=$src.$key.clone();
                    }
                )*};
            }
            merge!(
                out,
                a,
                accent,
                sidebar,
                canvas,
                sidebar_width,
                tile_width,
                radius,
                heading
            );
            if let Some(s) = a.style.as_ref() {
                merge!(style, s, font, gap, shadow, material, motion, duration);
                for (slot, blocks) in &s.slots {
                    if !style.slots.contains_key(slot) || self.preferred(slot, i) {
                        let mut cells = blocks.clone();
                        for b in &mut cells {
                            scope_action(b, &p.info.id)
                        }
                        style.slots.insert(slot.clone(), cells);
                    }
                }
            }
        }
        out.style = Some(Box::new(style));
        out
    }
}

/// Choose foreground contrast independently on the two native surfaces.
pub(super) fn dark(v: u32) -> bool {
    let channel = |n: u32| {
        let c = (n & 255) as f32 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(v >> 16) + 0.7152 * channel(v >> 8) + 0.0722 * channel(v) < 0.18
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fields_merge_without_dropping_slot_owners() {
        let plugin = |id: &str, accent: Option<u32>, radius: Option<u16>| Plugin {
            info: plugins::Manifest {
                id: id.into(),
                appearance: Some(plugins::Appearance {
                    accent,
                    radius,
                    ..Default::default()
                }),
                ..Default::default()
            },
            enabled: true,
            dir: Default::default(),
            problem: String::new(),
        };
        let items = [
            plugin("nav", None, None),
            plugin("blue", Some(33), None),
            plugin("curve", None, Some(10)),
        ];
        let plan = Plan::compile(&items);
        assert!(plan.conflicts.is_empty());
        let merged = plan.appearance(&items);
        assert_eq!((merged.accent, merged.radius), (Some(33), Some(10)));
        let pair = [
            plugin("first", Some(1), Some(6)),
            plugin("second", Some(2), Some(12)),
        ];
        let plan = Plan {
            conflicts: vec![
                ("theme.accent".into(), vec![1, 0]),
                ("theme.radius".into(), vec![0, 1]),
            ],
            ..Default::default()
        };
        let mixed = plan.appearance(&pair);
        assert_eq!((mixed.accent, mixed.radius), (Some(2), Some(6)));
    }
}
