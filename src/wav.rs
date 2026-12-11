use std::fmt::{self, Display};
use std::io::{self, BufReader, Read, Seek, SeekFrom};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormat {
    PcmU8,
    PcmI16,
    PcmI24,
    PcmI32,
    Float32,
}

impl SampleFormat {
    fn bytes_per_sample(self) -> u16 {
        match self {
            Self::PcmU8 => 1,
            Self::PcmI16 => 2,
            Self::PcmI24 => 3,
            Self::PcmI32 | Self::Float32 => 4,
        }
    }
}

impl Display for SampleFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            SampleFormat::PcmU8 => "PCM u8",
            SampleFormat::PcmI16 => "PCM i16",
            SampleFormat::PcmI24 => "PCM i24",
            SampleFormat::PcmI32 => "PCM i32",
            SampleFormat::Float32 => "FLOAT 32",
        };
        writeln!(f, "{} ({} bytes per sample)", name, self.bytes_per_sample())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSpec {
    pub sample_rate: u32,
    pub channels: u16,
    pub sample_format: SampleFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavInfo {
    pub spec: AudioSpec,
    pub frame_count: u64,
}

#[derive(Debug)]
pub enum WavError {
    Io(std::io::Error),
    InvalidFile(&'static str),
    UnsupportedFormat {
        format_code: u16,
        bits_per_sample: u16,
    },
}

impl fmt::Display for WavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::InvalidFile(reason) => write!(f, "invalid WAV file: {reason}"),
            Self::UnsupportedFormat {
                format_code,
                bits_per_sample,
            } => write!(
                f,
                "unsupported WAV format code {format_code} with {bits_per_sample} bits per sample"
            ),
        }
    }
}

impl std::error::Error for WavError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for WavError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

/// Reads normalized, interleaved frames from an uncompressed RIFF/WAVE file.
pub struct WavReader<R: Read + Seek> {
    inner: BufReader<R>,
    info: WavInfo,
    frames_read: u64,
}

impl<R: Read + Seek> WavReader<R> {
    pub fn new(source: R) -> Result<Self, WavError> {
        let mut inner = BufReader::new(source);
        let mut header = [0u8; 12];
        inner.read_exact(&mut header)?;
        if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
            return Err(WavError::InvalidFile("expected RIFF/WAVE header"));
        }

        let riff_size = u32::from_le_bytes(header[4..8].try_into().unwrap()) as u64;
        let riff_end = 8 + riff_size;
        if riff_end < 12 {
            return Err(WavError::InvalidFile("RIFF size is too small"));
        }

        let file_end = inner.seek(SeekFrom::End(0))?;
        if riff_end > file_end {
            return Err(WavError::InvalidFile("RIFF chunk is truncated"));
        }
        inner.seek(SeekFrom::Start(12))?;

        let mut spec = None;
        let mut data = None;
        while inner.stream_position()? + 8 <= riff_end {
            let mut chunk_header = [0u8; 8];
            inner.read_exact(&mut chunk_header)?;
            let chunk_size = u32::from_le_bytes(chunk_header[4..8].try_into().unwrap()) as u64;
            let chunk_start = inner.stream_position()?;
            let chunk_end = chunk_start + chunk_size;
            let next_chunk = chunk_end + (chunk_size & 1);
            if next_chunk > riff_end {
                return Err(WavError::InvalidFile("chunk extends beyond RIFF size"));
            }

            match &chunk_header[..4] {
                b"fmt " if spec.is_none() => {
                    if chunk_size < 16 {
                        return Err(WavError::InvalidFile("fmt chunk is too short"));
                    }
                    let mut fmt = [0u8; 16];
                    inner.read_exact(&mut fmt)?;
                    spec = Some(parse_format(fmt)?);
                }
                b"data" if data.is_none() => data = Some((chunk_start, chunk_size)),
                _ => {}
            }
            inner.seek(SeekFrom::Start(next_chunk))?;
        }

