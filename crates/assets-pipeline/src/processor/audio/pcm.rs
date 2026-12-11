// SPDX-License-Identifier: GPL-3.0-or-later

//! Packs audio content into the PCM variant of the audio asset.

use std::sync::Arc;

use assets::AudioAsset;
use assets::file::Part;

use crate::{
    AssetProcessingError,
    content::{AudioContent, AudioImporter},
    dependency::DependencyContext,
    processor::{
        ContentProcessor, Pack, PartError, Processor, pack_content,
        settings::{
            FieldDefault, FieldDescriptor, FieldKind, SettingField, SettingValue, SettingsError,
            choice_name, default_of, settings,
        },
    },
};

use super::{CHANNEL_NAMES, CHANNELS, Channel, PcmSampleRate, prepare_frames};

impl SettingField for Channel {
    fn from_value(field: &FieldDescriptor, value: SettingValue) -> Result<Self, SettingsError> {
        field.choice(value, &CHANNELS)
    }

    fn canonical(&self) -> String {
        choice_name(&CHANNELS, self)
    }
}

impl SettingField for PcmSampleRate {
    fn from_value(field: &FieldDescriptor, value: SettingValue) -> Result<Self, SettingsError> {
        let hertz = field.integer(value)?;
        let hertz = u32::try_from(hertz).map_err(|_| SettingsError::out_of_range(field.key()))?;
        PcmSampleRate::new(hertz).ok_or_else(|| SettingsError::out_of_range(field.key()))
    }

    fn canonical(&self) -> String {
        self.hertz().to_string()
    }
}

settings! {
    /// The Processor Settings of the PCM processor.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    PcmSettings("pcm") {
        /// The Sample Rate of the asset.
        sample_rate: integer { min: 1, max: u32::MAX as i64 } as PcmSampleRate = 48_000,
        /// The channels that the processor writes.
        channel: choice { CHANNEL_NAMES } as Channel = "source",
    }
}

/// Imports the source that `pack` names, and packs its Audio Content into the
/// part of a Bundle that holds it.
pub(crate) fn pcm_part(
    processor: &Processor,
    pack: Pack<'_>,
    dependencies: &mut DependencyContext,
) -> Result<Part, PartError> {
    let Processor::Pcm(processor) = processor else {
        unreachable!("the pcm entry holds a pcm processor")
    };
    pack_content(
        &AudioImporter::new(pack.vfs),
        pack,
        |content, dependencies| processor.process(content, dependencies),
        dependencies,
    )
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
        content: Arc<AudioContent>,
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
