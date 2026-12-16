//! One library pass after import. Stop promptly when a new scan supersedes it.
use super::*;
use side_b::lyrics;
fn paused() -> std::path::PathBuf {
    home().join("pause-lyrics")
}
pub fn toggle(u: &Studio, a: &mut App) {
    if u.get_fetching_lyrics() {
        lyrics::restart_batch();
        u.set_fetching_lyrics(false);
        u.set_fetch_count("".into());
        let saved = std::fs::write(paused(), b"paused").is_ok();
        u.set_status(
            if saved {
                "已暂停自动匹配，点击歌词缓存旁的下载按钮可继续"
            } else {
                "本轮已停止，暂停设置写入失败"
            }
            .into(),
        );
    } else {
        if paused().exists() && std::fs::remove_file(paused()).is_err() {
            u.set_status("无法恢复自动匹配，请检查用户目录权限".into());
            return;
        }
        schedule(u, a, true);
    }
}
pub fn schedule(u: &Studio, a: &App, manual: bool) {
    let epoch = lyrics::restart_batch();
    u.set_fetching_lyrics(false);
    u.set_fetch_count("".into());
    if paused().exists() {
        return;
    }
    if !lyrics::batch_ready() {
        if manual {
            u.set_status("请在设置中启用 JavaScript 和 LRCLIB 同步歌词，并授权 lrclib.net".into())
        }
        return;
    }
    let tracks: Vec<_> =
        a.d.tracks
            .iter()
            .filter(|t| !t.offline && !a.d.s.lyric_files.contains_key(&t.path))
            .cloned()
            .collect();
    if tracks.is_empty() {
        if manual {
            u.set_status("没有需要匹配的歌曲".into())
        }
        return;
    }
    let dir = a.d.s.lyric_directory.clone();
    let weak = u.as_weak();
    u.set_fetching_lyrics(true);
    u.set_fetch_count("0%".into());
    if manual {
        u.set_status("".into())
    }
    std::thread::spawn(move || {
        let wait = |millis| {
            std::thread::sleep(Duration::from_millis(millis));
            lyrics::current_batch(epoch)
        };
        if !manual && !wait(1200) {
            return;
        }
        let total = tracks.len();
        let mut ready = 0;
        let mut previous = 0;
        let mut deferred = false;
        for (i, track) in tracks.iter().enumerate() {
            if !lyrics::current_batch(epoch) {
                return;
            }
            if !lyrics::batch_ready() {
                break;
            }
            if lyrics::pending(track) {
                let delay = lyrics::batch_wait();
                if delay > 90 {
                    deferred = true;
                    break;
                }
                for _ in 0..delay {
                    if !wait(1000) {
                        return;
                    }
                }
                if !wait(1000) {
                    return;
                }
                if lyrics::prefetch(track, &dir, epoch) {
                    ready += 1
                }
            }
            let percent = (i + 1) * 100 / total;
            if percent != previous {
                previous = percent;
                let _ = weak.upgrade_in_event_loop(move |u| {
                    if lyrics::current_batch(epoch) {
                        u.set_fetch_count(format!("{percent}%").into())
                    }
                });
            }
        }
        let _=weak.upgrade_in_event_loop(move |u|{
            if !lyrics::current_batch(epoch){return}
            u.set_fetching_lyrics(false);
            u.set_fetch_count("".into());
            if manual || deferred{
                u.set_status(if deferred{"歌词服务限流，稍后可继续匹配".into()}else{format!("已检查 {total} 首，跳过已有缓存及近期未匹配的歌曲，本轮找到 {ready} 首时间轴").into()});
            }
        });
    });
}