        let spec = spec.ok_or(WavError::InvalidFile("missing fmt chunk"))?;
        let (data_start, data_size) = data.ok_or(WavError::InvalidFile("missing data chunk"))?;
        let frame_size =
            u64::from(spec.channels) * u64::from(spec.sample_format.bytes_per_sample());
        if data_size % frame_size != 0 {
            return Err(WavError::InvalidFile("data chunk contains a partial frame"));
        }
        inner.seek(SeekFrom::Start(data_start))?;

        Ok(Self {
            inner,
            info: WavInfo {
                spec,
                frame_count: data_size / frame_size,
            },
            frames_read: 0,
        })
    }

    pub fn info(&self) -> WavInfo {
        self.info
    }

    /// Returns frames read; `out` must hold whole interleaved frames.
    pub fn read_frames(&mut self, out: &mut [f64]) -> Result<usize, WavError> {
        let channels = usize::from(self.info.spec.channels);
        if !out.len().is_multiple_of(channels) {
            return Err(WavError::InvalidFile(
                "output buffer must hold whole frames",
            ));
        }

        let capacity = out.len() / channels;
        let remaining = self.info.frame_count - self.frames_read;
        let frames = capacity.min(remaining.try_into().unwrap_or(usize::MAX));
        for sample in &mut out[..frames * channels] {
            *sample = read_sample(&mut self.inner, self.info.spec.sample_format)?;
        }
        self.frames_read += frames as u64;
        Ok(frames)
    }
}

fn parse_format(fmt: [u8; 16]) -> Result<AudioSpec, WavError> {
    let format_code = u16::from_le_bytes([fmt[0], fmt[1]]);
    let channels = u16::from_le_bytes([fmt[2], fmt[3]]);
    let sample_rate = u32::from_le_bytes(fmt[4..8].try_into().unwrap());
    let byte_rate = u32::from_le_bytes(fmt[8..12].try_into().unwrap());
    let block_align = u16::from_le_bytes([fmt[12], fmt[13]]);
    let bits_per_sample = u16::from_le_bytes([fmt[14], fmt[15]]);

    let sample_format = match (format_code, bits_per_sample) {
        (1, 8) => SampleFormat::PcmU8,
        (1, 16) => SampleFormat::PcmI16,
        (1, 24) => SampleFormat::PcmI24,
        (1, 32) => SampleFormat::PcmI32,
        (3, 32) => SampleFormat::Float32,
        _ => {
            return Err(WavError::UnsupportedFormat {
                format_code,
                bits_per_sample,
            });
        }
    };

    if channels == 0 || sample_rate == 0 {
        return Err(WavError::InvalidFile(
            "channel count and sample rate must be nonzero",
        ));
    }
    let expected_align = u32::from(channels) * u32::from(sample_format.bytes_per_sample());
    if u32::from(block_align) != expected_align
        || sample_rate.checked_mul(expected_align) != Some(byte_rate)
    {
        return Err(WavError::InvalidFile(
            "invalid block alignment or byte rate",
        ));
    }

    Ok(AudioSpec {
        sample_rate,
        channels,
        sample_format,
    })
}

