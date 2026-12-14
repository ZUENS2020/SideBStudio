use side_b::media::*;
fn main() {
    let root = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("SIDEB_TEST_LIBRARY").ok())
        .expect("pass a local library path");
    let files = files(&root);
    let mut pass = 0;
    let mut covers = 0;
    for p in &files {
        let t = track(p);
        let ok = check(p);
        if ok.is_ok() {
            pass += 1
        }
        if cover(p).is_some() {
            covers += 1
        }
        println!(
            "{} {:.1} {} {:?}",
            p.rsplit('.').next().unwrap(),
            t.seconds,
            t.artist.len(),
            ok
        );
    }
    println!("{} files, {pass} decode+seek, {covers} covers", files.len());
    assert!(pass > 0 && pass == files.len())
}
