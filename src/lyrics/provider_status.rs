//! Only rate limits are persisted. Empty results and transport failures can
//! be retried on replay. No timer or background retry task is needed.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
struct Retry {
    until: u64,
    delay: u64,
}

fn previous(path: &Path) -> Option<Retry> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Marker {
        Current(Retry),
        Timestamp(u64),
    }
    read(path).map(|m| match m {
        Marker::Current(r) => r,
        Marker::Timestamp(until) => Retry { until, delay: 0 },
    })
}

pub(super) fn remaining(path: &Path, time: u64) -> u64 {
    previous(path).map_or(0, |r| r.until.saturating_sub(time))
}

pub(super) fn cooldown(path: &Path) -> bool {
    remaining(path, now()) > 0
}

pub(super) fn waiting(path: &Path) -> String {
    format!("来源请求频繁，{} 秒后可重试", remaining(path, now()).max(1))
}

fn defer(path: &Path, time: u64, hint: u64) -> std::io::Result<()> {
    let delay = if hint > 0 {
        hint.min(86400)
    } else {
        previous(path)
            .filter(|p| time.saturating_sub(p.until) < 3600)
            .map_or(60, |p| p.delay.saturating_mul(2).clamp(60, 3600))
    };
    platform::save_json(
        path,
        &Retry {
            until: time.saturating_add(delay),
            delay,
        },
    )
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Status {
    reason: String,
    retry_after: Option<u64>,
    missing: bool,
}

pub(super) fn response(raw: &[u8], wait: &Path, notice: &mut String) -> Option<Bundle> {
    if let Ok(bundle) = serde_json::from_slice::<Bundle>(raw) {
        if cacheable(&bundle) {
            let _ = fs::remove_file(wait);
            return Some(bundle);
        }
        *notice = "歌词时间轴无效，已保留原歌词".into();
        return None;
    }
    let status = serde_json::from_slice::<Status>(raw).unwrap_or_default();
    if status.reason == "throttled" || status.retry_after.is_some() {
        *notice = if defer(wait, now(), status.retry_after.unwrap_or_default()).is_ok() {
            waiting(wait)
        } else {
            "来源请求频繁，无法保存等待时间".into()
        };
        return None;
    }
    let _ = fs::remove_file(wait);
    let message = match status.reason.as_str() {
        "unauthorized" => "请在插件设置中授权歌词来源",
        "network" => "网络异常，下次播放重试",
        "invalid_response" => "歌词来源返回异常",
        "invalid_timeline" => "歌词时间轴无效，已保留原歌词",
        "missing_translation" => "暂无匹配译文，已保留原文",
        _ if status.missing => "没有找到可信的时间轴",
        _ => "在线歌词暂不可用，已保留原歌词",
    };
    *notice = message.into();
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limits_expire_and_back_off_across_songs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("marker");
        defer(&path, 100, 0).unwrap();
        assert_eq!(remaining(&path, 159), 1);
        assert_eq!(remaining(&path, 160), 0);
        defer(&path, 160, 0).unwrap();
        assert_eq!(remaining(&path, 160), 120);
        defer(&path, 280, 21).unwrap();
        assert_eq!(remaining(&path, 281), 20);
        defer(&path, 5000, 0).unwrap();
        assert_eq!(remaining(&path, 5000), 60);
        let mut time = 5060;
        for _ in 0..12 {
            defer(&path, time, 0).unwrap();
            let delay = remaining(&path, time);
            assert!(delay <= 3600);
            time += delay;
        }
        assert_eq!(previous(&path).unwrap().delay, 3600);
    }

    #[test]
    fn genuine_miss_and_errors_are_not_cached() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cooldown.json");
        let mut notice = String::new();
        for (raw, hint) in [
            (r#"{"missing":true}"#, "没有找到"),
            (r#"{"reason":"invalid_timeline"}"#, "时间轴无效"),
            (r#"{"reason":"network"}"#, "网络异常"),
            (r#"{"reason":"invalid_response"}"#, "返回异常"),
            (r#"{"reason":"missing_translation"}"#, "译文"),
            (r#"{"reason":"unauthorized"}"#, "授权"),
        ] {
            assert!(response(raw.as_bytes(), &path, &mut notice).is_none());
            assert!(notice.contains(hint));
            assert!(!path.exists());
        }
        assert!(response(br#"{"reason":"throttled"}"#, &path, &mut notice).is_none());
        assert!(cooldown(&path));
        let mut bundle = Bundle::default();
        bundle.sheet.cues.push(Cue {
            start: 1.,
            end: 2.,
            text: "test".into(),
            ..Default::default()
        });
        assert!(response(&serde_json::to_vec(&bundle).unwrap(), &path, &mut notice).is_some());
        assert!(!path.exists());
    }
}
