//! Manual, offline scripts. Inputs are metadata only. No paths or commands from stdout.
use crate::{deck::Deck, media::Result};
use serde::Deserialize;
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    sync::atomic::Ordering,
};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    pub message: String,
    pub search: Option<String>,
    pub eq: Option<[i32; 10]>,
}
impl Reply {
    pub fn apply(self, d: &mut Deck) -> Result<()> {
        if self.message.len() > 256
            || self.search.as_ref().is_some_and(|s| s.len() > 256)
            || self
                .eq
                .is_some_and(|g| g.iter().any(|v| !(-12..=12).contains(v)))
        {
            return Err("脚本输出超出允许范围".into());
        }
        if let Some(s) = self.search {
            d.query = s;
            d.focus = 0;
            d.refresh()
        }
        if let Some(eq) = self.eq {
            d.s.eq = eq;
            for (g, v) in d.gains.iter().zip(eq) {
                g.store(v, Ordering::Relaxed)
            }
        }
        d.error = self.message;
        Ok(())
    }
}
fn user_scripts() -> PathBuf {
    crate::platform::home().join("scripts")
}
fn title(p: &crate::plugins::Plugin) -> String {
    format!("{}  ·  {}", p.info.name, p.info.id)
}
pub fn available() -> Vec<String> {
    let mut names = local_scripts();
    names.extend(
        crate::plugins::current()
            .iter()
            .filter(|p| p.active() && p.info.kind == "js-command")
            .map(title),
    );
    names
}
fn local_scripts() -> Vec<String> {
    let Some(plugin) = crate::plugins::by_kind("scripts") else {
        return vec![];
    };
    let mut list: Vec<_> = [user_scripts(), plugin.dir.join("scripts")]
        .into_iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|s| valid(s))
        .collect();
    list.sort();
    list.dedup();
    list
}
fn valid(name: &str) -> bool {
    let Some((id, ext)) = name.rsplit_once('.') else {
        return false;
    };
    matches!(ext, "js" | "py")
        && (1..=40).contains(&id.len())
        && id
            .bytes()
            .all(|v| v.is_ascii_lowercase() || v.is_ascii_digit() || v == b'-')
}
pub fn context(d: &Deck) -> String {
    serde_json::json!({"api":1,"track":d.preview().map(|i|{let t=&d.tracks[i];serde_json::json!({"title":t.title,"artist":t.artist,"album":t.album,"seconds":t.seconds})}),"eq":d.s.eq}).to_string()
}
pub fn run(name: &str, context: &str) -> std::result::Result<Reply, String> {
    inner(name, context).map_err(|e| e.to_string())
}
fn inner(name: &str, context: &str) -> Result<Reply> {
    if let Some(addon) = crate::plugins::current()
        .iter()
        .find(|p| p.active() && p.info.kind == "js-command" && title(p) == name)
    {
        let worker = crate::plugins::by_kind("javascript").ok_or("请先启用 JavaScript 引擎")?;
        let input: serde_json::Value = serde_json::from_str(context)?;
        let request = serde_json::json!({"source":addon.script_text()?,"input":input,"grants":addon.grants()});
        let raw = worker.request(
            &["run"],
            serde_json::to_vec(&request)?,
            8192,
            std::time::Duration::from_secs(10),
        )?;
        return Ok(serde_json::from_slice(&raw)?);
    }
    if !valid(name) {
        return Err("脚本标识无效".into());
    }
    let (id, ext) = name.rsplit_once('.').unwrap();
    let plugin = crate::plugins::by_kind("scripts").ok_or("尚未启用脚本插件")?;
    let base = &plugin.dir;
    let user = user_scripts().join(name);
    let script = if user.is_file() {
        user
    } else {
        base.join("scripts").join(name)
    };
    if script.metadata()?.len() > 65536 {
        return Err("脚本大于 64 KiB".into());
    }
    let source = std::fs::read_to_string(script)?;
    let data = serde_json::to_string(context)?;
    let (kind, exe, code) = if ext == "py" {
        (
            "python",
            base.join("python/python.exe"),
            format!("import json\nsideb=json.loads({data})\n{source}\n"),
        )
    } else {
        (
            "js",
            Path::new(r"C:\Program Files\nodejs\node.exe").to_path_buf(),
            format!("const sideb=JSON.parse({data});\n{source}\n"),
        )
    };
    if !exe.is_file() {
        return Err("缺少本地脚本运行时".into());
    }
    let mut p = plugin
        .command()?
        .args([kind, id])
        .arg(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = p.stdin.take().unwrap();
    std::thread::spawn(move || {
        let _ = input.write_all(code.as_bytes());
    });
    let mut output = vec![];
    p.stdout
        .take()
        .unwrap()
        .take(8193)
        .read_to_end(&mut output)?;
    let status = p.wait()?;
    if !status.success() || output.len() > 8192 {
        return Err(format!("脚本失败或超时 ({status})").into());
    }
    Ok(serde_json::from_slice(&output)?)
}
#[test]
fn validate() {
    assert!(!valid("../x.py"));
    assert!(!valid("x.cmd"));
    assert!(valid("flat.py"));
    assert!(
        serde_json::from_str::<Reply>(r#"{"message":"x","url":"https://example.com"}"#).is_err()
    )
}
