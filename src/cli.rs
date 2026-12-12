use std::path::PathBuf;

/// A simple CLI tool for audio analysis
#[derive(Debug, clap::Parser)]
#[command(version, about)]
pub struct Cli {
    pub path: PathBuf,

    /// Number of audio frames to transform (must be a power of two)
    #[arg(long, default_value_t = 4096)]
    pub window_size: usize,

    /// Position in the file to start the window, in seconds
    #[arg(long, default_value_t = 0.0)]
    pub start_seconds: f64,
}
