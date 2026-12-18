//! Manual, offline scripts. Inputs are metadata only. No paths or commands from stdout.
use crate::plugins::Kind;
use crate::{deck::Deck, media::Result};
use serde::Deserialize;
use std::sync::atomic::Ordering;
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
fn title(p: &crate::plugins::Plugin) -> String {
    format!("{}  ·  {}", p.info.name, p.info.id)
}
pub fn available() -> Vec<String> {
    let mut names = Vec::new();
    names.extend(
        crate::plugins::current()
            .iter()
            .filter(|p| p.active() && p.info.kind == Kind::JsCommand)
            .map(title),
    );
    names
}
pub fn context(d: &Deck) -> String {
    serde_json::json!({"api":2,"track":d.preview().map(|i|{let t=&d.tracks[i];serde_json::json!({"title":t.title,"artist":t.artist,"album":t.album,"seconds":t.seconds})}),"eq":d.s.eq}).to_string()
}
pub fn run(name: &str, context: &str) -> std::result::Result<Reply, String> {
    inner(name, context).map_err(|e| e.to_string())
}
fn inner(name: &str, context: &str) -> Result<Reply> {
    let current = crate::plugins::current();
    if let Some(addon) = current
        .iter()
        .find(|p| p.active() && p.info.kind == Kind::JsCommand && title(p) == name)
    {
        let worker = addon
            .info
            .javascript(&current)
            .ok_or("请先启用 JavaScript 引擎")?;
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
    Err("未找到已启用的 JavaScript 命令".into())
}
#[test]
fn validate() {
    assert!(run("flat.py", "{}").is_err());
    assert!(
        serde_json::from_str::<Reply>(r#"{"message":"x","url":"https://example.com"}"#).is_err()
    )
}
