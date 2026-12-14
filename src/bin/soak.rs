//! Accelerated decode-only reliability check, independent of the audio device.
use rodio::Source;
use side_b::media::*;
fn main() -> Result<()> {
    let items = files(&std::env::var("SIDEB_TEST_LIBRARY")?);
    if items.is_empty() {
        return Err("no media".into());
    }
    let start = std::time::Instant::now();
    let mut seconds = 0.;
    let mut tracks = 0;
    while seconds < 86400. {
        for path in &items {
            let mut input = decoder(path)?;
            let rate = input.sample_rate().get() as f64 * input.channels().get() as f64;
            let n = input.by_ref().count();
            if n == 0 {
                return Err("zero samples".into());
            }
            seconds += n as f64 / rate;
            tracks += 1;
            if seconds >= 86400. {
                break;
            }
        }
        println!(
            "{tracks} files / {seconds:.1} seconds of decoded PCM / {:.2} wall seconds",
            start.elapsed().as_secs_f64()
        );
    }
    Ok(())
}
