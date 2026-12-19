//! Shortcut slots alternate between application and system bindings.
use super::*;
use serde::{Deserialize, Serialize};
use std::rc::Rc;
#[derive(Clone, Serialize, Deserialize)]
struct Settings {
    global: bool,
    media: bool,
    bindings: [String; 18],
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    custom: std::collections::BTreeMap<String, [String; 2]>,
    #[serde(skip)]
    active: Vec<String>,
    #[serde(skip)]
    collisions: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            global: cfg!(windows),
            media: false,
            custom: Default::default(),
            active: vec![],
            collisions: vec![],
            bindings: [
                "Space",
                "Ctrl+Alt+K",
                "Left",
                "Ctrl+Alt+J",
                "Right",
                "Ctrl+Alt+L",
                "Ctrl+Up",
                "",
                "Ctrl+Down",
                "",
                "Ctrl+M",
                "",
                "Ctrl+L",
                "",
                "Ctrl+D",
                "",
                "Ctrl+T",
                "",
            ]
            .map(String::from),
        }
    }
}

fn chord(text: &str, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    use slint::platform::Key;
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let mut key = String::new();
    if ctrl {
        key.push_str("Ctrl+")
    }
    if alt {
        key.push_str("Alt+")
    }
    if shift {
        key.push_str("Shift+")
    }
    if c.is_ascii_alphanumeric() {
        key.push(c.to_ascii_uppercase())
    } else if c == ' ' {
        key.push_str("Space")
    } else {
        let (_, name) = [
            (Key::LeftArrow, "Left"),
            (Key::RightArrow, "Right"),
            (Key::UpArrow, "Up"),
            (Key::DownArrow, "Down"),
            (Key::F1, "F1"),
            (Key::F2, "F2"),
            (Key::F3, "F3"),
            (Key::F4, "F4"),
            (Key::F5, "F5"),
            (Key::F6, "F6"),
            (Key::F7, "F7"),
            (Key::F8, "F8"),
            (Key::F9, "F9"),
            (Key::F10, "F10"),
            (Key::F11, "F11"),
            (Key::F12, "F12"),
        ]
        .into_iter()
        .find(|(k, _)| char::from(*k) == c)?;
        key.push_str(name);
    }
    Some(key)
}

impl Settings {
    // Rebuild dynamic slots by stable package.command ID. User overrides win
    // over defaults, including the deliberately empty binding.
    fn prepare(&mut self) {
        let commands = actions::all();
        self.active.clear();
        self.collisions.clear();
        self.active.extend(self.bindings.iter().cloned());
        self.active
            .resize(self.bindings.len() + commands.len() * 2, String::new());
        let mut used = self
            .bindings
            .iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<std::collections::HashSet<_>>();
        for saved in [true, false] {
            for (i, e) in commands.iter().enumerate() {
                let stored = self.custom.get(&e.key);
                if stored.is_some() != saved {
                    continue;
                }
                let pair = stored
                    .map(|s| [s[0].as_str(), s[1].as_str()])
                    .unwrap_or([&e.spec.shortcut, ""]);
                for (side, key) in pair.into_iter().enumerate() {
                    if key.is_empty() {
                        continue;
                    }
                    if reserved(key) || !used.insert(key.to_string()) {
                        self.collisions.push(format!("{} · {}", e.spec.title, key));
                    } else {
                        self.active[self.bindings.len() + i * 2 + side] = key.to_string();
                    }
                }
            }
        }
    }
    fn bind(&mut self, slot: usize, key: String) -> Result<(), &'static str> {
        if !key.is_empty() {
            if slot % 2 == 1 && !key.contains("Ctrl+") && !key.contains("Alt+") {
                return Err("全局快捷键需要包含 Ctrl 或 Alt");
            }
            if reserved(&key) {
                return Err("此键位已用于导航或选择");
            }
            self.prepare();
            if self
                .active
                .iter()
                .enumerate()
                .any(|(i, k)| i != slot && k == &key)
            {
                return Err("该快捷键已分配，请先清除原键位");
            }
        }
        if let Some(b) = self.bindings.get_mut(slot) {
            *b = key;
        } else {
            let index = (slot - self.bindings.len()) / 2;
            let commands = actions::all();
            let cmd = commands.get(index).ok_or("命令已停用")?;
            self.prepare();
            let first = slot - slot % 2;
            let pair = self
                .custom
                .entry(cmd.key.clone())
                .or_insert_with(|| [self.active[first].clone(), self.active[first + 1].clone()]);
            pair[slot % 2] = key;
        }
        Ok(())
    }
}

