//! Offline lyric cues. All times are seconds on the decoded media timeline.
//! Byte ranges index the UTF-8 text before shaping, never UTF-16 code units.
use lofty::file::TaggedFileExt;
use std::{ops::Range, path::Path};

#[derive(Debug, Clone)]
pub struct Word {
    pub bytes: Range<usize>,
    pub start: f32,
    pub end: f32,
}
#[derive(Debug, Clone, Default)]
pub struct Cue {
    pub start: f32,
    pub end: f32,
    pub text: String,
    pub words: Vec<Word>,
    pub secondary: String,
    pub right: bool,
    pub backing: bool,
    pub dots: bool,
}
#[derive(Debug, Default, Clone)]
pub struct Sheet {
    pub cues: Vec<Cue>,
    pub plain: bool,
}
impl Sheet {
    pub fn active(&self, time: f32) -> usize {
        if self.plain {
            return 0;
        }
        self.cues
            .partition_point(|c| c.start <= time)
            .saturating_sub(1)
    }
    pub fn bilingual(&self) -> bool {
        self.cues.iter().any(|c| !c.secondary.is_empty())
    }
}
fn time(s: &str) -> Option<f32> {
    let s = s.trim();
    let t = if let Some(ms) = s.strip_suffix("ms") {
        ms.parse::<f32>().ok()? / 1000.
    } else {
        let mut parts = s.trim_end_matches('s').split(':').rev();
        let sec = parts.next()?.replace(',', ".").parse::<f32>().ok()?;
        let min = parts.next().unwrap_or("0").parse::<u32>().ok()?;
        let hour = parts.next().unwrap_or("0").parse::<u32>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        hour as f32 * 3600. + min as f32 * 60. + sec
    };
    (0.0..=86400.).contains(&t).then_some(t)
}
fn ms(s: &str) -> Option<f32> {
    Some(s.parse::<u32>().ok()? as f32 / 1000.)
}

fn add(c: &mut Cue, text: &str, start: Option<f32>, end: Option<f32>) {
    let from = c.text.len();
    c.text.push_str(text);
    if let Some(t) = start.filter(|_| !text.trim().is_empty()) {
        c.words.push(Word {
            bytes: from..c.text.len(),
            start: t,
            end: end.unwrap_or_default(),
        });
    }
}