fn read_sample(reader: &mut impl Read, format: SampleFormat) -> Result<f64, WavError> {
    let mut bytes = [0u8; 4];
    reader.read_exact(&mut bytes[..usize::from(format.bytes_per_sample())])?;
    Ok(match format {
        SampleFormat::PcmU8 => (f64::from(bytes[0]) - 128.0) / 128.0,
        SampleFormat::PcmI16 => f64::from(i16::from_le_bytes([bytes[0], bytes[1]])) / 32768.0,
        SampleFormat::PcmI24 => {
            let sign = if bytes[2] & 0x80 != 0 { 0xff } else { 0 };
            let signed = i32::from_le_bytes([bytes[0], bytes[1], bytes[2], sign]);
            f64::from(signed) / 8_388_608.0
        }
        SampleFormat::PcmI32 => f64::from(i32::from_le_bytes(bytes)) / 2_147_483_648.0,
        SampleFormat::Float32 => f64::from(f32::from_le_bytes(bytes)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn wav(format_code: u16, bits: u16, channels: u16, samples: &[u8], extra: bool) -> Vec<u8> {
        let sample_rate = 44_100u32;
        let block_align = channels * (bits / 8);
        let mut body = Vec::new();
        if extra {
            body.extend_from_slice(b"JUNK");
            body.extend_from_slice(&3_u32.to_le_bytes());
            body.extend_from_slice(&[1, 2, 3, 0]); // Odd chunks include a padding byte.
        }
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&16_u32.to_le_bytes());
        body.extend_from_slice(&format_code.to_le_bytes());
        body.extend_from_slice(&channels.to_le_bytes());
        body.extend_from_slice(&sample_rate.to_le_bytes());
        body.extend_from_slice(&(sample_rate * u32::from(block_align)).to_le_bytes());
        body.extend_from_slice(&block_align.to_le_bytes());
        body.extend_from_slice(&bits.to_le_bytes());
        body.extend_from_slice(b"data");
        body.extend_from_slice(&(samples.len() as u32).to_le_bytes());
        body.extend_from_slice(samples);
        if !samples.len().is_multiple_of(2) {
            body.push(0);
        }

        let mut file = Vec::new();
        file.extend_from_slice(b"RIFF");
        file.extend_from_slice(&(body.len() as u32 + 4).to_le_bytes());
        file.extend_from_slice(b"WAVE");
        file.extend_from_slice(&body);
        file
    }

    #[test]
    fn reads_stereo_pcm16_in_frame_order() {
        let mut samples = Vec::new();
        for sample in [-32768_i16, 32767, 0, 16384] {
            samples.extend_from_slice(&sample.to_le_bytes());
        }
        let mut reader = WavReader::new(Cursor::new(wav(1, 16, 2, &samples, true))).unwrap();
        assert_eq!(reader.info().frame_count, 2);
        assert_eq!(reader.info().spec.sample_format, SampleFormat::PcmI16);

        let mut output = [0.0; 2];
        assert_eq!(reader.read_frames(&mut output).unwrap(), 1);
        assert_eq!(output, [-1.0, 32767.0 / 32768.0]);
        assert_eq!(reader.read_frames(&mut output).unwrap(), 1);
        assert_eq!(output, [0.0, 0.5]);
        assert_eq!(reader.read_frames(&mut output).unwrap(), 0);
    }

    #[test]
    fn sign_extends_pcm24_and_centers_pcm8() {
        let mut pcm24 = WavReader::new(Cursor::new(wav(
            1,
            24,
            1,
            &[0, 0, 0x80, 0xff, 0xff, 0x7f],
            false,
        )))
        .unwrap();
        let mut output = [0.0; 2];
        assert_eq!(pcm24.read_frames(&mut output).unwrap(), 2);
        assert_eq!(output, [-1.0, 8_388_607.0 / 8_388_608.0]);

        let mut pcm8 = WavReader::new(Cursor::new(wav(1, 8, 1, &[0, 128, 255], false))).unwrap();
        let mut output = [0.0; 3];
        assert_eq!(pcm8.read_frames(&mut output).unwrap(), 3);
        assert_eq!(output, [-1.0, 0.0, 127.0 / 128.0]);
    }

    #[test]
    fn reads_float32_and_rejects_partial_frames() {
        let samples = [(-0.25_f32).to_le_bytes(), 1.5_f32.to_le_bytes()].concat();
        let mut reader = WavReader::new(Cursor::new(wav(3, 32, 1, &samples, false))).unwrap();
        let mut output = [0.0; 2];
        assert_eq!(reader.read_frames(&mut output).unwrap(), 2);
        assert_eq!(output, [-0.25, 1.5]);

        let invalid = wav(1, 16, 2, &[0, 1], false);
        assert!(matches!(
            WavReader::new(Cursor::new(invalid)),
            Err(WavError::InvalidFile("data chunk contains a partial frame"))
        ));
    }
}