fn reserved(key: &str) -> bool {
    matches!(key, "Ctrl+A" | "Up" | "Down" | "L" | "F" | "Alt+F4" | "F11")
}
fn run(u: &Studio, index: usize) {
    if index == usize::MAX {
        actions::run(u, "stop")
    } else if let Some((key, _)) = actions::CORE.get(index) {
        actions::run(u, key)
    } else if let Some(e) = actions::all().get(index - actions::CORE.len()) {
        actions::run(u, &e.key)
    }
}

#[derive(Default)]
struct SystemKeys {
    #[cfg(windows)]
    manager: Option<global_hotkey::GlobalHotKeyManager>,
    #[cfg(windows)]
    active: Vec<(global_hotkey::hotkey::HotKey, usize)>,
}

impl SystemKeys {
    #[cfg(windows)]
    fn install(&mut self, s: &Settings) -> Vec<String> {
        let mut failed = Vec::new();
        if self.manager.is_none() && (s.global || s.media) {
            self.manager = global_hotkey::GlobalHotKeyManager::new().ok();
        }
        let manager = self.manager.as_ref();
        if let Some(m) = manager {
            for (key, _) in self.active.drain(..) {
                let _ = m.unregister(key);
            }
        }
        let mut register = |name: &str, action: usize| {
            if let Some(m) = manager
                && let Ok(key) = name.parse()
                && m.register(key).is_ok()
            {
                self.active.push((key, action));
            } else {
                failed.push(name.to_owned())
            }
        };
        if s.global {
            for (i, pair) in s.active.as_chunks::<2>().0.iter().enumerate() {
                if !pair[1].is_empty() {
                    register(&pair[1], i);
                }
            }
        }
        if s.media {
            for (name, i) in [
                ("MediaPlayPause", 0),
                ("MediaTrackPrevious", 1),
                ("MediaTrackNext", 2),
                ("MediaStop", usize::MAX),
            ] {
                register(name, i)
            }
        }
        failed
    }
    #[cfg(not(windows))]
    fn install(&mut self, _: &Settings) -> Vec<String> {
        Vec::new()
    }
}

