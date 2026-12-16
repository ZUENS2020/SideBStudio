use super::{Studio, github, platform};
use slint::ComponentHandle;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/ZUENS2020/SideBStudio/releases/latest";

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(serde::Deserialize)]
struct Asset {
    name: String,
}

fn version(input: &str) -> Option<[u64; 3]> {
    let mut parts = input.split('.');
    let mut result = [0; 3];
    for n in &mut result {
        let part = parts.next()?;
        *n = part.parse().ok()?;
        if part != n.to_string() {
            return None;
        }
    }
    parts.next().is_none().then_some(result)
}

fn check(bytes: &[u8], installed: &str) -> Option<Option<String>> {
    let r: Release = serde_json::from_slice(bytes).ok()?;
    if r.draft || r.prerelease || !r.assets.iter().any(|a| a.name == "SideB-Setup-x64.exe") {
        return None;
    }
    let remote = version(r.tag_name.strip_prefix('v')?)?;
    Some((remote > version(installed)?).then_some(r.tag_name))
}

pub fn bind(u: &Studio) {
    u.set_app_version(VERSION.into());
    let weak = u.as_weak();
    u.on_check_update(move || {
        let Some(u) = weak.upgrade() else { return };
        if u.get_checking_update() {
            return;
        }
        u.set_checking_update(true);
        u.set_available_tag("".into());
        u.set_update_message("正在检查…".into());
        let w = u.as_weak();
        std::thread::spawn(move || {
            let result = github::fetch(LATEST, 1024 * 1024, "12")
                .ok()
                .and_then(|b| check(&b, VERSION));
            let _ = w.upgrade_in_event_loop(move |u| {
                u.set_checking_update(false);
                match result {
                    Some(Some(tag)) => {
                        u.set_update_message(format!("发现新版 {tag}").into());
                        u.set_available_tag(tag.into());
                    }
                    Some(None) => u.set_update_message("已是最新版本".into()),
                    None => u.set_update_message("检查失败，请重试".into()),
                }
            });
        });
    });
    let weak = u.as_weak();
    u.on_open_release(move || {
        let Some(u) = weak.upgrade() else { return };
        let tag = u.get_available_tag();
        if tag.strip_prefix('v').and_then(version).is_none() {
            return;
        }
        let url = format!("https://github.com/ZUENS2020/SideBStudio/releases/tag/{tag}");
        #[cfg(windows)]
        let cmd = "explorer.exe";
        #[cfg(target_os = "macos")]
        let cmd = "open";
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let cmd = "xdg-open";
        if platform::command(cmd).arg(url).spawn().is_err() {
            u.set_update_message("无法打开发布页".into());
        }
        u.set_available_tag("".into());
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_stable_windows_only() {
        let run = |tag: &str, draft: bool, prerelease: bool, name: &str| {
            let value = serde_json::json!({"tag_name":tag,"draft":draft,"prerelease":prerelease,"assets":[{"name":name}]});
            check(&serde_json::to_vec(&value).unwrap(), "0.7.0")
        };
        let exe = "SideB-Setup-x64.exe";
        assert_eq!(
            run("v0.10.0", false, false, exe),
            Some(Some("v0.10.0".into()))
        );
        assert_eq!(run("v0.7.0", false, false, exe), Some(None));
        assert_eq!(run("v0.6.9", false, false, exe), Some(None));
        assert!(run("v1.0.0", true, false, exe).is_none());
        assert!(run("v1.0.0", false, true, exe).is_none());
        assert!(run("v1.0.0", false, false, "src.zip").is_none());
        for t in [
            "v1.0.0/evil",
            "v1.0.0-beta",
            "v01.0.0",
            "1.0.0",
            "v1.0",
            "v1.2.3.4",
        ] {
            assert!(run(t, false, false, exe).is_none());
        }
        assert!(check(b"{}", "0.7.0").is_none());
    }
}
