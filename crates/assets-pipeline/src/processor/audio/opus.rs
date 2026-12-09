//! Encodes audio content into the Opus variant of the audio asset.

use assets::AudioAsset;
use opus::{Application, Bitrate as OpusBitrate, Channels, Encoder};

use crate::{
    AssetProcessingError,
    content::AudioContent,
    dependency::DependencyContext,
    processor::{
        ContentProcessor,
        settings::{FieldDefault, FieldDescriptor, FieldKind, SettingValue, SettingsError},
    },
};

use super::{CHANNELS, Channel, prepare_frames};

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

/// The names that a Content Config selects one [`OpusSampleRate`] by.
const SAMPLE_RATES: &[&str] = &["8000", "12000", "16000", "24000", "48000"];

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

/// The bits per second that the encoder aims for.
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

/// The names that a Content Config selects one [`Bitrate`] by.
const BITRATES: &[&str] = &[
    "16000", "24000", "32000", "48000", "64000", "96000", "128000", "192000", "256000",
];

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

/// The effort that the encoder spends on the bytes it writes, as a level from
/// 0 through 10.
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

/// The Processor Settings of the Opus processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OpusSettings {
    /// The rate that the encoder writes at.
    pub sample_rate: OpusSampleRate,
    /// The channels that the processor writes.
    pub channel: Channel,
    /// The bits per second the encoder aims for.
    pub bitrate: Bitrate,
    /// The effort the encoder spends on the bytes.
    pub audio_quality: AudioQuality,
}

impl OpusSettings {
    /// The name that a Content Config selects the Opus processor by.
    pub const NAME: &'static str = "opus";

    /// One descriptor per field, in the order that an editor draws them.
    pub const FIELDS: &'static [FieldDescriptor] = &[
        FieldDescriptor::new(
            "sample_rate",
            FieldKind::Choice(SAMPLE_RATES),
            Some(FieldDefault::Choice("48000")),
        ),
        FieldDescriptor::new(
            "channel",
            FieldKind::Choice(CHANNELS),
            Some(FieldDefault::Choice("source")),
        ),
        FieldDescriptor::new(
            "bitrate",
            FieldKind::Choice(BITRATES),
            Some(FieldDefault::Choice("96000")),
        ),
        FieldDescriptor::new(
            "quality",
            FieldKind::Integer { min: 0, max: 10 },
            Some(FieldDefault::Integer(6)),
        ),
    ];

    /// Creates the default settings: 48000 Hz at the Channel Count of the
    /// content, at 96 kbit/s and Audio Quality 6.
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

    /// Applies one key of the Processor Settings.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::UnknownField`] when the settings hold no field
    /// of `key`, [`SettingsError::WrongKind`] when `value` is of another kind
    /// than the field holds, [`SettingsError::UnknownChoice`] when a name is not
    /// one of the closed set of the field, and [`SettingsError::OutOfRange`]
    /// when the Audio Quality lies outside 0 through 10.
    pub fn apply(&mut self, key: &str, value: SettingValue) -> Result<(), SettingsError> {
        match key {
            "sample_rate" => {
                self.sample_rate = match value.into_text(key)?.as_str() {
                    "8000" => OpusSampleRate::Hz8000,
                    "12000" => OpusSampleRate::Hz12000,
                    "16000" => OpusSampleRate::Hz16000,
                    "24000" => OpusSampleRate::Hz24000,
                    "48000" => OpusSampleRate::Hz48000,
                    other => {
                        return Err(SettingsError::unknown_choice(
                            key,
                            SAMPLE_RATES,
                            other.to_owned(),
                        ));
                    }
                };
            }
            "channel" => self.channel = Channel::from_setting(key, value)?,
            "bitrate" => {
                self.bitrate = match value.into_text(key)?.as_str() {
                    "16000" => Bitrate::Kbit16,
                    "24000" => Bitrate::Kbit24,
                    "32000" => Bitrate::Kbit32,
                    "48000" => Bitrate::Kbit48,
                    "64000" => Bitrate::Kbit64,
                    "96000" => Bitrate::Kbit96,
                    "128000" => Bitrate::Kbit128,
                    "192000" => Bitrate::Kbit192,
                    "256000" => Bitrate::Kbit256,
                    other => {
                        return Err(SettingsError::unknown_choice(
                            key,
                            BITRATES,
                            other.to_owned(),
                        ));
                    }
                };
            }
            "quality" => {
                self.audio_quality = match value.into_integer(key, 0, 10)? {
                    0 => AudioQuality::Quality0,
                    1 => AudioQuality::Quality1,
                    2 => AudioQuality::Quality2,
                    3 => AudioQuality::Quality3,
                    4 => AudioQuality::Quality4,
                    5 => AudioQuality::Quality5,
                    6 => AudioQuality::Quality6,
                    7 => AudioQuality::Quality7,
                    8 => AudioQuality::Quality8,
                    9 => AudioQuality::Quality9,
                    _ => AudioQuality::Quality10,
                };
            }
            _ => return Err(SettingsError::unknown(key)),
        }
        Ok(())
    }
}