fn enhanced(c: &mut Cue, mut text: &str, yrc: bool) {
    let (left, right) = if yrc { ('(', ')') } else { ('<', '>') };
    let mut pending: Option<(f32, Option<f32>)> = None;
    while let Some((before, tag)) = text.split_once(left) {
        let Some((stamp, after)) = tag.split_once(right) else {
            break;
        };
        let mark = if yrc {
            let mut nums = stamp.split(',');
            nums.next()
                .and_then(ms)
                .and_then(|t| Some((t, Some(t + ms(nums.next()?)?))))
        } else {
            time(stamp).map(|t| (t, None))
        };
        let Some(next) = mark else {
            let skip = before.len() + 1;
            c.text.push_str(&text[..skip]);
            text = &text[skip..];
            continue;
        };
        add(
            c,
            before,
            pending.map(|p| p.0),
            pending.and_then(|p| p.1).or(Some(next.0)),
        );
        pending = Some(next);
        text = after;
    }
    add(c, text, pending.map(|p| p.0), pending.and_then(|p| p.1));
    if text.is_empty()
        && let Some((end, _)) = pending
    {
        c.end = c.end.max(end);
    }
}
fn lrc(raw: &str) -> Vec<Cue> {
    let mut cues = vec![];
    let mut offset = 0.;
    for line in raw.lines().take(10000) {
        let mut rest = line.trim();
        if rest.len() > 16384 {
            continue;
        }
        let mut stamps = vec![];
        while let Some((tag, text)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
            if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.trim().parse::<i32>().unwrap_or_default() as f32 / 1000.;
            } else if tag.contains(':')
                && let Some(t) = time(tag)
            {
                stamps.push((t, 0., false));
            } else if let Some((a, b)) = tag.split_once(',')
                && let (Some(t), Some(d)) = (ms(a), ms(b))
            {
                stamps.push((t, t + d, true));
            } else {
                break;
            }
            rest = text;
            if stamps.len() >= 64 {
                break;
            }
        }
        for (start, end, yrc) in stamps {
            let mut cue = Cue {
                start,
                end,
                ..Default::default()
            };
            enhanced(&mut cue, rest.trim(), yrc);
            cues.push(cue);
            if cues.len() >= 5000 {
                return cues;
            }
        }
    }
    if offset != 0. {
        for cue in &mut cues {
            cue.start = (cue.start - offset).max(0.);
            if cue.end > 0. {
                cue.end = (cue.end - offset).max(0.)
            }
            for w in &mut cue.words {
                w.start = (w.start - offset).max(0.);
                if w.end > 0. {
                    w.end = (w.end - offset).max(0.)
                }
            }
        }
    }
    cues
}
fn ttml(raw: &str) -> Option<Vec<Cue>> {
    let doc = roxmltree::Document::parse_with_options(
        raw,
        roxmltree::ParsingOptions {
            nodes_limit: 120000,
            ..Default::default()
        },
    )
    .ok()?;
    let mut cues = vec![];
    let mut first = None;
    let attr = |n: roxmltree::Node<'_, '_>, key: &str| {
        n.attributes()
            .find(|a| a.name() == key)
            .map(|a| a.value().to_string())
    };
    // Some exports keep translations in a parallel track, addressed by line key.
    let mut translations = std::collections::HashMap::new();
    for n in doc
        .descendants()
        .filter(|n| n.has_tag_name("text") && n.attribute("for").is_some())
    {
        if n.ancestors().any(|n| n.has_tag_name("translation")) {
            let txt: String = n
                .descendants()
                .filter(|n| n.is_text())
                .filter_map(|n| n.text())
                .collect();
            if !txt.trim().is_empty() {
                translations.entry(n.attribute("for")?).or_insert(txt);
            }
        }
    }
    for p in doc.descendants().filter(|n| n.has_tag_name("p")).take(5000) {
        let agent = attr(p, "agent");
        if first.is_none() {
            first = agent.clone()
        }
        let start = p.attribute("begin").and_then(time);
        let mut c = Cue {
            start: start.unwrap_or(0.),
            end: p.attribute("end").and_then(time).unwrap_or_default(),
            right: agent.is_some() && agent != first,
            ..Default::default()
        };
        if c.end == 0.
            && let Some(d) = p.attribute("dur").and_then(time)
        {
            c.end = c.start + d;
        }
        let mut harmony = Cue {
            right: c.right,
            backing: true,
            ..Default::default()
        };
        for node in p.descendants() {
            let text = if node.is_text() {
                node.text().unwrap_or("")
            } else if node.has_tag_name("br") {
                "\n"
            } else {
                continue;
            };
            if text.trim().is_empty() && node.is_text() && text.contains('\n') {
                continue;
            }
            let mut mark = None;
            let mut extra = false;
            let mut bg = false;
            for n in node
                .ancestors()
                .take_while(|n| *n != p)
                .filter(|n| n.is_element())
            {
                if let Some(r) = attr(n, "role") {
                    if r == "x-bg" {
                        bg = true;
                    }
                    if r.contains("translation") {
                        extra = true
                    }
                    if r.contains("roman") {
                        extra = true
                    }
                }
                if mark.is_none()
                    && let Some(t) = n.attribute("begin").and_then(time)
                {
                    mark = Some((
                        t,
                        n.attribute("end")
                            .and_then(time)
                            .or_else(|| n.attribute("dur").and_then(time).map(|d| t + d)),
                    ));
                }
            }
            let dest = if bg { &mut harmony } else { &mut c };
            if extra {
                dest.secondary.push_str(text)
            } else {
                add(dest, text, mark.map(|m| m.0), mark.and_then(|m| m.1));
            }
        }
        if start.is_none()
            && let Some(w) = c.words.first()
        {
            c.start = w.start;
        }
        if c.end <= c.start
            && let Some(w) = c.words.last()
        {
            c.end = w.end;
        }
        if c.secondary.is_empty()
            && let Some(key) = attr(p, "key")
            && let Some(t) = translations.get(key.as_str())
        {
            c.secondary = t.clone();
        }
        harmony.start = harmony.words.first().map_or(c.start, |word| word.start);
        harmony.end = harmony.words.last().map_or(c.end, |word| word.end);
        if !c.text.trim().is_empty() {
            cues.push(c);
        }
        if !harmony.text.trim().is_empty() {
            cues.push(harmony);
        }
    }
    Some(cues)
}

