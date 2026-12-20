//! Basic file discovery and playback. Optional decoders announce their suffixes
//! in packages. The built-in reader never launches an implicit fallback tool.
use crate::plugins::Kind;
use crate::plugins::{self, Plugin};
use lofty::{config::ParseOptions, file::AudioFile, prelude::*, probe::Probe};
use rodio::Source;
pub use sideb_media_api::{Result, Track};
use std::{fs::File, path::Path, time::Duration};

pub const STANDARD: &[&str] = &[
    "mp3", "mp2", "flac", "ogg", "oga", "wav", "wave", "m4a", "mp4", "aac", "aif", "aiff", "alac",
    "caf",
];
pub fn extension(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn supported(p: &Path) -> bool {
    let Some(ext) = p.extension().and_then(|s| s.to_str()) else {
        return false;
    };
    STANDARD.iter().any(|x| x.eq_ignore_ascii_case(ext))
        || plugins::current().iter().any(|p| {
            p.active()
                && p.info.kind == Kind::Decoder
                && p.info
                    .extensions
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case(ext))
        })
}
fn adapters(path: &str) -> Vec<Plugin> {
    let ext = extension(Path::new(path));
    plugins::current()
        .iter()
        .filter(|p| p.active() && p.info.kind == Kind::Decoder && p.info.extensions.contains(&ext))
        .cloned()
        .collect()
}

