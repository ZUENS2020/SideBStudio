use side_b::{fx, scripts};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    for name in scripts::available() {
        let answer = scripts::run(&name, r#"{"track":{"artist":"夜行"},"api":2}"#)?;
        println!("{} {}", name, answer.message);
    }
    assert!(!scripts::available().is_empty());
    let data = rodio::buffer::SamplesBuffer::new(
        2u16.try_into().unwrap(),
        48000u32.try_into().unwrap(),
        vec![0.4f32; 8192],
    );
    let result: Vec<_> = fx::Filter::new(data, "gain.vst3")?.collect();
    println!("{} samples {} {}", result.len(), result[0], result[8191]);
    assert!(result.iter().all(|x| (*x - 0.2).abs() < 0.001));
    Ok(())
}