pub fn parse(raw: &str) -> Sheet {
    let raw = raw.trim_start_matches('\u{feff}').trim();
    if raw.is_empty() || raw.len() > 2_000_000 {
        return Sheet::default();
    }
    let xml = raw.starts_with('<') && (raw.contains("<tt") || raw.starts_with("<?xml"));
    let mut cues = if xml {
        ttml(raw).unwrap_or_default()
    } else {
        lrc(raw)
    };
    if cues.is_empty() {
        if xml {
            return Sheet::default();
        }
        let cues = raw
            .lines()
            .filter_map(|line| {
                let text = line.trim();
                (!text.is_empty() && text.len() <= 16384 && !text.starts_with('[')).then(|| Cue {
                    text: text.to_owned(),
                    ..Default::default()
                })
            })
            .take(5000)
            .collect();
        return Sheet { cues, plain: true };
    }
    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut grouped: Vec<Cue> = Vec::new();
    for c in cues {
        if c.text.trim().is_empty() {
            if let Some(prev) = grouped.last_mut()
                && prev.end == 0.
                && c.start > prev.start
            {
                prev.end = c.start
            }
            continue;
        }
        if let Some(prev) = grouped.last_mut()
            && (prev.start - c.start).abs() < 0.015
            && prev.right == c.right
            && prev.backing == c.backing
        {
            if prev.text != c.text && prev.secondary.is_empty() {
                prev.secondary = c.text
            }
        } else {
            grouped.push(c)
        }
    }
    let mut output = Vec::new();
    let mut last = 0.;
    let mut iter = grouped.into_iter().peekable();
    while let Some(mut c) = iter.next() {
        if c.start - last >= if output.is_empty() { 2.5 } else { 4.5 } {
            output.push(Cue {
                start: last,
                end: c.start,
                dots: true,
                ..Default::default()
            });
        }
        if c.end <= c.start {
            c.end = c
                .words
                .last()
                .map(|w| w.end)
                .filter(|end| *end > c.start)
                .or_else(|| iter.peek().map(|n| n.start))
                .unwrap_or(c.start + 5.);
        }
        for j in 0..c.words.len() {
            let end = c.words.get(j + 1).map(|w| w.start).unwrap_or(c.end);
            let w = &mut c.words[j];
            if w.end <= w.start {
                w.end = end.max(w.start + 0.02)
            }
        }
        last = last.max(c.end);
        output.push(c)
    }
    Sheet {
        cues: output,
        plain: false,
    }
}

