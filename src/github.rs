use super::{media, platform};
use std::{io::Read, process::Stdio};

pub fn fetch(url: &str, limit: u64, timeout: &str) -> media::Result<Vec<u8>> {
    #[cfg(windows)]
    let curl = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("找不到系统目录")?)
        .join("System32/curl.exe");
    #[cfg(not(windows))]
    let curl = "curl";
    let mut child = platform::command(curl)
        .args([
            "-q",
            "--fail",
            "--location",
            "--max-redirs",
            "4",
            "--proto-redir",
            "=https",
            "--silent",
            "--proto",
            "=https",
            "--connect-timeout",
            "8",
            "--max-time",
            timeout,
            "--max-filesize",
            &limit.to_string(),
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("无法启动系统 curl · {e}"))?;
    let mut bytes = vec![];
    let result = child
        .stdout
        .take()
        .unwrap()
        .take(limit + 1)
        .read_to_end(&mut bytes);
    if bytes.len() as u64 > limit || result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    if !status.success() || bytes.is_empty() || bytes.len() as u64 > limit {
        return Err("无法读取 GitHub 数据，请检查网络后重试".into());
    }
    Ok(bytes)
}
