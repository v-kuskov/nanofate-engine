//! Encodes audio content into the Opus variant of the audio asset.

use assets::AudioAsset;
use opus::{Application, Bitrate as OpusBitrate, Channels, Encoder};

use crate::{AssetProcessingError, content::AudioContent, processor::ContentProcessor};

use super::{Channel, fold, resample};

/// The size of the buffer the encoder writes one packet into, as its
/// documentation bounds it.
const MAX_PACKET_BYTES: usize = 4000;

/// One encoded frame lasts 20 ms, so a second holds this many frames.
const FRAMES_PER_SECOND: u32 = 50;

/// The rate a decoder writes by default, which is the rate the counts of the
/// asset are in.
const DECODER_RATE: u32 = 48_000;

/// The rate the encoder writes at.
///
/// These are the five rates the encoder accepts. The encoder rejects 44100 Hz
/// and 22050 Hz, so the set is closed and a rate it cannot encode is impossible
/// to construct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpusSampleRate {
    /// 8000 Hz.
    Hz8000,
    /// 12000 Hz.
    Hz12000,
    /// 16000 Hz.
    Hz16000,
    /// 24000 Hz.
    Hz24000,
    /// 48000 Hz.
    #[default]
    Hz48000,
}

impl OpusSampleRate {
    /// Returns the rate in hertz.
    #[must_use]
    pub fn hertz(self) -> u32 {
        match self {
            Self::Hz8000 => 8000,
            Self::Hz12000 => 12000,
            Self::Hz16000 => 16000,
            Self::Hz24000 => 24000,
            Self::Hz48000 => 48000,
        }
    }
}

/// The size knob: the bits per second the encoder aims for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bitrate {
    /// 16 kbit/s.
    Kbit16,
    /// 24 kbit/s.
    Kbit24,
    /// 32 kbit/s.
    Kbit32,
    /// 48 kbit/s.
    Kbit48,
    /// 64 kbit/s.
    Kbit64,
    /// 96 kbit/s.
    #[default]
    Kbit96,
    /// 128 kbit/s.
    Kbit128,
    /// 192 kbit/s.
    Kbit192,
    /// 256 kbit/s.
    Kbit256,
}

impl Bitrate {
    /// Returns the bitrate in bits per second.
    #[must_use]
    pub fn bits_per_second(self) -> i32 {
        match self {
            Self::Kbit16 => 16_000,
            Self::Kbit24 => 24_000,
            Self::Kbit32 => 32_000,
            Self::Kbit48 => 48_000,
            Self::Kbit64 => 64_000,
            Self::Kbit96 => 96_000,
            Self::Kbit128 => 128_000,
            Self::Kbit192 => 192_000,
            Self::Kbit256 => 256_000,
        }
    }
}

/// The effort knob: how hard the encoder works for the bytes it spends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioQuality {
    /// Level 0.
    Quality0,
    /// Level 1.
    Quality1,
    /// Level 2.
    Quality2,
    /// Level 3.
    Quality3,
    /// Level 4.
    Quality4,
    /// Level 5.
    Quality5,
    /// Level 6.
    #[default]
    Quality6,
    /// Level 7.
    Quality7,
    /// Level 8.
    Quality8,
    /// Level 9.
    Quality9,
    /// Level 10.
    Quality10,
}

impl AudioQuality {
    /// Returns the level of the encoder complexity, from 0 through 10.
    #[must_use]
    pub fn level(self) -> i32 {
        match self {
            Self::Quality0 => 0,
            Self::Quality1 => 1,
            Self::Quality2 => 2,
            Self::Quality3 => 3,
            Self::Quality4 => 4,
            Self::Quality5 => 5,
            Self::Quality6 => 6,
            Self::Quality7 => 7,
            Self::Quality8 => 8,
            Self::Quality9 => 9,
            Self::Quality10 => 10,
        }
    }
}

/// The two settings of the Opus processor that shape the bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpusSettings {
    /// The bits per second the encoder aims for.
    pub bitrate: Bitrate,
    /// The effort the encoder spends on the bytes.
    pub audio_quality: AudioQuality,
}

impl OpusSettings {
    /// Creates the default settings: 96 kbit/s at Audio Quality 6.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the bits per second the encoder aims for.
    #[must_use]
    pub fn with_bitrate(mut self, bitrate: Bitrate) -> Self {
        self.bitrate = bitrate;
        self
    }

    /// Sets the effort the encoder spends on the bytes.
    #[must_use]
    pub fn with_audio_quality(mut self, audio_quality: AudioQuality) -> Self {
        self.audio_quality = audio_quality;
        self
    }
}

/// Encodes audio content into the Opus variant of the audio asset.
///
/// The processor folds the channels to its Channel setting, resamples to its
/// Opus Sample Rate setting, and encodes the frames as 20 ms packets. It
/// resamples only when the target differs from the Sample Rate of the content.
pub struct OpusProcessor {
    sample_rate: OpusSampleRate,
    channel: Channel,
    settings: OpusSettings,
}

