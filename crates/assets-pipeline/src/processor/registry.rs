//! The registry of the processors that a Content Config selects by name.

use std::fmt;

use assets::file::Part;
use assets::{Asset, AudioAsset, ImageAsset, ModelAsset, ModelCollectionAsset, ShaderAsset};
use uuid::Uuid;

use super::{
    FieldDescriptor, ImageProcessor, ImageSettings, ModelCollectionProcessor,
    ModelCollectionSettings, ModelProcessor, ModelSettings, OpusProcessor, OpusSettings, Pack,
    PartError, PcmProcessor, PcmSettings, ProcessorSettings, SettingsError, ShaderProcessor,
    ShaderSettings, opus_part, pcm_part,
};
use crate::dependency::DependencyContext;

/// The processor that the registry builds from resolved Processor Settings.
///
/// The set of processors is closed, so one enum holds every processor and no
/// trait object is needed to name one.
#[derive(Debug)]
pub enum Processor {
    /// Packs Image Content into an Image Asset.
    Image(ImageProcessor),
    /// Cooks Geometry Content into a Model Asset.
    Model(ModelProcessor),
    /// Cooks the Models of Geometry Content into a Model Collection Asset.
    Collection(ModelCollectionProcessor),
    /// Compiles Shader Content into a Shader Asset.
    Shader(ShaderProcessor),
    /// Encodes Audio Content into the Opus variant of an Audio Asset.
    Opus(OpusProcessor),
    /// Packs Audio Content into the PCM variant of an Audio Asset.
    Pcm(PcmProcessor),
}

impl Processor {
    /// Returns the name that a Content Config selects this processor by.
    ///
    /// The name is the one of the entry that built the processor, so a caller
    /// that holds a built processor finds its entry without a second lookup.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Image(_) => ImageSettings::NAME,
            Self::Model(_) => ModelSettings::NAME,
            Self::Collection(_) => ModelCollectionSettings::NAME,
            Self::Shader(_) => ShaderSettings::NAME,
            Self::Opus(_) => OpusSettings::NAME,
            Self::Pcm(_) => PcmSettings::NAME,
        }
    }
}

/// One processor that the registry offers.
#[derive(Debug, Clone)]
pub struct ProcessorEntry {
    name: &'static str,
    asset_type: Uuid,
    defaults: ProcessorSettings,
    fields: &'static [FieldDescriptor],
    construct: fn(ProcessorSettings) -> Result<Processor, SettingsError>,
    part: fn(&Processor, Pack<'_>, &mut DependencyContext) -> Result<Part, PartError>,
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

    /// Imports the source that `pack` names and packs it into one part of an
    /// Asset File.
    ///
    /// `processor` is the processor of this entry, so the entry knows which
    /// importer feeds which processor and no caller repeats that table.
    ///
    /// # Errors
    ///
    /// Returns [`PartError::Import`] when the source does not import, and
    /// [`PartError::Process`] when its content does not process.
    pub fn part(
        &self,
        processor: &Processor,
        pack: Pack<'_>,
        dependencies: &mut DependencyContext,
    ) -> Result<Part, PartError> {
        (self.part)(processor, pack, dependencies)
    }
}

/// A Processor Settings type, which exactly one processor of the Processor
/// Registry owns.
///
/// The Asset Id leaves the name of the processor out of its hash, so it is sound
/// only while one settings type belongs to one processor. Rust admits one
/// implementation of this trait for one type, and that implementation names the
/// one entry that owns the settings, so a second processor that claims one
/// settings type does not compile. A request that names one processor with the
/// settings of another therefore cannot be written down.
pub trait Settings: Sized + fmt::Debug {
    /// The Asset that the processor which owns these settings writes.
    type Asset: Asset;

    /// Returns the entry of the processor that owns this settings type.
    fn entry() -> ProcessorEntry;

    /// Returns these settings as one value of the closed set of settings types.
    fn into_settings(self) -> ProcessorSettings;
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
    ///
    /// The registry holds one entry per settings type, and the settings type is
    /// the one place that names its entry, so no second processor claims one
    /// settings type.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: vec![
                ImageSettings::entry(),
                ModelSettings::entry(),
                ModelCollectionSettings::entry(),
                ShaderSettings::entry(),
                OpusSettings::entry(),
                PcmSettings::entry(),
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

/// Declares the claim that one settings type makes on one processor.
///
/// The claim is the whole of what a request needs to name a processor: the
/// settings type names the entry, and the entry names the Asset Type, the
/// defaults, the fields, the way to build the processor, and the way to pack a
/// source. Rust admits one implementation of [`Settings`] for one type, so a
/// second claim on a settings type does not compile.
macro_rules! claims {
    ($settings:ident as $asset:ident, $construct:ident, $part:path, $variant:ident) => {
        impl Settings for $settings {
            type Asset = $asset;

            fn entry() -> ProcessorEntry {
                ProcessorEntry {
                    name: $settings::NAME,
                    asset_type: $asset::TYPE,
                    defaults: ProcessorSettings::$variant($settings::default()),
                    fields: $settings::FIELDS,
                    construct: $construct,
                    part: $part,
                }
            }

            fn into_settings(self) -> ProcessorSettings {
                ProcessorSettings::$variant(self)
            }
        }
    };
}

claims!(
    ImageSettings as ImageAsset,
    image,
    super::image::part,
    Image
);
claims!(
    ModelSettings as ModelAsset,
    model,
    super::model::part,
    Model
);
claims!(
    ModelCollectionSettings as ModelCollectionAsset,
    collection,
    super::collection_part,
    ModelCollection
);
claims!(
    ShaderSettings as ShaderAsset,
    shader,
    super::shader::part,
    Shader
);
claims!(OpusSettings as AudioAsset, opus, opus_part, Opus);
claims!(PcmSettings as AudioAsset, pcm, pcm_part, Pcm);

fn image(settings: ProcessorSettings) -> Result<Processor, SettingsError> {
    match settings {
        ProcessorSettings::Image(settings) => Ok(Processor::Image(ImageProcessor::new(settings))),
        other => Err(wrong_processor(ImageSettings::NAME, &other)),
    }
}

fn model(settings: ProcessorSettings) -> Result<Processor, SettingsError> {
    match settings {
        ProcessorSettings::Model(settings) => Ok(Processor::Model(ModelProcessor::new(settings))),
        other => Err(wrong_processor(ModelSettings::NAME, &other)),
    }
}

fn collection(settings: ProcessorSettings) -> Result<Processor, SettingsError> {
    match settings {
        ProcessorSettings::ModelCollection(settings) => Ok(Processor::Collection(
            ModelCollectionProcessor::new(settings),
        )),
        other => Err(wrong_processor(ModelCollectionSettings::NAME, &other)),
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
