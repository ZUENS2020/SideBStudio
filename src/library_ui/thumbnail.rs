//! Local, disposable thumbnail cache. File IO, tag/plugin reads, resizing
//! and conversion to the display format all run on decoder threads.
use crate::{media, platform, plugins};
use image::{RgbImage, imageops};
use sha2::{Digest, Sha256};
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::SystemTime,
};

pub(super) type Pixels = SharedPixelBuffer<Rgba8Pixel>;
pub(super) const EDGE: u32 = 640;
const CACHE_BYTES: u64 = 160 * 1024 * 1024;
const SUFFIX: &str = ".sbc";

// Serialize only concurrent misses for the same source. This lock is
// never held on the UI thread and unrelated covers load independently.
static LANES: [Mutex<()>; 127] = [const { Mutex::new(()) }; 127];

fn stamp(hash: &mut Sha256, path: &Path) -> io::Result<()> {
    let meta = path.metadata()?;
    let time = meta
        .modified()?
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(io::Error::other)?;
    hash.update(meta.len().to_le_bytes());
    hash.update(time.as_nanos().to_le_bytes());
    Ok(())
}

fn identity(source: &Path) -> Option<[u8; 32]> {
    if !source.is_absolute() {
        return None;
    }
    let mut hash = Sha256::new();
    hash.update(source.as_os_str().as_encoded_bytes());
    stamp(&mut hash, source).ok()?;
    for p in media::cover_files(source) {
        match stamp(&mut hash, &p) {
            Ok(()) => hash.update([1]),
            Err(e) if e.kind() == io::ErrorKind::NotFound => hash.update([0]),
            Err(_) => return None,
        }
    }
    // Never reuse a picture from a disabled or replaced decoder.
    let suffix = media::extension(source);
    for plugin in plugins::current().iter().filter(|p| {
        p.active() && p.info.kind == plugins::Kind::Decoder && p.info.extensions.contains(&suffix)
    }) {
        hash.update(plugin.info.id.as_bytes());
        hash.update(plugin.info.version.as_bytes());
        for digest in plugin.info.files.values() {
            hash.update(digest.as_bytes());
        }
    }
    Some(hash.finalize().into())
}

fn read(path: &Path) -> Option<RgbImage> {
    let mut file = File::open(path).ok()?;
    let mut header = [0; 4];
    file.read_exact(&mut header).ok()?;
    let edge = u32::from_le_bytes(header);
    if !(1..=EDGE).contains(&edge) || file.metadata().ok()?.len() != 4 + u64::from(edge * edge * 3)
    {
        return None;
    }
    let mut image = RgbImage::new(edge, edge);
    file.read_exact(image.as_mut()).ok()?;
    Some(image)
}

fn store(path: &Path, image: &RgbImage) -> io::Result<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&image.width().to_le_bytes())?;
    tmp.write_all(image.as_raw())?;
    tmp.persist(path)?;
    // Sweep infrequently and exclusively our own generated entries.
    static WRITES: AtomicUsize = AtomicUsize::new(0);
    if WRITES.fetch_add(1, Ordering::Relaxed).is_multiple_of(16) {
        trim(dir, CACHE_BYTES)?;
    }
    Ok(())
}

fn trim(dir: &Path, limit: u64) -> io::Result<()> {
    let mut total = 0;
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir)?.flatten() {
        let name = entry.file_name();
        let Some(key) = name.to_str().and_then(|n| n.strip_suffix(SUFFIX)) else {
            continue;
        };
        if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        total += meta.len();
        entries.push((
            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            meta.len(),
            entry.path(),
        ));
    }
    if total > limit {
        entries.sort_unstable();
        for (_, bytes, path) in entries {
            if total <= limit * 7 / 8 {
                break;
            }
            if fs::remove_file(path).is_ok() {
                total -= bytes;
            }
        }
    }
    Ok(())
}

fn square(image: RgbImage) -> RgbImage {
    let (w, h) = image.dimensions();
    let len = w.min(h);
    if w == h {
        image
    } else {
        imageops::crop_imm(&image, (w - len) / 2, (h - len) / 2, len, len).to_image()
    }
}

