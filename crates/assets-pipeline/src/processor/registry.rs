//! The registry of the processors that a Content Config selects by name.

use assets::{Asset, AudioAsset, GeometryAsset, ImageAsset, ShaderAsset};
use uuid::Uuid;

use super::{
    FieldDescriptor, GeometryProcessor, GeometrySettings, ImageProcessor, ImageSettings,
    OpusProcessor, OpusSettings, PcmProcessor, PcmSettings, ProcessorSettings, SettingsError,
    ShaderProcessor, ShaderSettings,
};

/// The processor that the registry builds from resolved Processor Settings.
///
/// The set of processors is closed, so one enum holds every processor and no
/// trait object is needed to name one.
#[derive(Debug)]
pub enum Processor {
    /// Packs Image Content into an Image Asset.
    Image(ImageProcessor),
    /// Packs Geometry Content into a Geometry Asset.
    Geometry(GeometryProcessor),
    /// Compiles Shader Content into a Shader Asset.
    Shader(ShaderProcessor),
    /// Encodes Audio Content into the Opus variant of an Audio Asset.
    Opus(OpusProcessor),
    /// Packs Audio Content into the PCM variant of an Audio Asset.
    Pcm(PcmProcessor),
}

/// One processor that the registry offers.
#[derive(Debug, Clone)]
pub struct ProcessorEntry {
    name: &'static str,
    asset_type: Uuid,
    defaults: ProcessorSettings,
    fields: &'static [FieldDescriptor],
    construct: fn(ProcessorSettings) -> Result<Processor, SettingsError>,
}

impl ProcessorEntry {
    /// Returns the name that a Content Config selects this processor by.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Returns the Asset Type Id that every asset of this processor carries.
    #[must_use]
    pub fn asset_type(&self) -> Uuid {
        self.asset_type
    }

    /// Returns the Processor Settings that this processor starts from.
    ///
    /// A required field holds no value, so a source must set it before these
    /// settings build a processor.
    #[must_use]
    pub fn defaults(&self) -> &ProcessorSettings {
        &self.defaults
    }

    /// Returns one descriptor per field of the Processor Settings, which an
    /// editor draws a form from.
    #[must_use]
    pub fn fields(&self) -> &'static [FieldDescriptor] {
        self.fields
    }

    /// Builds the processor that `settings` describe.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::WrongProcessor`] when `settings` belong to
    /// another processor, and [`SettingsError::MissingField`] when a required
    /// field holds no value.
    pub fn construct(&self, settings: ProcessorSettings) -> Result<Processor, SettingsError> {
        (self.construct)(settings)
    }
}

/// The processors that a Content Config selects by name.
///
/// The caller builds the registry, so no static holds it and no `init` fills
/// it. Every entry names one processor of the closed set that the pipeline
/// offers.
#[derive(Debug, Clone)]
pub struct ProcessorRegistry {
    entries: Vec<ProcessorEntry>,
}

impl ProcessorRegistry {
    /// Creates the registry of every processor that the pipeline offers.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: vec![
                ProcessorEntry {
                    name: ImageSettings::NAME,
                    asset_type: ImageAsset::TYPE,
                    defaults: ProcessorSettings::Image(ImageSettings::default()),
                    fields: ImageSettings::FIELDS,
                    construct: image,
                },
                ProcessorEntry {
                    name: GeometrySettings::NAME,
                    asset_type: GeometryAsset::TYPE,
                    defaults: ProcessorSettings::Geometry(GeometrySettings::default()),
                    fields: GeometrySettings::FIELDS,
                    construct: geometry,
                },
                ProcessorEntry {
                    name: ShaderSettings::NAME,
                    asset_type: ShaderAsset::TYPE,
                    defaults: ProcessorSettings::Shader(ShaderSettings::default()),
                    fields: ShaderSettings::FIELDS,
                    construct: shader,
                },
                ProcessorEntry {
                    name: OpusSettings::NAME,
                    asset_type: AudioAsset::TYPE,
                    defaults: ProcessorSettings::Opus(OpusSettings::default()),
                    fields: OpusSettings::FIELDS,
                    construct: opus,
                },
                ProcessorEntry {
                    name: PcmSettings::NAME,
                    asset_type: AudioAsset::TYPE,
                    defaults: ProcessorSettings::Pcm(PcmSettings::default()),
                    fields: PcmSettings::FIELDS,
                    construct: pcm,
                },
            ],
        }
    }

    /// Returns the entry of the processor that a Content Config names.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ProcessorEntry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    /// Returns one entry per processor, in a fixed order.
    pub fn entries(&self) -> impl Iterator<Item = &ProcessorEntry> {
        self.entries.iter()
    }
}

impl Default for ProcessorRegistry {
    fn default() -> Self {
        Self::new()
    }
}

fn image(settings: ProcessorSettings) -> Result<Processor, SettingsError> {
    match settings {
        ProcessorSettings::Image(settings) => Ok(Processor::Image(ImageProcessor::new(settings))),
        other => Err(wrong_processor(ImageSettings::NAME, &other)),
    }
}

fn geometry(settings: ProcessorSettings) -> Result<Processor, SettingsError> {
    match settings {
        ProcessorSettings::Geometry(settings) => {
            Ok(Processor::Geometry(GeometryProcessor::new(settings)))
        }
        other => Err(wrong_processor(GeometrySettings::NAME, &other)),
    }
}

fn shader(settings: ProcessorSettings) -> Result<Processor, SettingsError> {
    match settings {
        ProcessorSettings::Shader(settings) => {
            Ok(Processor::Shader(ShaderProcessor::new(settings)?))
        }
        other => Err(wrong_processor(ShaderSettings::NAME, &other)),
    }
}

fn opus(settings: ProcessorSettings) -> Result<Processor, SettingsError> {
    match settings {
        ProcessorSettings::Opus(settings) => Ok(Processor::Opus(OpusProcessor::new(settings))),
        other => Err(wrong_processor(OpusSettings::NAME, &other)),
    }
}

fn pcm(settings: ProcessorSettings) -> Result<Processor, SettingsError> {
    match settings {
        ProcessorSettings::Pcm(settings) => Ok(Processor::Pcm(PcmProcessor::new(settings))),
        other => Err(wrong_processor(PcmSettings::NAME, &other)),
    }
}

fn wrong_processor(expected: &'static str, settings: &ProcessorSettings) -> SettingsError {
    SettingsError::WrongProcessor {
        expected,
        found: settings.name(),
    }
}
