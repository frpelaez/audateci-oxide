use std::fs::File;

use anyhow::{Context, Result, bail};
use audateci::{
    cli::Cli,
    complex::c128,
    fft::{apply_hanning_window, fft_in_place},
    wav::WavReader,
};
use clap::Parser;

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.window_size == 0 || !cli.window_size.is_power_of_two() {
        bail!("window size must be a nonzero power of two");
    }
    if !cli.start_seconds.is_finite() || cli.start_seconds < 0.0 {
        bail!("start time must be a finite, nonnegative number");
    }

    let file =
        File::open(&cli.path).with_context(|| format!("could not open {}", cli.path.display()))?;
    let mut reader =
        WavReader::new(file).with_context(|| format!("could not decode {}", cli.path.display()))?;
    let info = reader.info();
    let channels = usize::from(info.spec.channels);
    let start_frame = (cli.start_seconds * f64::from(info.spec.sample_rate)).floor() as u64;
    if start_frame >= info.frame_count {
        bail!("start time is beyond the audio data");
    }

    // Discard frames before the requested window without loading the whole file.
    let mut scratch = vec![0.0; channels * 4096];
    let mut frames_to_skip = start_frame;
    while frames_to_skip > 0 {
        let requested = frames_to_skip.min(4096) as usize;
        let read = reader.read_frames(&mut scratch[..requested * channels])?;
        if read == 0 {
            bail!("audio ended while seeking to start time");
        }
        frames_to_skip -= read as u64;
    }

    let mut interleaved = vec![0.0; cli.window_size * channels];
    let frames_read = reader.read_frames(&mut interleaved)?;
    let mut mono = vec![0.0; cli.window_size];
    for (sample, frame) in mono
        .iter_mut()
        .zip(interleaved.chunks_exact(channels).take(frames_read))
    {
        *sample = frame[0];
    }
    apply_hanning_window(&mut mono);
    let mut spectrum: Vec<c128> = mono.into_iter().map(c128::from).collect();
    fft_in_place(&mut spectrum).context("could not transform audio window")?;

    let mut peaks: Vec<_> = spectrum[..=cli.window_size / 2]
        .iter()
        .enumerate()
        .map(|(bin, value)| (bin, value.abs() / cli.window_size as f64))
        .filter(|(_, magnitude)| magnitude.is_finite())
        .collect();
    peaks.sort_by(|a, b| b.1.total_cmp(&a.1));

    println!(
        "Audio: {} Hz, {} channel(s), {} frames",
        info.spec.sample_rate, channels, info.frame_count
    );
    println!(
        "  FFT: {} frames from {:.3} s ({} frames read, channel 1, Hann window)",
        cli.window_size, cli.start_seconds, frames_read
    );
    println!(
        "Frequency resolution: {:.2} Hz/bin",
        f64::from(info.spec.sample_rate) / cli.window_size as f64
    );
    println!("Strongest frequencies:");
    for (bin, magnitude) in peaks.into_iter().take(10) {
        let frequency = bin as f64 * f64::from(info.spec.sample_rate) / cli.window_size as f64;
        println!("  {frequency:9.2} Hz  magnitude {magnitude:.6}");
    }
    Ok(())
}