pub fn file(path: &Path) -> Option<Sheet> {
    if std::fs::metadata(path).ok()?.len() > 2_000_000 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let raw = if data.starts_with(&[255, 254]) || data.starts_with(&[254, 255]) {
        let le = data[0] == 255;
        String::from_utf16(
            &data[2..]
                .chunks_exact(2)
                .map(|b| {
                    if le {
                        u16::from_le_bytes([b[0], b[1]])
                    } else {
                        u16::from_be_bytes([b[0], b[1]])
                    }
                })
                .collect::<Vec<_>>(),
        )
        .ok()?
    } else {
        match String::from_utf8(data) {
            Ok(raw) => raw,
            Err(e) => encoding_rs::GBK
                .decode_without_bom_handling_and_without_replacement(e.as_bytes())?
                .into_owned(),
        }
    };
    if raw.contains('\0') {
        return None;
    }
    let sheet = parse(&raw);
    (!sheet.cues.is_empty()).then_some(sheet)
}
pub fn load(path: &str, override_path: Option<&String>) -> Sheet {
    let src = Path::new(path);
    let mut sheet = override_path
        .and_then(|p| file(Path::new(p)))
        .or_else(|| {
            ["ttml", "yrc", "lrc"]
                .iter()
                .find_map(|ext| file(&src.with_extension(ext)))
        })
        .or_else(|| {
            let song = lofty::read_from_path(src).ok()?;
            let raw = song
                .primary_tag()
                .or(song.first_tag())?
                .get_string(&lofty::tag::ItemKey::Lyrics)?;
            Some(parse(raw))
        })
        .unwrap_or_default();
    if !sheet.plain
        && !sheet.cues.is_empty()
        && let Some(other) = ["t.lrc", "translated.lrc", "trans.lrc"]
            .iter()
            .find_map(|ext| file(&src.with_extension(ext)))
    {
        for c in &mut sheet.cues {
            if c.dots || c.backing || !c.secondary.is_empty() {
                continue;
            }
            let at = other.cues.partition_point(|b| b.start < c.start - 0.08);
            if let Some(b) = other.cues.get(at)
                && !b.dots
                && (b.start - c.start).abs() < 0.08
                && c.text != b.text
            {
                c.secondary = b.text.clone()
            }
        }
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tags_duplicates_offsets_and_blank_gap() {
        let s = parse(
            "\u{feff}[ar:Z]\n[offset:100]\n[00:08.10][00:21.10]喝茶\n[00:08.10]Tea\n[00:12.10]\n[00:23.00]hello",
        );
        assert_eq!(s.cues.len(), 5);
        assert!(s.cues[0].dots);
        assert_eq!(s.cues[1].secondary, "Tea");
        assert_eq!(s.cues[1].end, 12.);
        assert!(s.cues[s.active(17.)].dots);
        assert_eq!(s.cues[s.active(21.1)].text, "喝茶");
    }
    #[test]
    fn words_and_encodings() {
        let s = parse("[00:00]<00:00.0>星<00:01.2>空<00:02>");
        let c = &s.cues[0];
        assert_eq!(c.text, "星空");
        assert_eq!(c.words[0].end, 1.2);
        assert_eq!(c.words[1].bytes, 3..6);
        let y = parse("[1200,2500](1200,900,0)Under (2100,1600,0)water");
        assert_eq!(y.cues[0].text, "Under water");
        assert_eq!(y.cues[0].words.len(), 2);
        let p = parse("one\ntwo");
        assert!(p.plain);
        assert_eq!(p.cues.len(), 2);
    }
    #[test]
    fn xml_timing_and_voice() {
        let s = parse(
            r#"<tt xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><body><p begin="00:00.00" end="2s" ttm:agent="a"><span begin="0s" end="1s">first</span> <span begin="1000ms" end="2s">light</span><span ttm:role="x-translation">晨光</span></p><p begin="3s" ttm:agent="b">reply</p></body></tt>"#,
        );
        assert_eq!(s.cues[0].text, "first light");
        assert_eq!(s.cues[0].words[1].start, 1.);
        assert_eq!(s.cues[0].secondary, "晨光");
        assert!(s.cues[1].right);
        assert!(parse("<tt><p>").cues.is_empty());
    }

    #[test]
    fn background_vocals_are_independent_from_the_translation() {
        let s = parse(
            r#"<tt xmlns:it="urn:test"><head><translation><text for="a">主声</text></translation></head><body><p begin="0s" end="3s" it:key="a"><span begin="0s" end="3s">Morning</span><span it:role="x-bg"><span begin="1s" end="2s">Echo</span></span></p></body></tt>"#,
        );
        assert_eq!(s.cues.len(), 2);
        assert_eq!(s.cues[0].secondary, "主声");
        assert_eq!(s.cues[0].text, "Morning");
        assert!(s.cues[1].backing && s.cues[1].start == 1. && s.cues[1].end == 2.);
    }
    #[test]
    fn utf16_track_overrides_and_translation_match_on_the_local_clock() {
        use std::fs;
        let root = std::env::temp_dir().join(format!(
            "sideb-lyrics-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let src = root.join("夜行.mp3");
        let text = "[00:00.20]終点";
        let mut bytes = vec![255, 254];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        let orig = src.with_extension("lrc");
        fs::write(&orig, &bytes).unwrap();
        let trans = src.with_extension("t.lrc");
        fs::write(&trans, "[00:00.25]终点").unwrap();
        let a = load(src.to_str().unwrap(), None);
        assert_eq!(a.cues[0].text, "終点");
        assert_eq!(a.cues[0].secondary, "终点");
        let pick = root.join("selected.txt");
        fs::write(&pick, "plain text").unwrap();
        let b = load(
            src.to_str().unwrap(),
            Some(&pick.to_string_lossy().into_owned()),
        );
        assert!(b.plain);
        assert_eq!(b.cues[0].text, "plain text");
        assert_eq!(fs::read(&orig).unwrap(), bytes);
        fs::write(&pick, encoding_rs::GBK.encode("[00:01]清晨").0).unwrap();
        assert_eq!(file(&pick).unwrap().cues[0].text, "清晨");
        for p in [pick, orig, trans] {
            fs::remove_file(p).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }
}
