//! Packs audio content into the PCM variant of the audio asset.

use assets::AudioAsset;

use crate::{AssetProcessingError, content::AudioContent, processor::ContentProcessor};

use super::{Channel, resample};

/// Packs audio content into the PCM variant of the audio asset.
///
/// The processor folds the channels to its Channel setting, then resamples to
/// its Sample Rate setting. It resamples only when the target differs from the
/// Sample Rate of the content, so content at the target rate keeps its frames
/// unchanged.
pub struct PcmProcessor {
    sample_rate: u32,
    channel: Channel,
}

impl PcmProcessor {
    /// Creates a processor that writes 48000 Hz with the Channel Count of the
    /// content.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sample_rate: 48000,
            channel: Channel::Source,
        }
    }

    /// Sets the Sample Rate of the asset.
    #[must_use]
    pub fn with_sample_rate(mut self, sample_rate: u32) -> Self {
        self.sample_rate = sample_rate;
        self
    }

    /// Sets which channels the processor writes.
    ///
    /// [`Channel::Source`] keeps the Channel Count of the content,
    /// [`Channel::Mono`] averages every source channel into one, and
    /// [`Channel::Stereo`] duplicates a mono source, passes a stereo source
    /// through, and keeps the first two channels of a source with more than
    /// two.
    #[must_use]
    pub fn with_channel(mut self, channel: Channel) -> Self {
        self.channel = channel;
        self
    }
}

impl Default for PcmProcessor {
    fn default() -> Self {
        Self::new()
    }
}

impl ContentProcessor<AudioContent, AudioAsset> for PcmProcessor {
    /// Packs `content` into the PCM variant.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError::Empty`] when the content holds no
    /// frames or no channels.
    fn process(&self, content: AudioContent) -> Result<AudioAsset, AssetProcessingError> {
        if content.frames().is_empty() || content.channel_count() == 0 {
            log::error!("the audio content holds no frames");
            return Err(AssetProcessingError::Empty);
        }

        let (frames, channel_count) = fold(content.frames(), content.channel_count(), self.channel);
        let frames = if self.sample_rate == content.sample_rate() {
            frames
        } else {
            resample::resample(
                &frames,
                content.sample_rate(),
                self.sample_rate,
                channel_count,
            )
        };

        Ok(AudioAsset::Pcm {
            sample_rate: self.sample_rate,
            channel_count,
            frames,
        })
    }
}

/// Folds `frames` to the channels that `channel` names, and returns them with
/// their Channel Count.
fn fold(frames: &[i16], source_channel_count: u16, channel: Channel) -> (Vec<i16>, u16) {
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
