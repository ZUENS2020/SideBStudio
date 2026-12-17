use super::{media, platform};
use std::{
    io::Read,
    process::{ChildStdout, Stdio},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug)]
struct Failure {
    code: i32,
    http: u16,
}

impl Failure {
    fn transient(self) -> bool {
        // DNS, connection, partial transfer, timeout, reset, HTTP/2 stream.
        matches!(self.code, 5 | 6 | 7 | 16 | 18 | 28 | 52 | 55 | 56 | 92)
            || (self.code == 22 && matches!(self.http, 408 | 500 | 502 | 503 | 504))
    }

    fn message(self) -> String {
        match self.code {
            5 | 6 => "域名解析失败".into(),
            7 => "无法连接下载服务器".into(),
            18 | 52 | 55 | 56 | 92 => "连接中断，未能完整下载".into(),
            22 => format!("服务器返回 HTTP {}", self.http),
            28 => "连接或传输超时".into(),
            60 => "服务器证书校验失败".into(),
            63 => "文件超过大小限制".into(),
            code => format!("下载失败（curl {code}）"),
        }
    }
}

// Never let curl retry into the same stdout pipe. A failed attempt may have
// already delivered part of the binary. Each attempt gets a fresh consumer.
fn retry<T>(
    budget: Duration,
    mut attempt: impl FnMut(u64) -> media::Result<Result<T, Failure>>,
) -> media::Result<T> {
    let start = Instant::now();
    for delay in [300, 900, 0] {
        let remaining = budget.saturating_sub(start.elapsed()).as_secs().max(1);
        match attempt(remaining)? {
            Ok(value) => return Ok(value),
            Err(e) => {
                let wait = Duration::from_millis(delay);
                if delay == 0
                    || !e.transient()
                    || budget.saturating_sub(start.elapsed()) <= wait + Duration::from_secs(1)
                {
                    return Err(e.message().into());
                }
                std::thread::sleep(wait);
            }
        }
    }
    unreachable!()
}

pub fn transfer<T>(
    url: &str,
    limit: u64,
    seconds: u64,
    mut consume: impl FnMut(ChildStdout) -> media::Result<T>,
) -> media::Result<T> {
    #[cfg(windows)]
    let curl = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("找不到系统目录")?)
        .join("System32/curl.exe");
    #[cfg(not(windows))]
    let curl = "curl";
    retry(Duration::from_secs(seconds), |remaining| {
        let mut child = platform::command(&curl)
            .args([
                "-qfsL",
                "--max-redirs",
                "4",
                "--proto-redir",
                "=https",
                "--proto",
                "=https",
                "--connect-timeout",
                "12",
                "--max-time",
                &remaining.to_string(),
                "--max-filesize",
                &limit.to_string(),
                "--write-out",
                "%{stderr}%{http_code}",
                url,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("无法启动系统 curl · {e}"))?;
        let result = consume(child.stdout.take().unwrap());
        let output = child.wait_with_output()?;
        if output.status.success() {
            // A complete response that fails local verification is final.
            return result.map(Ok);
        }
        let code = output.status.code().unwrap_or(-1);
        if code == 23 && result.is_err() {
            return result.map(Ok);
        }
        let http = std::str::from_utf8(&output.stderr)
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        Ok(Err(Failure { code, http }))
    })
}

pub fn fetch(url: &str, limit: u64, seconds: u64) -> media::Result<Vec<u8>> {
    transfer(url, limit, seconds, |pipe| {
        let mut bytes = Vec::new();
        pipe.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.is_empty() || bytes.len() as u64 > limit {
            return Err("GitHub 返回的数据长度无效".into());
        }
        Ok(bytes)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_timeout_and_incomplete_transfer_retry_cleanly() {
        let mut calls = 0;
        let result = retry(Duration::from_secs(30), |_| {
            calls += 1;
            Ok(match calls {
                1 => Err(Failure {
                    code: 28,
                    http: 302,
                }),
                2 => Err(Failure {
                    code: 18,
                    http: 200,
                }),
                _ => Ok("complete"),
            })
        })
        .unwrap();
        assert_eq!((calls, result), (3, "complete"));
    }

    #[test]
    fn permanent_and_integrity_errors_stop_immediately() {
        for (code, http) in [(22, 404), (22, 403), (60, 0), (63, 200), (0, 200)] {
            let mut calls = 0;
            let result = retry::<()>(Duration::from_secs(30), |_| {
                calls += 1;
                if code == 0 {
                    return Err("校验失败".into());
                }
                Ok(Err(Failure { code, http }))
            });
            assert!(result.is_err());
            assert_eq!(calls, 1);
        }
    }
}
