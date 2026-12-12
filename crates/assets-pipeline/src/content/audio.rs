// SPDX-License-Identifier: GPL-3.0-or-later

//! Decodes a source audio file into interleaved 16-bit samples with FFmpeg.

use std::ffi::{OsStr, OsString};
use std::fmt;

use vfs::{Vfs, VfsPath};

use crate::{AssetImportError, tool};

use super::{Content, ContentImporter, Reads};

/// The audio of one source file: its Sample Rate, its Channel Count and its
/// interleaved 16-bit frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioContent {
    sample_rate: u32,
    channel_count: u16,
    frames: Vec<i16>,
}

impl AudioContent {
    /// Creates content from `frames`, which hold `channel_count` interleaved
    /// 16-bit samples per frame.
    #[must_use]
    pub fn new(sample_rate: u32, channel_count: u16, frames: Vec<i16>) -> Self {
        Self {
            sample_rate,
            channel_count,
            frames,
        }
    }

    /// Returns the sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Returns the channel count.
    #[must_use]
    pub fn channel_count(&self) -> u16 {
        self.channel_count
    }

    /// Interleaved 16-bit samples, frame by frame.
    #[must_use]
    pub fn frames(&self) -> &[i16] {
        &self.frames
    }

    /// Returns the number of frames per channel, which is `frames().len()` divided
    /// by the Channel Count. It is a count of frames and not the length of the
    /// sample run.
    ///
    /// Returns 0 when the Channel Count is zero, because no run of samples
    /// splits into frames without a channel.
    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.frames
            .len()
            .checked_div(usize::from(self.channel_count))
            .unwrap_or(0)
    }
}

impl Content for AudioContent {}

/// Loads audio content from a source file through a [`Vfs`].
pub struct AudioImporter<'vfs> {
    vfs: &'vfs Vfs,
}

impl<'vfs> fmt::Debug for AudioImporter<'vfs> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AudioImporter")
            .finish_non_exhaustive()
    }
}

impl<'vfs> AudioImporter<'vfs> {
    /// Creates an importer that reads through `vfs`.
    #[must_use]
    pub fn new(vfs: &'vfs Vfs) -> Self {
        Self { vfs }
    }
}

impl ContentImporter<AudioContent> for AudioImporter<'_> {
    fn import_recording(
        &self,
        source: &VfsPath,
        reads: &Reads,
    ) -> Result<AudioContent, AssetImportError> {
        let bytes = self.vfs.load(source)?;
        reads.record(source);
        let probe = probe(&bytes)?;
        let frames = decode(&bytes, probe.channel_count)?;
        Ok(AudioContent::new(
            probe.sample_rate,
            probe.channel_count,
            frames,
        ))
    }
}

/// The Sample Rate and Channel Count that the probe reports for the source.
struct Probe {
    sample_rate: u32,
    channel_count: u16,
}

/// Reads the Sample Rate and Channel Count of `bytes` with the media probe.
fn probe(bytes: &[u8]) -> Result<Probe, AssetImportError> {
    let arguments = [
        "-v",
        "error",
        "-select_streams",
        "a:0",
        "-show_entries",
        "stream=sample_rate,channels,sample_fmt",
        "-of",
        "default=noprint_wrappers=1",
        "-i",
        "pipe:0",
    ]
    .map(OsString::from);

    let outcome = tool::run(OsStr::new("ffprobe"), &arguments, bytes)
        .ok_or(AssetImportError::ToolNotPresent)?;

    if !outcome.success {
        log::error!("{}", String::from_utf8_lossy(&outcome.stderr));
        return Err(AssetImportError::Unreadable);
    }

    parse(&String::from_utf8_lossy(&outcome.stdout))
}

