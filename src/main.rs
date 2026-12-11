use std::fs::File;

use crate::wav::WavReader;

mod wav;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(path) = std::env::args_os().nth(1) else {
        eprintln!("Usage: audateci <file.wav>");
        return Ok(());
    };
    let mut reader = WavReader::new(File::open(path)?)?;
    println!("{:#?}", reader.info());

    let channels = usize::from(reader.info().spec.channels);
    let mut first_frames = vec![0.0; channels * 8];
    let frames = reader.read_frames(&mut first_frames)?;
    println!(
        "First {frames} frames: {:?}",
        &first_frames[..frames * channels]
    );
    Ok(())
}
