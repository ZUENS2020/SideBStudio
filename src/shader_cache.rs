//! Bounded ANGLE program cache. The renderer can encounter a new shader
//! well after startup, for example while downscaling a moving cover.
use i_slint_renderer_skia::opengl_surface::programs::{self, Programs};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

const LIMIT: usize = 512 * 1024 + 128 * 70;
const FILE: &str = "startup-gpu-v1.bin";

fn read(path: &Path) -> Option<Programs> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(LIMIT as u64 + 33)
        .read_to_end(&mut bytes)
        .ok()?;
    let (checksum, mut data) = bytes.split_at_checked(32)?;
    if data.len() > LIMIT || checksum != &Sha256::digest(data)[..] {
        return None;
    }
    let mut programs = Programs::new();
    let mut total = 0;
    while !data.is_empty() {
        let key_size = *data.first()? as usize;
        let size = u32::from_le_bytes(data.get(1..5)?.try_into().ok()?) as usize;
        total += size;
        if total > 512 * 1024
            || programs.len() >= 128
            || key_size == 0
            || key_size > 64
            || size == 0
            || size > 128 * 1024
        {
            return None;
        }
        let (key, rest) = data[5..].split_at_checked(key_size)?;
        let (blob, next) = rest.split_at_checked(size)?;
        programs.insert(key.to_vec(), blob.to_vec());
        data = next;
    }
    Some(programs)
}

fn write(dir: &Path, entries: Programs) -> io::Result<()> {
    let mut data = Vec::new();
    for (key, blob) in entries {
        data.push(key.len() as u8);
        data.extend_from_slice(&(blob.len() as u32).to_le_bytes());
        data.extend_from_slice(&key);
        data.extend_from_slice(&blob);
    }
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(&Sha256::digest(&data))?;
    temp.write_all(&data)?;
    temp.persist(dir.join(FILE))?;
    Ok(())
}

pub fn prime() {
    programs::prime(
        read(&side_b::platform::home().join(FILE)).unwrap_or_default(),
        schedule,
    );
}

fn schedule() {
    // ANGLE can call from the driver thread. No file IO, GL calls or
    // waiting there. One wake-up covers the entire compilation burst.
    let _ = slint::invoke_from_event_loop(|| {
        slint::Timer::single_shot(std::time::Duration::from_millis(550), || {
            let _ = std::thread::Builder::new()
                .name("shader-cache".into())
                .spawn(|| {
                    static WRITER: std::sync::Mutex<()> = std::sync::Mutex::new(());
                    let Ok(_guard) = WRITER.lock() else { return };
                    let dir = side_b::platform::home();
                    let changes = programs::take_pending();
                    let previous = read(&dir.join(FILE)).unwrap_or_default();
                    let _ = write(&dir, programs::merge(previous, changes));
                });
        });
    });
}

#[test]
fn delayed_cover_programs_keep_earlier_programs_and_stay_bounded() {
    let early = Programs::from([(vec![1], vec![2; 1024])]);
    let mut updates = Programs::new();
    for i in 2..=150 {
        updates.insert(vec![i], vec![3; 4096]);
    }
    let entries = programs::merge(early, updates);
    assert_eq!(entries[&vec![1]].len(), 1024);
    assert!(entries.contains_key(&vec![2]));
    assert!(entries.len() <= 128 && entries.values().map(Vec::len).sum::<usize>() <= 512 * 1024);
}

#[test]
fn round_trip_and_discard_corrupt_data() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(FILE);
    let entries = Programs::from([(vec![1, 2], vec![7; 1000]), (vec![3], vec![4; 32])]);
    write(dir.path(), entries.clone()).unwrap();
    assert_eq!(read(&file), Some(entries));
    let mut data = fs::read(&file).unwrap();
    data[40] ^= 1;
    fs::write(&file, data).unwrap();
    assert!(read(&file).is_none());
    fs::write(&file, [0; 30]).unwrap();
    assert!(read(&file).is_none());
}