pub fn decoder(path: &str) -> Result<Box<dyn Source<Item = f32> + Send>> {
    let adapters = adapters(path);
    let native = STANDARD.contains(&extension(Path::new(path)).as_str());
    let mut reason = "此格式没有已启用的解码插件".to_owned();
    for fallback in [false, true] {
        if fallback && native {
            match crate::native::Native::open(File::open(path)?) {
                Ok(d) => return Ok(Box::new(d)),
                Err(e) => reason = format!("音频读取失败 · {e}"),
            }
        }
        for p in adapters.iter().filter(|p| p.info.fallback == fallback) {
            match crate::pipe::Pipe::spawn(p.clone(), path, Duration::ZERO) {
                Ok(s) => return Ok(Box::new(s)),
                Err(e) => reason = format!("{} · {e}", p.info.name),
            }
        }
    }
    Err(reason.into())
}
pub fn track(path: &str) -> Track {
    let mut t = tags(path, |_| false);
    enrich(std::slice::from_mut(&mut t), &[0], || false);
    t
}
/// Built-in metadata only. Feed changed rows to enrich once per scan.
pub fn tags(path: &str, flag: impl FnOnce(&lofty::tag::Tag) -> bool) -> Track {
    let mut t = Track {
        path: path.into(),
        embedded: Some(false),
        title: Path::new(path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        ..Default::default()
    };
    if STANDARD.contains(&extension(Path::new(path)).as_str())
        && let Ok(v) = Probe::open(path).and_then(|probe| {
            probe
                .options(ParseOptions::new().read_cover_art(false))
                .read()
        })
    {
        t.seconds = v.properties().duration().as_secs_f32();
        if let Some(tag) = v.primary_tag().or(v.first_tag()) {
            t.embedded = Some(flag(tag));
            if let Some(title) = tag.title().filter(|s| !s.trim().is_empty()) {
                t.title = title.into();
            }
            t.artist = tag.artist().unwrap_or_default().into_owned();
            t.album = tag.album().unwrap_or_default().into_owned();
        }
    }
    t
}

fn apply(t: &mut Track, meta: Track) {
    if !meta.title.trim().is_empty() {
        t.title = meta.title;
    }
    if !meta.artist.trim().is_empty() {
        t.artist = meta.artist;
    }
    if !meta.album.trim().is_empty() {
        t.album = meta.album;
    }
    if (0.0..=86400.).contains(&meta.seconds) {
        t.seconds = meta.seconds;
    }
}

fn batch(p: &Plugin, tracks: &[Track], ids: &[usize]) -> Option<Vec<Option<Track>>> {
    let paths = ids.iter().map(|&id| &tracks[id].path).collect::<Vec<_>>();
    let raw = p
        .request(
            &["probe-batch"],
            serde_json::to_vec(&paths).ok()?,
            ids.len() * 64 * 1024,
            Duration::from_secs(8),
        )
        .ok()?;
    let result = serde_json::from_slice::<Vec<Option<Track>>>(&raw).ok()?;
    (result.len() == ids.len()).then_some(result)
}

/// Preserve discovery order and timestamps. A provider may set tags only.
/// Batching reduces process startup cost for a newly selected music folder.
pub fn enrich(tracks: &mut [Track], changed: &[usize], cancel: impl Fn() -> bool) {
    if changed.is_empty() {
        return;
    }
    let mut done = std::collections::HashSet::new();
    for p in plugins::current()
        .iter()
        .filter(|p| p.active() && p.info.kind == Kind::Decoder)
    {
        let ids = changed
            .iter()
            .copied()
            .filter(|i| {
                let t = &tracks[*i];
                !done.contains(i)
                    && (!p.info.fallback || t.seconds <= 0.)
                    && p.info.extensions.contains(&extension(Path::new(&t.path)))
            })
            .collect::<Vec<_>>();
        for chunk in ids.chunks(64) {
            if cancel() {
                return;
            }
            if p.info.probe_batch
                && chunk.len() > 1
                && let Some(result) = batch(p, tracks, chunk)
            {
                for (&i, meta) in chunk.iter().zip(result) {
                    if let Some(meta) = meta {
                        apply(&mut tracks[i], meta);
                        done.insert(i);
                    }
                }
                continue;
            }
            for &i in chunk {
                if cancel() {
                    return;
                }
                let t = &mut tracks[i];
                if let Ok(raw) = p.request(
                    &["probe", &t.path],
                    vec![],
                    64 * 1024,
                    Duration::from_secs(6),
                ) && let Ok(meta) = serde_json::from_slice::<Track>(&raw)
                {
                    apply(t, meta);
                    done.insert(i);
                }
            }
        }
    }
}

pub fn cover(path: &str) -> Option<image::RgbImage> {
    cover_at(path, 640)
}

/// The same ordered list is used for discovery and thumbnail invalidation.
pub fn cover_files(path: &Path) -> [std::path::PathBuf; 4] {
    [
        path.with_extension("jpg"),
        path.with_extension("png"),
        path.with_file_name("cover.jpg"),
        path.with_file_name("folder.jpg"),
    ]
}

/// Fit the decoded image once, off the UI thread. Never invent pixels in a
/// small embedded thumbnail. Only the listening view requests a large texture.
pub fn cover_at(path: &str, limit: u32) -> Option<image::RgbImage> {
    let p = Path::new(path);
    let bytes = Probe::open(p)
        .ok()
        .and_then(|probe| {
            probe
                .options(ParseOptions::new().read_properties(false))
                .read()
                .ok()
        })
        .and_then(|mut file| {
            let tag = if file.primary_tag().is_some() {
                file.primary_tag_mut()?
            } else {
                file.first_tag_mut()?
            };
            (!tag.pictures().is_empty()).then(|| tag.remove_picture(0).into_data())
        })
        .or_else(|| {
            adapters(path).iter().find_map(|worker| {
                worker
                    .request(
                        &["art", path],
                        vec![],
                        32 * 1024 * 1024,
                        Duration::from_secs(5),
                    )
                    .ok()
                    .filter(|b| !b.is_empty())
            })
        });
    let img = bytes
        .and_then(|b| image::load_from_memory(&b).ok())
        .or_else(|| cover_files(p).iter().find_map(|x| image::open(x).ok()))?;
    let limit = limit.max(1);
    Some(match img {
        image::DynamicImage::ImageRgb8(rgb) => fit_rgb(rgb, limit),
        // Keep the image library's alpha and higher bit depth conversion.
        other if other.width().max(other.height()) > limit => other
            .resize(limit, limit, image::imageops::FilterType::Triangle)
            .into_rgb8(),
        other => other.into_rgb8(),
    })
}

/// A separable triangle filter on opaque RGB8. Use packed rows throughout
/// instead of allocating a four-channel floating-point intermediate.
pub fn fit_rgb(image: image::RgbImage, limit: u32) -> image::RgbImage {
    use fast_image_resize::{
        FilterType, ResizeAlg, ResizeOptions, Resizer,
        images::{TypedImage, TypedImageRef},
        pixels::U8x3,
    };
    let (w, h) = image.dimensions();
    let longest = w.max(h);
    let limit = limit.max(1);
    if longest <= limit || w.min(h) == 0 {
        return image;
    }
    let scale = |n: u32| {
        ((n as u64 * limit as u64 + u64::from(longest / 2)) / u64::from(longest)).max(1) as u32
    };
    let (width, height) = (scale(w), scale(h));
    let mut result = image::RgbImage::new(width, height);
    let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear));
    if let Ok(source) = TypedImageRef::<U8x3>::from_buffer(w, h, image.as_raw())
        && let Ok(mut dest) = TypedImage::<U8x3>::from_buffer(width, height, result.as_mut())
        && Resizer::new()
            .resize_typed(&source, &mut dest, &options)
            .is_ok()
    {
        return result;
    }
    image::imageops::resize(&image, width, height, image::imageops::FilterType::Triangle)
}

