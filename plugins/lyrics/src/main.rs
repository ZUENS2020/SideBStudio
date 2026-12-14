//! Local lyric worker. Only parses adjacent files, an optional user-selected
//! export folder, and the track's own tags. No network access.
use lofty::{
    file::{AudioFile, TaggedFileExt},
    id3::v2::{Frame, SyncTextContentType, SynchronizedTextFrame, TimestampFormat},
};
use lyric_api::{Bundle, Lookup, Sheet};
use lyric_format::{file, locate::candidates, parse};
use std::{io::Read, path::Path};

fn stamp(ms: u32) -> String {
    format!("{:02}:{:02}.{:03}", ms / 60000, ms / 1000 % 60, ms % 1000)
}
fn synchronized(segments: &[(u32, String)]) -> Option<Sheet> {
    if segments.is_empty() || segments.len() > 48000 || segments.windows(2).any(|w| w[0].0 > w[1].0)
    {
        return None;
    }
    let split = segments.iter().any(|(_, s)| s.contains(['\n', '\r']));
    let mut lines = String::new();
    let mut begin = true;
    for (ms, s) in segments {
        if !split || s.starts_with(['\n', '\r']) {
            begin = true
        }
        let text = s.trim_matches(['\n', '\r']);
        if begin && !text.trim().is_empty() {
            lines.push_str(&format!("\n[{}]", stamp(*ms)));
            begin = false;
        }
        if !text.is_empty() {
            lines.push_str(&format!("<{}>{text}", stamp(*ms)));
        }
        if s.ends_with(['\n', '\r']) {
            begin = true
        }
    }
    let sheet = parse(&lines);
    (sheet.valid() && !sheet.plain && !sheet.cues.is_empty()).then_some(sheet)
}
fn sylt(path: &Path) -> Option<Sheet> {
    if !path.extension()?.eq_ignore_ascii_case("mp3") {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let mp3 = lofty::mpeg::MpegFile::read_from(
        &mut f,
        lofty::config::ParseOptions::new()
            .read_properties(false)
            .read_cover_art(false),
    )
    .ok()?;
    for frame in mp3.id3v2()? {
        if let Frame::Binary(data) = frame
            && data.id().as_str() == "SYLT"
            && (7..=2_000_000).contains(&data.data.len())
            && let Ok(tag) = SynchronizedTextFrame::parse(&data.data, data.flags())
            && tag.timestamp_format == TimestampFormat::MS
            && tag.content_type == SyncTextContentType::Lyrics
            && let Some(s) = synchronized(&tag.content)
        {
            return Some(s);
        }
    }
    None
}
fn source(path: &Path, manual: Option<&str>, info: &Lookup) -> Option<Sheet> {
    if let Some(manual) = manual {
        let selected = Path::new(manual);
        let ext = selected.extension()?.to_str()?.to_lowercase();
        return matches!(ext.as_str(), "lrc" | "ttml" | "yrc" | "txt")
            .then(|| file(selected))
            .flatten();
    }
    let mut fallback = None;
    for candidate in candidates(path, info, &["ttml", "yrc", "lrc"]) {
        if let Some(sheet) = file(&candidate).filter(|s| s.valid() && !s.cues.is_empty()) {
            if !sheet.plain {
                return Some(sheet);
            }
            fallback.get_or_insert(sheet);
        }
    }
    if let Some(sheet) = sylt(path) {
        return Some(sheet);
    }
    if let Ok(media) = lofty::read_from_path(path) {
        for tag in media.tags() {
            for raw in tag
                .get_strings(&lofty::tag::ItemKey::Lyrics)
                .filter(|r| r.len() <= 2_000_000)
            {
                let sheet = parse(raw);
                if !sheet.valid() || sheet.cues.is_empty() {
                    continue;
                }
                if !sheet.plain {
                    return Some(sheet);
                }
                fallback.get_or_insert(sheet);
            }
        }
    }
    fallback
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("load") {
        return Err("operation".into());
    }
    let path = args.next().ok_or("missing file")?;
    let info = serde_json::from_reader(std::io::stdin().take(65536)).unwrap_or_default();
    let sheet = source(Path::new(&path), args.next().as_deref(), &info).unwrap_or_default();
    serde_json::to_writer(
        std::io::stdout(),
        &Bundle {
            sheet,
            translation: None,
        },
    )?;
    Ok(())
}

#[test]
fn sylt_keeps_millisecond_lines() {
    let sheet = synchronized(&[
        (1210, "行".into()),
        (1550, "星".into()),
        (2500, "\n夜空".into()),
    ])
    .unwrap();
    assert_eq!(sheet.cues[0].text, "行星");
    assert_eq!(sheet.cues[0].words.len(), 2);
    assert_eq!(sheet.cues[1].start, 2.5);
    assert!(synchronized(&[(1210, "A".into()), (10, "B".into())]).is_none())
}