/// Encodes audio content into the Opus variant of the audio asset.
///
/// The processor folds the channels to its Channel setting, resamples to its
/// Opus Sample Rate setting, and encodes the frames as 20 ms packets. It
/// resamples only when the target differs from the Sample Rate of the content.
#[derive(Debug)]
pub struct OpusProcessor {
    settings: OpusSettings,
}

impl OpusProcessor {
    /// Creates a processor that encodes Audio Content with `settings`.
    ///
    /// The encoder takes one or two channels, so content with more than two
    /// channels fails processing unless the settings fold it.
    #[must_use]
    pub fn new(settings: OpusSettings) -> Self {
        Self { settings }
    }
}

impl ContentProcessor<AudioContent, AudioAsset> for OpusProcessor {
    /// Encodes `content` into the Opus variant.
    ///
    /// The asset carries no rate, so the processor counts the stored pre-skip
    /// and the stored frame count in the frames that a decoder writes at
    /// 48000 Hz. The scale is exact for every rate of the closed set, so the
    /// counts keep the length in time of the run: 52 frames of 8000 Hz are the
    /// 312 frames of 48000 Hz that a decoder discards.
    ///
    /// The stored frame count is the count after resampling, because the
    /// resampler changes it. A source count would cut the wrong run at every
    /// other rate.
    ///
    /// The lookahead is the delay of the filter of the encoder. The decoder
    /// discards that many frames from the head of its output. The processor
    /// therefore gives the encoder that many frames more than the asset stores.
    /// Without the padding the decoder writes fewer frames than the stored
    /// count, and the trim of the tail runs off the end. The padding is silence,
    /// so it costs one tail packet that the decoder discards. The encoder takes
    /// whole 20 ms frames only, so the processor zero pads the tail to the next
    /// frame border.
    ///
    /// The processor builds a fresh encoder per call. Two runs over the same
    /// content therefore write equal bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError::Empty`] when the content holds no frames
    /// or no channels, [`AssetProcessingError::InvalidContent`] when the content
    /// keeps more than two channels, and [`AssetProcessingError::Overflow`] when
    /// the frame count exceeds a `u32`.
    fn process(
        &self,
        content: AudioContent,
        _dependencies: &mut DependencyContext,
    ) -> Result<AudioAsset, AssetProcessingError> {
        let sample_rate = self.settings.sample_rate.hertz();
        let (frames, channel_count) = prepare_frames(&content, self.settings.channel, sample_rate)?;

        let scale = DECODER_RATE / sample_rate;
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

        let mut encoder = Encoder::new(sample_rate, channels, Application::Audio)
            .expect("the encoder takes a rate of the closed set and one or two channels");
        encoder
            .set_bitrate(OpusBitrate::Bits(self.settings.bitrate.bits_per_second()))
            .expect("the encoder takes a positive bitrate");
        encoder
            .set_complexity(self.settings.audio_quality.level())
            .expect("the encoder takes a complexity from 0 through 10");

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
