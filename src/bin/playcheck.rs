use side_b::{deck::*, media::*};
use std::{thread::sleep, time::Duration};
fn main() -> Result<()> {
    let mut d = Deck::load(rusqlite::Connection::open_in_memory()?);
    d.s.volume = 0.;
    let songs = files(&std::env::var("SIDEB_TEST_LIBRARY")?);
    let mut test = vec![];
    for ext in [".ncm", ".mp3"] {
        test.push(track(
            songs
                .iter()
                .find(|x| x.ends_with(ext))
                .ok_or("missing sample")?,
        ))
    }
    d.install(test);
    d.play_view(0)?;
    sleep(Duration::from_millis(800));
    d.tick()?;
    assert!(d.s.pos > 0.15);
    let t = d.s.pos;
    d.browse(1);
    sleep(Duration::from_millis(400));
    d.tick()?;
    assert!(d.s.pos > t && d.current() == Some(0) && d.preview() == Some(1));
    d.toggle()?;
    sleep(Duration::from_millis(120));
    d.tick()?;
    let p = d.s.pos;
    sleep(Duration::from_millis(320));
    d.tick()?;
    assert!((d.s.pos - p).abs() < 0.06);
    d.toggle()?;
    d.seek(0.5)?;
    sleep(Duration::from_millis(420));
    d.tick()?;
    assert!((d.s.pos - d.tracks[0].seconds * 0.5).abs() < 1.);
    d.skip(1)?;
    sleep(Duration::from_millis(600));
    d.tick()?;
    assert!(d.s.pos > 0.1 && d.current() == Some(1));
    println!("PASS: device, preview continuity, pause, resume, seek, next; app gain 0");
    Ok(())
}