/// Reads probe output as key and value lines.
///
/// The probe orders its columns by its own field table and not by the order the
/// caller requests them, so the fields are matched by name.
fn parse(text: &str) -> Result<Probe, AssetImportError> {
    let mut sample_rate = None;
    let mut channel_count = None;
    let mut has_sample_format = false;

    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "sample_rate" => sample_rate = Some(number(value)?),
            "channels" => channel_count = Some(number(value)?),
            "sample_fmt" => has_sample_format = !value.is_empty(),
            _ => {}
        }
    }

    let sample_rate = sample_rate.ok_or(AssetImportError::Unreadable)?;
    let channel_count = channel_count.ok_or(AssetImportError::Unreadable)?;
    if !has_sample_format {
        return Err(AssetImportError::Unreadable);
    }

    let sample_rate = u32::try_from(sample_rate).map_err(|_| AssetImportError::Unreadable)?;
    let channel_count = u16::try_from(channel_count).map_err(|_| AssetImportError::Unreadable)?;
    if sample_rate == 0 || channel_count == 0 {
        return Err(AssetImportError::Unreadable);
    }

    Ok(Probe {
        sample_rate,
        channel_count,
    })
}

/// Reads one probe value as a number.
fn number(value: &str) -> Result<u64, AssetImportError> {
    value.parse().map_err(|_| AssetImportError::Unreadable)
}

/// Decodes `bytes` into the interleaved 16-bit frames that `channel_count`
/// splits.
///
/// The decode performs no conversion. It keeps the Sample Rate and the Channel
/// Count of the source, so it names neither `-ar` nor `-ac`.
///
/// `-xerror` and `-err_detect explode` make a truncated source fail. Without
/// them the tool prints a decoding error, writes a partial result, and exits
/// with success. With them the same source exits with failure and writes
/// nothing.
fn decode(bytes: &[u8], channel_count: u16) -> Result<Vec<i16>, AssetImportError> {
    let arguments = [
        "-v",
        "error",
        "-xerror",
        "-err_detect",
        "explode",
        "-i",
        "pipe:0",
        "-f",
        "s16le",
        "-acodec",
        "pcm_s16le",
        "pipe:1",
    ]
    .map(OsString::from);

    let outcome = tool::run(OsStr::new("ffmpeg"), &arguments, bytes)
        .ok_or(AssetImportError::ToolNotPresent)?;

    if !outcome.success {
        log::error!("{}", String::from_utf8_lossy(&outcome.stderr));
        return Err(AssetImportError::Unreadable);
    }

    let (samples, remainder) = outcome.stdout.as_chunks::<2>();
    if !remainder.is_empty() {
        log::error!("the decoder wrote a partial 16-bit sample");
        return Err(AssetImportError::Unreadable);
    }
    if samples.is_empty() {
        log::error!("the decoder wrote no samples");
        return Err(AssetImportError::Unreadable);
    }
    if !samples.len().is_multiple_of(usize::from(channel_count)) {
        log::error!("the decoder wrote a partial frame");
        return Err(AssetImportError::Unreadable);
    }

    Ok(samples
        .iter()
        .map(|sample| i16::from_le_bytes(*sample))
        .collect())
}

#[cfg(test)]
mod tests {
    use crate::AssetImportError;

    use super::parse;

    #[test]
    fn probe_output_is_read_as_key_and_value_lines() {
        let probe = parse("sample_fmt=s16\r\nsample_rate=44100\r\nchannels=2\r\n").unwrap();

        assert_eq!(probe.sample_rate, 44100);
        assert_eq!(probe.channel_count, 2);
    }

    #[test]
    fn probe_output_missing_a_field_is_unreadable() {
        for text in [
            "sample_rate=44100\nchannels=2\n",
            "sample_fmt=s16\nchannels=2\n",
            "sample_fmt=s16\nsample_rate=44100\n",
        ] {
            assert!(matches!(parse(text), Err(AssetImportError::Unreadable)));
        }
    }

    #[test]
    fn probe_output_with_a_non_numeric_field_is_unreadable() {
        for text in [
            "sample_fmt=s16\nsample_rate=fast\nchannels=2\n",
            "sample_fmt=s16\nsample_rate=44100\nchannels=many\n",
        ] {
            assert!(matches!(parse(text), Err(AssetImportError::Unreadable)));
        }
    }

    #[test]
    fn probe_output_with_a_zero_or_oversized_number_is_unreadable() {
        for text in [
            "sample_fmt=s16\nsample_rate=0\nchannels=2\n",
            "sample_fmt=s16\nsample_rate=44100\nchannels=0\n",
            "sample_fmt=s16\nsample_rate=99999999999\nchannels=2\n",
            "sample_fmt=s16\nsample_rate=44100\nchannels=70000\n",
        ] {
            assert!(matches!(parse(text), Err(AssetImportError::Unreadable)));
        }
    }
}
