//! Reads only local, bound or adjacent lyric text. No process or network access.
use lofty::file::TaggedFileExt;
use lyric_api::{Bundle, Sheet};
use lyric_format::{file, parse, sibling};
use std::path::Path;

fn source(path: &Path, manual: Option<&str>) -> Option<Sheet> {
    if let Some(manual) = manual {
        let file_path = Path::new(manual);
        let ext = file_path.extension()?.to_str()?.to_lowercase();
        return matches!(ext.as_str(), "lrc" | "ttml" | "yrc" | "txt")
            .then(|| file(file_path))
            .flatten();
    }
    ["ttml", "yrc", "lrc"]
        .iter()
        .find_map(|s| file(&sibling(path, s)))
        .or_else(|| {
            let media = lofty::read_from_path(path).ok()?;
            let raw = media
                .primary_tag()
                .or(media.first_tag())?
                .get_string(&lofty::tag::ItemKey::Lyrics)?;
            (raw.len() <= 2_000_000).then(|| parse(raw))
        })
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("load") {
        return Err("operation".into());
    }
    let path = args.next().ok_or("missing file")?;
    let sheet = source(Path::new(&path), args.next().as_deref()).unwrap_or_default();
    serde_json::to_writer(
        std::io::stdout(),
        &Bundle {
            sheet,
            translation: None,
        },
    )?;
    Ok(())
}
