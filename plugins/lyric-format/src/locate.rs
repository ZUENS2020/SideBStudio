//! Local-only lookup. Optional workers share these rules, the host never
//! needs to parse LRC or platform-specific exports.
use lyric_api::Lookup;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn fold(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
fn stem(s: &str) -> String {
    let trimmed = s.trim();
    if let Some((idx, rest)) = trimmed.split_once([' ', '.', '-', '_'])
        && idx.len() <= 3
        && idx.chars().all(|c| c.is_ascii_digit())
        && !rest.is_empty()
    {
        return fold(rest);
    }
    fold(trimmed)
}
pub fn candidates(track: &Path, info: &Lookup, suffixes: &[&str]) -> Vec<PathBuf> {
    let Some(parent) = track.parent() else {
        return vec![];
    };
    let mut matches = Vec::<(u8, usize, PathBuf)>::new();
    let base = track.file_stem().unwrap_or_default().to_string_lossy();
    let name = stem(&base);
    let title = fold(&info.title);
    let artist = fold(&info.artist);
    let full = artist.clone() + &title;
    let reversed = title.clone() + &artist;
    let mut dirs = vec![(parent.to_owned(), false, 0u8)];
    for sub in ["Lyrics", "Lyric", "lyrics", "lyric", "歌词"] {
        let dir = parent.join(sub);
        if dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            dirs.push((dir, false, 1))
        }
    }
    if !info.directory.is_empty() {
        let dir = PathBuf::from(&info.directory);
        if dir != parent && dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            // The stack visits album-local directories before an overlapping export.
            dirs.insert(0, (dir, true, 0))
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut budget = 30000usize;
    while let Some((folder, external, depth)) = dirs.pop() {
        if budget == 0 {
            break;
        }
        // macOS volumes can be case sensitive or insensitive. Lyrics and
        // lyrics may name one directory, which must only be scored once.
        #[cfg(unix)]
        let key = {
            use std::os::unix::fs::MetadataExt;
            let Ok(meta) = folder.metadata() else {
                continue;
            };
            (meta.dev(), meta.ino())
        };
        #[cfg(not(unix))]
        let key = if cfg!(windows) {
            folder.to_string_lossy().to_lowercase()
        } else {
            folder.to_string_lossy().into_owned()
        };
        if !seen.insert(key) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for item in entries.flatten() {
            if budget == 0 {
                break;
            }
            budget -= 1;
            let Ok(kind) = item.file_type() else { continue };
            if kind.is_dir() && external && depth < 4 && dirs.len() < 2048 {
                dirs.push((item.path(), true, depth + 1));
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let name_os = item.file_name();
            let Some(file) = name_os.to_str() else {
                continue;
            };
            let Some((index, stub)) = suffixes.iter().enumerate().find_map(|(i, suffix)| {
                let n = file.len().checked_sub(suffix.len() + 1)?;
                (file.as_bytes().get(n) == Some(&b'.')
                    && file[n + 1..].eq_ignore_ascii_case(suffix))
                .then(|| (i, &file[..n]))
            }) else {
                continue;
            };
            let variant = stem(stub);
            let rank = if stub.eq_ignore_ascii_case(&base) {
                0
            } else if !name.is_empty() && variant == name {
                1
            } else if !title.is_empty()
                && !artist.is_empty()
                && (variant == full || variant == reversed)
            {
                2
            } else if !title.is_empty() && (fold(stub) == title || variant == title) {
                3
            } else {
                continue;
            };
            matches.push((
                rank + if external { 8 } else { depth * 4 },
                index,
                item.path(),
            ));
        }
    }
    // Identically ranked ambiguous exports should never attach to a random song.
    matches.sort();
    let mut best = vec![];
    let mut i = 0;
    while i < matches.len() {
        let (rank, ext, path) = &matches[i];
        let mut j = i + 1;
        while j < matches.len() && (matches[j].0, matches[j].1) == (*rank, *ext) {
            j += 1
        }
        if j == i + 1 {
            best.push(path.clone())
        }
        i = j
    }
    best
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_and_album_directory_are_preferred_to_ambiguous_exports() {
        let folder = std::env::temp_dir().join(format!("sb-match-{}", std::process::id()));
        let ext = folder.join("Exports");
        for k in ["A", "B"] {
            fs::create_dir_all(ext.join(k)).unwrap();
            fs::write(ext.join(k).join("行星.lrc"), "x").unwrap();
        }
        fs::create_dir_all(folder.join("Lyrics")).unwrap();
        let hit = folder.join("Lyrics").join("01. 歌手 - 行星.LRC");
        fs::write(&hit, "x").unwrap();
        fs::write(folder.join("行星 (Live).lrc"), "x").unwrap();
        let song = folder.join("原名.mp3");
        let info = Lookup {
            title: "行星".into(),
            artist: "歌手".into(),
            directory: ext.display().to_string(),
        };
        let found = candidates(&song, &info, &["lrc"]);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].canonicalize().unwrap(),
            hit.canonicalize().unwrap()
        );
        fs::remove_dir_all(folder).unwrap()
    }
}