fn cached(
    path: &str,
    key: [u8; 32],
    dir: &Path,
    load: impl FnOnce(&str, u32) -> Option<RgbImage>,
) -> Option<RgbImage> {
    let _guard = LANES[key[0] as usize % LANES.len()]
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let file = dir.join(format!(
        "{:x}{SUFFIX}",
        sha2::digest::Output::<Sha256>::from(key)
    ));
    if let Some(img) = read(&file) {
        return Some(img);
    }
    let image = square(load(path, EDGE)?);
    // Failure to write, a read-only portable folder or a transient plugin
    // failure must not prevent a later display or retry.
    if image.width() > 0 {
        let _ = store(&file, &image);
    }
    Some(image)
}

pub fn pixels(path: &str, limit: u32) -> Option<Pixels> {
    // The full-size player uses the original source, never a thumbnail.
    let art = if limit <= EDGE
        && let Some(key) = identity(Path::new(path))
    {
        cached(
            path,
            key,
            &platform::home().join("Cache/Covers-v1"),
            media::cover_at,
        )?
    } else {
        square(media::cover_at(path, limit)?)
    };
    let art = media::fit_rgb(art, limit);
    let size = art.width();
    if size == 0 {
        return None;
    }
    let mut pixels = Pixels::new(size, size);
    for (dst, src) in pixels.make_mut_slice().iter_mut().zip(art.pixels()) {
        let [r, g, b] = src.0;
        *dst = Rgba8Pixel::new(r, g, b, 255);
    }
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    #[test]
    fn concurrent_requests_share_one_decode_and_corrupt_entries_recover() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let calls = AtomicUsize::new(0);
        let gate = Barrier::new(8);
        let request = || {
            cached("test", [91; 32], dir, |_, edge| {
                assert_eq!(edge, EDGE);
                calls.fetch_add(1, Ordering::Relaxed);
                Some(RgbImage::from_pixel(24, 16, image::Rgb([15, 33, 42])))
            })
            .unwrap()
        };
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    gate.wait();
                    let img = request();
                    assert_eq!(img.dimensions(), (16, 16));
                    assert_eq!(img.get_pixel(0, 0).0, [15, 33, 42]);
                });
            }
        });
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        let path = fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
        fs::write(&path, u32::MAX.to_le_bytes()).unwrap();
        assert!(read(&path).is_none());
        request();
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        assert!(read(&path).is_some());
    }

    #[test]
    fn invalidation_tracks_music_and_external_covers() {
        let temp = tempfile::tempdir().unwrap();
        let track = temp.path().join("千の音.wav");
        fs::write(&track, [0]).unwrap();
        let old = identity(&track).unwrap();
        fs::write(&track, [1, 2]).unwrap();
        let new = identity(&track).unwrap();
        assert_ne!(old, new);
        for img in media::cover_files(&track) {
            fs::write(&img, [1]).unwrap();
            assert_ne!(identity(&track).unwrap(), new);
            fs::remove_file(img).unwrap();
            assert_eq!(identity(&track).unwrap(), new);
        }
        assert!(identity(Path::new("relative.wav")).is_none());
    }

    #[test]
    fn a_failed_read_is_not_persistent_and_cache_io_is_optional() {
        let temp = tempfile::tempdir().unwrap();
        let key = [72; 32];
        let dir = temp.path();
        let valid = |_: &str, _| Some(RgbImage::new(8, 8));
        assert!(cached("", key, dir, |_, _| None).is_none());
        assert!(cached("", key, dir, valid).is_some());
        let blocked = dir.join("blocked");
        fs::write(&blocked, b"keep").unwrap();
        assert!(cached("", key, &blocked, valid).is_some());
        assert_eq!(fs::read(blocked).unwrap(), b"keep");
    }

    #[test]
    fn trim_is_limited_to_our_thumbnail_files() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        for name in ["folder.jpg", "note.sbc", "album.flac"] {
            fs::write(dir.join(name), b"keep").unwrap();
        }
        let owned = dir.join(format!("{}{}", "ab".repeat(32), SUFFIX));
        fs::write(&owned, [0; 128]).unwrap();
        trim(dir, 32).unwrap();
        assert!(!owned.exists());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 3);
    }
}
