//! Packs audio content into the PCM variant of the audio asset.

use assets::AudioAsset;

use crate::{
    AssetProcessingError,
    content::AudioContent,
    dependency::DependencyContext,
    processor::{
        ContentProcessor,
        settings::{FieldDefault, FieldDescriptor, FieldKind, SettingValue, SettingsError},
    },
};

use super::{CHANNEL_NAMES, CHANNELS, Channel, PcmSampleRate, prepare_frames};

/// The Processor Settings of the PCM processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcmSettings {
    /// The Sample Rate of the asset.
    pub sample_rate: PcmSampleRate,
    /// The channels that the processor writes.
    pub channel: Channel,
}

impl PcmSettings {
    /// The name that a Content Config selects the PCM processor by.
    pub const NAME: &'static str = "pcm";

    /// One descriptor per field, in the order that an editor draws them.
    pub const FIELDS: &'static [FieldDescriptor] = &[
        FieldDescriptor::new(
            "sample_rate",
            FieldKind::Integer {
                min: 1,
                max: u32::MAX as i64,
            },
            Some(FieldDefault::Integer(48_000)),
        ),
        FieldDescriptor::new(
            "channel",
            FieldKind::Choice(&CHANNEL_NAMES),
            Some(FieldDefault::Choice("source")),
        ),
    ];

    /// Applies one key of the Processor Settings.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::UnknownField`] when the settings hold no field
    /// of `key`, [`SettingsError::WrongKind`] when `value` is of another kind
    /// than the field holds, and [`SettingsError::OutOfRange`] when the Sample
    /// Rate is zero or does not fit in `u32`.
    pub fn apply(&mut self, key: &str, value: SettingValue) -> Result<(), SettingsError> {
        let field = FieldDescriptor::of(Self::FIELDS, key)?;
        match key {
            "sample_rate" => {
                let hertz = field.integer(value)?;
                self.sample_rate = PcmSampleRate::new(hertz as u32)
                    .ok_or_else(|| SettingsError::out_of_range(key))?;
            }
            "channel" => self.channel = field.choice(value, &CHANNELS)?,
            _ => return Err(SettingsError::unknown(key)),
        }
        Ok(())
    }
}

impl Default for PcmSettings {
    /// Creates the default settings: 48000 Hz with the Channel Count of the
    /// content.
    fn default() -> Self {
        Self {
            sample_rate: PcmSampleRate::default(),
            channel: Channel::Source,
        }
    }
}

/// Packs audio content into the PCM variant of the audio asset.
///
/// The processor folds the channels to its Channel setting, then resamples to
/// its Sample Rate setting. It resamples only when the target differs from the
/// Sample Rate of the content, so content at the target rate keeps its frames
/// unchanged.
#[derive(Debug)]
pub struct PcmProcessor {
    settings: PcmSettings,
}

impl PcmProcessor {
    /// Creates a processor that packs Audio Content with `settings`.
    #[must_use]
    pub fn new(settings: PcmSettings) -> Self {
        Self { settings }
    }
}

impl ContentProcessor<AudioContent, AudioAsset> for PcmProcessor {
    /// Packs `content` into the PCM variant.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError::Empty`] when the content holds no
    /// frames or no channels.
    fn process(
        &self,
        content: AudioContent,
        _dependencies: &mut DependencyContext,
    ) -> Result<AudioAsset, AssetProcessingError> {
        let sample_rate = self.settings.sample_rate.hertz();
        let (frames, channel_count) = prepare_frames(&content, self.settings.channel, sample_rate)?;

        Ok(AudioAsset::Pcm {
            sample_rate,
            channel_count,
            frames,
        })
    }
}