pub fn files(root: &str) -> Vec<String> {
    catalog(root, |_| {})
}
pub fn catalog(root: &str, mut inspect: impl FnMut(&Path)) -> Vec<String> {
    let plugins = plugins::current();
    let extensions = plugins
        .iter()
        .filter(|p| p.active() && p.info.kind == Kind::Decoder)
        .flat_map(|p| p.info.extensions.iter())
        .collect::<std::collections::HashSet<_>>();
    let base = Path::new(root);
    let skip: Vec<_> = plugins
        .iter()
        .filter(|p| p.active())
        .flat_map(|p| &p.info.skip_with_marker)
        .filter(|(file, _)| base.join(file).is_file())
        .map(|(_, name)| base.join(name))
        .collect();
    walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() != 1 || !skip.iter().any(|p| p == e.path()))
        .flatten()
        .filter(|e| {
            if !e.file_type().is_file() {
                return false;
            }
            let ext = extension(e.path());
            if STANDARD.contains(&ext.as_str()) || extensions.contains(&ext) {
                return true;
            }
            inspect(e.path());
            false
        })
        .filter_map(|e| e.into_path().into_os_string().into_string().ok())
        .collect()
}
pub fn check(path: &str) -> Result<()> {
    let mut d = decoder(path)?;
    let count = d.sample_rate().get() as usize * d.channels().get() as usize / 4;
    if d.by_ref().take(count).count() != count {
        return Err("short".into());
    }
    d.try_seek(Duration::from_secs(7))?;
    if d.next().is_none() {
        return Err("seek EOF".into());
    }
    Ok(())
}

#[cfg(test)]
mod cover_tests {
    use super::*;

    #[test]
    fn resize_retains_aspect_and_matches_triangle_filter() {
        for (w, h, target) in [
            (347, 293, 80),
            (123, 253, 107),
            (641, 641, 304),
            (1, 17, 3),
            (8, 8, 16),
        ] {
            let input = image::RgbImage::from_fn(w, h, |x, y| {
                image::Rgb([
                    (x * 31 + y * 17) as u8,
                    ((x ^ y) * 7) as u8,
                    ((x / 3 + y / 5) % 2 * 255) as u8,
                ])
            });
            let got = fit_rgb(input.clone(), target);
            if w.max(h) <= target {
                assert_eq!(got, input);
                continue;
            }
            let expected = image::DynamicImage::ImageRgb8(input)
                .resize(target, target, image::imageops::FilterType::Triangle)
                .into_rgb8();
            assert_eq!(got.dimensions(), expected.dimensions());
            let worst = got
                .as_raw()
                .iter()
                .zip(expected.as_raw())
                .map(|(&x, &y)| x.abs_diff(y))
                .max()
                .unwrap();
            assert!(
                worst <= 2,
                "{w}x{h} -> {target}, largest channel error {worst}"
            );
        }
    }
}
