//! Turns audio content into audio assets.

mod opus;
mod pcm;
mod resample;

pub use opus::*;
pub use pcm::*;

use crate::{AssetProcessingError, content::AudioContent};

use super::settings::{SettingValue, SettingsError};

/// The names that a Content Config selects one [`Channel`] by.
pub(crate) const CHANNELS: &[&str] = &["source", "mono", "stereo"];

/// Which channels a processor writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Channel {
    /// The Channel Count of the content, unchanged.
    #[default]
    Source,
    /// One channel, every source channel folded into it.
    Mono,
    /// Two channels.
    Stereo,
}

impl Channel {
    /// Returns the channel that the setting `value` names.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::WrongKind`] when the value is not a name, and
    /// [`SettingsError::UnknownChoice`] when the name is not one of
    /// [`CHANNELS`].
    pub(crate) fn from_setting(key: &str, value: SettingValue) -> Result<Self, SettingsError> {
        match value.into_text(key)?.as_str() {
            "source" => Ok(Self::Source),
            "mono" => Ok(Self::Mono),
            "stereo" => Ok(Self::Stereo),
            other => Err(SettingsError::unknown_choice(
                key,
                CHANNELS,
                other.to_owned(),
            )),
        }
    }
}

/// The rate that the PCM processor writes at, in hertz.
///
/// A rate of zero is not a rate, so the constructor rejects it and no value can
/// carry one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcmSampleRate(u32);

impl PcmSampleRate {
    /// Creates a rate from `hertz`.
    ///
    /// Returns `None` when `hertz` is zero.
    #[must_use]
    pub fn new(hertz: u32) -> Option<Self> {
        (hertz != 0).then_some(Self(hertz))
    }

    /// Returns the rate in hertz.
    #[must_use]
    pub fn hertz(self) -> u32 {
        self.0
    }
}

impl Default for PcmSampleRate {
    /// Creates the default rate: 48000 Hz.
    fn default() -> Self {
        Self(48_000)
    }
}

/// Folds `content` to the channels that `channel` names, then resamples the
/// result to `sample_rate`.
///
/// Returns the interleaved frames and their Channel Count. The frames stay
/// unchanged when the content already carries `sample_rate`.
///
/// # Errors
///
/// Returns [`AssetProcessingError::Empty`] when the content holds no frames or
/// no channels.
pub(super) fn prepare_frames(
    content: &AudioContent,
    channel: Channel,
    sample_rate: u32,
) -> Result<(Vec<i16>, u16), AssetProcessingError> {
    if content.frames().is_empty() || content.channel_count() == 0 {
        log::error!("the audio content holds no frames");
        return Err(AssetProcessingError::Empty);
    }

    let (frames, channel_count) = fold(content.frames(), content.channel_count(), channel);
    let frames = if sample_rate == content.sample_rate() {
        frames
    } else {
        resample::resample(&frames, content.sample_rate(), sample_rate, channel_count)
    };
    Ok((frames, channel_count))
}

/// Folds `frames` to the channels that `channel` names, and returns them with
/// their Channel Count.
pub(super) fn fold(frames: &[i16], source_channel_count: u16, channel: Channel) -> (Vec<i16>, u16) {
    let source = usize::from(source_channel_count);
    match channel {
        Channel::Source => (frames.to_vec(), source_channel_count),
        Channel::Mono => (frames.chunks_exact(source).map(average).collect(), 1),
        Channel::Stereo if source == 1 => (
            frames.iter().flat_map(|&sample| [sample, sample]).collect(),
            2,
        ),
        Channel::Stereo if source == 2 => (frames.to_vec(), 2),
        Channel::Stereo => (
            frames
                .chunks_exact(source)
                .flat_map(|frame| [frame[0], frame[1]])
                .collect(),
            2,
        ),
    }
}

/// Returns the mean of the samples of one frame.
fn average(frame: &[i16]) -> i16 {
    let count = frame.len() as i64;
    let sum: i64 = frame.iter().map(|&sample| i64::from(sample)).sum();
    i16::try_from((sum + count / 2) / count).expect("the mean of 16-bit samples is a 16-bit sample")
}