struct Controller {
    settings: Settings,
    system: SystemKeys,
    test: bool,
}
impl Controller {
    fn refresh(&mut self, u: &Studio) {
        self.settings.prepare();
        let s = &self.settings;
        let names = actions::CORE
            .iter()
            .map(|(_, title)| slint::SharedString::from(*title))
            .chain(actions::all().iter().map(|e| e.name.as_str().into()))
            .collect::<Vec<_>>();
        u.set_key_names(ModelRc::new(VecModel::from(names)));
        let failures = if self.test {
            Vec::new()
        } else {
            self.system.install(s)
        };
        let mut labels = Vec::new();
        for key in &s.active {
            let label = if key.is_empty() {
                "—".to_string()
            } else {
                key.replace("Space", "空格")
                    .replace("Left", "←")
                    .replace("Right", "→")
                    .replace("Up", "↑")
                    .replace("Down", "↓")
                    .replace("+", " + ")
            };
            labels.push(slint::SharedString::from(if failures.contains(key) {
                format!("⚠ {label}")
            } else {
                label
            }));
        }
        u.set_key_labels(ModelRc::new(VecModel::from(labels)));
        u.set_global_keys(s.global);
        u.set_media_keys(s.media);
        u.set_key_note(if !s.collisions.is_empty() {
            format!("键位已占用，请重设 {}", s.collisions.join("、")).into()
        } else if failures.is_empty() {
            "".into()
        } else {
            format!("未能注册，可能已被占用：{}", failures.join("、")).into()
        });
    }
    fn save(&mut self, u: &Studio, next: Settings) {
        if platform::save_json(&home().join("shortcuts.json"), &next).is_err() {
            u.set_key_note("无法保存快捷键设置".into());
            return;
        }
        self.settings = next;
        u.set_recording(-1);
        self.refresh(u);
    }
    fn configure(&mut self, u: &Studio, i: i32) {
        let mut next = self.settings.clone();
        match i {
            -1 => next.global = !next.global,
            -2 => next.media = !next.media,
            -3 => next = Settings::default(),
            -4 if u.get_recording() >= 0 => {
                let _ = next.bind(u.get_recording() as usize, String::new());
            }
            i if i >= 0 && (i as usize) < next.active.len() => {
                u.set_key_note("".into());
                u.set_recording(if u.get_recording() == i { -1 } else { i });
                return;
            }
            _ => return,
        }
        self.save(u, next);
    }
}
pub(super) fn connect(u: &Studio, test: bool) {
    let settings = std::fs::read(home().join("shortcuts.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let state = Rc::new(RefCell::new(Controller {
        settings,
        system: SystemKeys::default(),
        test,
    }));
    state.borrow_mut().refresh(u);
    let weak = u.as_weak();
    let refresh = state.clone();
    let target = u.as_weak();
    u.on_refresh_keys(move || {
        if let Some(u) = target.upgrade() {
            refresh.borrow_mut().refresh(&u)
        }
    });
    let config = state.clone();
    u.on_configure_key(move |i| {
        if let Some(u) = weak.upgrade() {
            config.borrow_mut().configure(&u, i)
        }
    });
    #[cfg(windows)]
    if !test {
        use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
        let weak = u.as_weak();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                let _ = weak.upgrade_in_event_loop(move |u| u.invoke_system_key(event.id as i32));
            }
        }));
        let weak = u.as_weak();
        let system = state.clone();
        u.on_system_key(move |id| {
            let Some(u) = weak.upgrade() else { return };
            let action = system
                .borrow()
                .system
                .active
                .iter()
                .find(|(key, _)| key.id() == id as u32)
                .map(|(_, i)| *i);
            if let Some(action) = action {
                if u.get_recording() < 0 {
                    run(&u, action)
                } else {
                    u.set_key_note("该快捷键已在使用".into())
                }
            }
        });
    }
    let weak = u.as_weak();
    u.on_shortcut(move |text, ctrl, alt, shift, repeat| {
        let Some(u) = weak.upgrade() else {
            return false;
        };
        let Some(key) = chord(&text, ctrl, alt, shift) else {
            return false;
        };
        let slot = u.get_recording();
        if slot >= 0 {
            if !repeat {
                let mut next = state.borrow().settings.clone();
                match next.bind(slot as usize, key) {
                    Ok(()) => state.borrow_mut().save(&u, next),
                    Err(msg) => u.set_key_note(msg.into()),
                }
            }
            return true;
        }
        let action = state
            .borrow()
            .settings
            .active
            .as_chunks::<2>()
            .0
            .iter()
            .position(|pair| pair[0] == key);
        if let Some(i) = action {
            if !repeat || matches!(i, 3 | 4) {
                run(&u, i)
            }
            return true;
        }
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overrides_are_unique_and_persist_after_clearing() {
        let mut s = Settings::default();
        let q = chord("q", true, true, false).unwrap();
        s.bind(1, q.clone()).unwrap();
        assert!(s.bind(0, q.clone()).is_err());
        assert_eq!(s.bindings[0], "Space");
        s.bind(1, String::new()).unwrap();
        s.bind(0, q.clone()).unwrap();
        let loaded: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(loaded.bindings[0], q);
        assert_eq!(loaded.bindings[1], "");
    }
    #[test]
    fn reserve_navigation_and_avoid_global_typing_keys() {
        let mut s = Settings::default();
        for key in ["Up", "Down", "F11", "Ctrl+A", "Alt+F4"] {
            assert!(s.bind(0, key.into()).is_err());
        }
        for key in ["Q", "Space", "Shift+Q"] {
            assert!(s.bind(1, key.into()).is_err());
        }
        assert_eq!(chord(" ", false, false, false).as_deref(), Some("Space"));
        assert_eq!(chord("M", true, false, false).as_deref(), Some("Ctrl+M"));
        assert!(chord("abc", true, false, false).is_none());
    }
    #[cfg(windows)]
    #[test]
    fn windows_can_parse_default_bindings_and_media_keys() {
        let s = Settings::default();
        for name in s
            .bindings
            .iter()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .chain([
                "MediaPlayPause",
                "MediaTrackPrevious",
                "MediaTrackNext",
                "MediaStop",
            ])
        {
            assert!(
                name.parse::<global_hotkey::hotkey::HotKey>().is_ok(),
                "{name}"
            );
        }
    }
}