impl OpusProcessor {
    /// Creates a processor that writes 48000 Hz with the Channel Count of the
    /// content, at 96 kbit/s and Audio Quality 6.
    #[must_use]
    pub fn new() -> Self {
        Self {
            sample_rate: OpusSampleRate::default(),
            channel: Channel::Source,
            settings: OpusSettings::new(),
        }
    }

    /// Sets the rate the encoder writes at.
    #[must_use]
    pub fn with_sample_rate(mut self, sample_rate: OpusSampleRate) -> Self {
        self.sample_rate = sample_rate;
        self
    }

    /// Sets which channels the processor writes.
    ///
    /// The encoder takes one or two channels, so content with more than two
    /// channels fails processing unless the setting folds it.
    #[must_use]
    pub fn with_channel(mut self, channel: Channel) -> Self {
        self.channel = channel;
        self
    }

    /// Sets the two settings that shape the bytes.
    #[must_use]
    pub fn with_settings(mut self, settings: OpusSettings) -> Self {
        self.settings = settings;
        self
    }
}

impl Default for OpusProcessor {
    fn default() -> Self {
        Self::new()
    }
}

impl ContentProcessor<AudioContent, AudioAsset> for OpusProcessor {
    /// Encodes `content` into the Opus variant.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError::Empty`] when the content holds no frames
    /// or no channels, [`AssetProcessingError::InvalidContent`] when the content
    /// keeps more than two channels, and [`AssetProcessingError::Overflow`] when
    /// the frame count exceeds a `u32`.
    fn process(&self, content: AudioContent) -> Result<AudioAsset, AssetProcessingError> {
        if content.frames().is_empty() || content.channel_count() == 0 {
            log::error!("the audio content holds no frames");
            return Err(AssetProcessingError::Empty);
        }

        let (frames, channel_count) = fold(content.frames(), content.channel_count(), self.channel);
        let sample_rate = self.sample_rate.hertz();
        let frames = if sample_rate == content.sample_rate() {
            frames
        } else {
            resample::resample(&frames, content.sample_rate(), sample_rate, channel_count)
        };

        // The asset carries no rate, so both counts are in the frames a decoder
        // writes at 48000 Hz. The scale is exact for every rate of the closed
        // set, and it keeps the counts the same length in time: 52 frames of
        // 8000 Hz are the 312 frames of 48000 Hz that a decoder discards.
        let scale = DECODER_RATE / sample_rate;

        // The frame count is the count after resampling, because the resampler
        // changes it. A source count would cut the wrong run at every other
        // rate.
        let frame_count = u32::try_from(frames.len() / usize::from(channel_count))
            .map_err(|_| AssetProcessingError::Overflow)?
            .checked_mul(scale)
            .ok_or(AssetProcessingError::Overflow)?;

        let channels = match channel_count {
            1 => Channels::Mono,
            2 => Channels::Stereo,
            _ => {
                log::error!("the encoder takes one or two channels, not {channel_count}");
                return Err(AssetProcessingError::InvalidContent);
            }
        };

        // A fresh encoder per call keeps two runs over the same content equal.
        let mut encoder = Encoder::new(sample_rate, channels, Application::Audio)
            .expect("the encoder takes a rate of the closed set and one or two channels");
        encoder
            .set_bitrate(OpusBitrate::Bits(self.settings.bitrate.bits_per_second()))
            .expect("the encoder takes a positive bitrate");
        encoder
            .set_complexity(self.settings.audio_quality.level())
            .expect("the encoder takes a complexity from 0 through 10");

        // The lookahead is the delay of the filter of the encoder. The decoder
        // discards that many frames from the head of its output, so the encoder
        // must see that many frames more than the asset stores. Without the
        // padding the decoder writes fewer frames than the stored count and the
        // trim of the tail runs off the end. The padding is silence, so it costs
        // one tail packet that the decoder discards.
        let lookahead = usize::try_from(
            encoder
                .get_lookahead()
                .expect("the encoder reports its lookahead"),
        )
        .expect("the encoder lookahead is a positive frame count");
        let pre_skip = u32::try_from(lookahead)
            .ok()
            .and_then(|lookahead| lookahead.checked_mul(scale))
            .ok_or(AssetProcessingError::Overflow)?;

        let mut samples = frames;
        samples.resize(samples.len() + lookahead * usize::from(channel_count), 0);

        // The encoder takes whole 20 ms frames only, so the tail is zero padded
        // to the next frame border.
        let step = (sample_rate / FRAMES_PER_SECOND) as usize * usize::from(channel_count);
        let remainder = samples.len() % step;
        if remainder != 0 {
            samples.resize(samples.len() + step - remainder, 0);
        }

        let mut packets = Vec::with_capacity(samples.len() / step);
        let mut buffer = [0u8; MAX_PACKET_BYTES];
        for frame in samples.chunks_exact(step) {
            let length = encoder
                .encode(frame, &mut buffer)
                .expect("the encoder takes one 20 ms frame of interleaved samples");
            packets.push(buffer[..length].to_vec());
        }

        Ok(AudioAsset::Opus {
            channel_count,
            pre_skip,
            frame_count,
            packets,
        })
    }
}
