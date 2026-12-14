use aes::{
    Aes128,
    cipher::{BlockDecrypt, KeyInit},
};
use base64::Engine;
use lofty::{file::AudioFile, prelude::*};
use rodio::Source;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    time::Duration,
};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Clone, Serialize, Deserialize, Default, Debug)]
pub struct Track {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub seconds: f32,
    pub stamp: u64,
}
fn number(f: &mut File) -> io::Result<u32> {
    let mut b = [0; 4];
    f.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}
fn blob(f: &mut File, max: u32, x: u8) -> Result<Vec<u8>> {
    let n = number(f)?;
    if n > max {
        return Err("oversize block".into());
    }
    let mut b = vec![0; n as usize];
    f.read_exact(&mut b)?;
    for v in &mut b {
        *v ^= x
    }
    Ok(b)
}
fn decrypt(mut b: Vec<u8>, key: &[u8; 16]) -> Result<Vec<u8>> {
    if b.is_empty() || b.len() % 16 != 0 {
        return Err("block length".into());
    }
    let aes = Aes128::new(key.into());
    for c in b.chunks_exact_mut(16) {
        aes.decrypt_block(c.into())
    }
    let n = *b.last().unwrap() as usize;
    if !(1..=16).contains(&n) || !b[b.len() - n..].iter().all(|&x| x == n as u8) {
        return Err("padding".into());
    }
    b.truncate(b.len() - n);
    Ok(b)
}
pub struct Stream {
    f: File,
    base: u64,
    mask: Option<[u8; 256]>,
    pos: u64,
}
impl Read for Stream {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let n = self.f.read(out)?;
        if let Some(m) = &self.mask {
            for (i, b) in out[..n].iter_mut().enumerate() {
                *b ^= m[(i + self.pos as usize) & 255]
            }
        }
        self.pos += n as u64;
        Ok(n)
    }
}
impl Seek for Stream {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        let offset = match p {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
            SeekFrom::End(n) => {
                (self.f.metadata()?.len().saturating_sub(self.base)).checked_add_signed(n)
            }
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        self.f.seek(SeekFrom::Start(
            offset
                .checked_add(self.base)
                .ok_or(io::ErrorKind::InvalidInput)?,
        ))?;
        self.pos = offset;
        Ok(offset)
    }
}
fn open(path: &str, art: bool) -> Result<(Stream, Value, Vec<u8>)> {
    let mut f = File::open(path)?;
    if !path.to_lowercase().ends_with(".ncm") {
        return Ok((
            Stream {
                f,
                base: 0,
                mask: None,
                pos: 0,
            },
            Value::Null,
            vec![],
        ));
    }
    let mut header = [0; 10];
    f.read_exact(&mut header)?;
    if &header[..8] != b"CTENFDAM" {
        return Err("NCM header".into());
    }
    let raw = decrypt(blob(&mut f, 4096, 0x64)?, b"hzHRAmso5kInbaxW")?;
    let k = raw
        .strip_prefix(b"neteasecloudmusic")
        .filter(|k| !k.is_empty())
        .ok_or("NCM version")?;
    let mut s: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j = 0;
    for i in 0..256 {
        j = (j + s[i] as usize + k[i % k.len()] as usize) & 255;
        s.swap(i, j)
    }
    let mask = std::array::from_fn(|i| {
        let a = s[(i + 1) & 255] as usize;
        s[(a + s[(i + 1 + a) & 255] as usize) & 255]
    });
    let b = blob(&mut f, 4194304, 0x63)?;
    let meta = b
        .get(22..)
        .and_then(|v| base64::engine::general_purpose::STANDARD.decode(v).ok())
        .and_then(|v| decrypt(v, b"#14ljk_!\x5c]&0U<'(").ok())
        .and_then(|v| serde_json::from_slice::<Value>(&v[v.iter().position(|&x| x == 123)?..]).ok())
        .unwrap_or_default();
    f.seek(SeekFrom::Current(5))?;
    let frame = number(&mut f)?;
    let n = number(&mut f)?;
    let base = f.stream_position()? + frame.max(n) as u64;
    if n > 33554432 || base >= f.metadata()?.len() {
        return Err("NCM image".into());
    }
    let mut pic = vec![0; if art { n as usize } else { 0 }];
    f.read_exact(&mut pic)?;
    f.seek(SeekFrom::Start(base))?;
    Ok((
        Stream {
            f,
            base,
            mask: Some(mask),
            pos: 0,
        },
        meta,
        pic,
    ))
}
impl symphonia::core::io::MediaSource for Stream {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.f.metadata().ok()?.len().checked_sub(self.base)?)
    }
}
pub fn decoder(path: &str) -> Result<Box<dyn Source<Item = i16> + Send>> {
    let p = path.to_lowercase();
    if ["mflac", "kgm", "qmc", "mgg", "kwm", "vpr"].contains(&p.rsplit('.').next().unwrap_or("")) {
        return Err("此私有格式需要适配器".into());
    }
    match crate::native::Native::open(open(path, false)?.0) {
        Ok(d) => Ok(Box::new(d)),
        Err(e) if p.ends_with(".ncm") => Err(e.into()),
        Err(_) => Ok(Box::new(crate::extra::Pipe::spawn(path, Duration::ZERO)?)),
    }
}
pub fn track(path: &str) -> Track {
    let mut t = Track {
        path: path.into(),
        title: Path::new(path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        ..Default::default()
    };
    if path.to_lowercase().ends_with(".ncm") {
        if let Ok((_, m, _)) = open(path, false) {
            let m = m.get("mainMusic").unwrap_or(&m);
            if let Some(v) = m["musicName"].as_str() {
                t.title = v.into()
            }
            t.artist = m["artist"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x[0].as_str().or(x.as_str()))
                .collect::<Vec<_>>()
                .join(" / ");
            t.album = m["album"].as_str().unwrap_or("").into();
            t.seconds = m["duration"].as_f64().unwrap_or_default() as f32 / 1000.;
        }
    } else if let Ok(v) = lofty::read_from_path(path) {
        t.seconds = v.properties().duration().as_secs_f32();
        if let Some(tag) = v.primary_tag().or(v.first_tag()) {
            if let Some(s) = tag.title() {
                t.title = s.into()
            }
            t.artist = tag.artist().unwrap_or_default().into_owned();
            t.album = tag.album().unwrap_or_default().into_owned()
        }
    }
    if t.seconds <= 0.
        && matches!(
            path.rsplit('.')
                .next()
                .unwrap_or("")
                .to_lowercase()
                .as_str(),
            "m4a"
                | "aac"
                | "ogg"
                | "opus"
                | "wma"
                | "ape"
                | "wv"
                | "tta"
                | "mpc"
                | "dsf"
                | "dff"
                | "ac3"
                | "dts"
        )
    {
        t.seconds = crate::extra::duration(path)
    }
    t
}
pub fn cover(path: &str) -> Option<image::RgbImage> {
    let p = Path::new(path);
    let bytes = if path.to_lowercase().ends_with(".ncm") {
        open(path, true).ok().map(|o| o.2)
    } else {
        lofty::read_from_path(p).ok().and_then(|v| {
            v.primary_tag()
                .or(v.first_tag())?
                .pictures()
                .first()
                .map(|x| x.data().to_vec())
        })
    };
    let img = bytes
        .and_then(|b| image::load_from_memory(&b).ok())
        .or_else(|| {
            [
                p.with_extension("jpg"),
                p.with_extension("png"),
                p.with_file_name("cover.jpg"),
                p.with_file_name("folder.jpg"),
            ]
            .iter()
            .find_map(|x| image::open(x).ok())
        })?;
    Some(img.thumbnail(640, 640).to_rgb8())
}
pub fn files(root: &str) -> Vec<String> {
    walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| {
            !e.file_name().eq_ignore_ascii_case("resource")
                || !root.to_lowercase().ends_with("cloudmusic")
        })
        .flatten()
        .filter(|e| {
            e.file_type().is_file()
                && matches!(
                    e.path()
                        .extension()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase()
                        .as_str(),
                    "mp3"
                        | "ncm"
                        | "ogg"
                        | "flac"
                        | "wav"
                        | "aac"
                        | "m4a"
                        | "opus"
                        | "aiff"
                        | "wma"
                        | "ape"
                        | "wv"
                        | "alac"
                        | "mflac"
                        | "kgm"
                        | "qmc"
                        | "mgg"
                        | "kwm"
                        | "vpr"
                        | "tta"
                        | "mpc"
                        | "ac3"
                        | "dts"
                        | "dsf"
                        | "dff"
                        | "aif"
                )
        })
        .map(|e| e.path().to_string_lossy().into_owned())
        .collect()
}
pub fn check(path: &str) -> Result<()> {
    let mut d = decoder(path)?;
    let count = d.sample_rate() as usize * d.channels() as usize / 4;
    if d.by_ref().take(count).count() != count {
        return Err("short".into());
    }
    d.try_seek(Duration::from_secs(7))?;
    if d.next().is_none() {
        return Err("seek EOF".into());
    }
    Ok(())
}
pub fn lyrics(path: &str) -> Vec<(f32, String)> {
    let raw = std::fs::read_to_string(Path::new(path).with_extension("lrc"))
        .ok()
        .or_else(|| {
            let f = lofty::read_from_path(path).ok()?;
            f.primary_tag()
                .or(f.first_tag())?
                .get_string(&lofty::tag::ItemKey::Lyrics)
                .map(String::from)
        })
        .unwrap_or_default();
    let mut lines = vec![];
    for line in raw.lines() {
        let mut rest = line.trim_start_matches('\u{feff}');
        let mut times = vec![];
        while let Some((time, text)) = rest.strip_prefix('[').and_then(|x| x.split_once(']')) {
            rest = text;
            if let Some((a, b)) = time.split_once(':') {
                if let (Ok(m), Ok(s)) = (a.parse::<f32>(), b.parse::<f32>()) {
                    times.push(m * 60. + s)
                }
            }
        }
        for t in times {
            lines.push((t, rest.to_owned()))
        }
    }
    if lines.is_empty() && !raw.is_empty() {
        lines.push((0., raw))
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
}
