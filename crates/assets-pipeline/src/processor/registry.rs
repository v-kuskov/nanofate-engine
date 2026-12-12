// SPDX-License-Identifier: GPL-3.0-or-later

//! The registry of the processors that a Bundle Config selects by name.
//!
//! The processors are a closed set, so one declaration names each of them once
//! and emits every fact that the rest of the pipeline reads from it.

use std::fmt;

use assets::{Asset, AudioAsset, ImageAsset, ModelAsset, ModelCollectionAsset, ShaderAsset};
use uuid::Uuid;
use vfs::{Vfs, VfsPath};

use super::settings::{SettingValue, SettingsError};
use super::{
    ContentProcessor, FieldDescriptor, ImageProcessor, ImageSettings, ModelCollectionProcessor,
    ModelCollectionSettings, ModelProcessor, ModelSettings, OpusProcessor, OpusSettings, Outcome,
    Pack, PartError, PcmProcessor, PcmSettings, ShaderProcessor, ShaderSettings,
};
use crate::content::{
    AudioImporter, ContentImporter, GeometryImporter, ImageImporter, Reads, ShaderImporter,
};
use crate::cook::{CookTask, Describe, SourceTask};
use crate::dependency::DependencyContext;

/// Declares the closed set of processors, one row per processor.
///
/// A row names the variant that both enums give the processor, the settings type
/// that belongs to it, the processor type, the Asset type that it writes,
/// whether its constructor fails, and the importer that reads the source of the
/// processor.
///
/// One declaration emits every fact that the pipeline needs from a processor:
///
/// - the [`Processor`] enum, its variants, and the name that selects one;
/// - the [`ProcessorSettings`] enum, its variants, the name of the processor
///   that they belong to, their canonical text, and the key that each field
///   takes;
/// - the claim that [`Settings`] makes, which names the entry of the processor
///   that owns one settings type, so a settings type that two rows claim does
///   not compile;
/// - the entry of each processor, in the order of the rows, with the step that
///   imports the source of that processor and packs its content into one part
///   of a Bundle;
/// - the constructor of the Task that imports the source of that processor in its
///   load step and packs it in its pack step, which names the importer of the row
///   and the variant of the row and nothing else.
///
/// A row writes `infallible` when the constructor of the processor answers the
/// processor itself, and `fallible` when it answers a [`Result`].
///
/// The macro derives both halves of the pairing from the one row: the variant
/// that the step destructures and the importer that the step builds. A row that
/// pairs one processor with the importer of another processor therefore cannot
/// be written down, because no second place names either half.
macro_rules! processors {
    (
        $(
            $(#[$meta:meta])*
            $variant:ident($settings:ident, $processor:ident, $asset:ident, $importer:path)
                => $build:ident
        );* $(;)?
    ) => {
        /// The processor that the registry builds from resolved Processor Settings.
        ///
        /// The set of processors is closed, so one enum holds every processor and
        /// no trait object is needed to name one.
        #[derive(Debug, Clone)]
        pub enum Processor {
            $(
                $(#[$meta])*
                $variant($processor),
            )*
        }

        impl Processor {
            /// Returns the name that a Bundle Config selects this processor by.
            ///
            /// The name is the one of the entry that built the processor, so a
            /// caller that holds a built processor finds its entry without a
            /// second lookup.
            #[must_use]
            pub fn name(&self) -> &'static str {
                match self {
                    $(Self::$variant(_) => $settings::NAME,)*
                }
            }

            /// Returns the Task that imports the source that `describe` names and
            /// packs it into one Member of a Bundle.
            ///
            /// `config` is the Bundle Config that declares the Member, which a
            /// failure of the Task names.
            ///
            /// The Task owns the processor and every fact of `describe`, so it
            /// outlives the request that named it and needs no borrow of the cook.
            /// It reads the source through the importer of the row that names this
            /// processor, so a processor that pairs with the importer of another
            /// processor cannot be written down.
            #[must_use]
            pub fn task(&self, config: &VfsPath, describe: Describe<'_>) -> Box<dyn CookTask> {
                match self {
                    $(
                        Self::$variant(processor) => Box::new(SourceTask::new(
                            |vfs: &Vfs, source: &VfsPath, reads: &Reads| {
                                <$importer>::new(vfs).import(source, reads)
                            },
                            processor.clone(),
                            config.clone(),
                            describe,
                        )),
                    )*
                }
            }
        }

        /// The Processor Settings of one processor.
        #[derive(Debug, Clone, PartialEq)]
        pub enum ProcessorSettings {
            $(
                #[doc = concat!("The settings of the ", stringify!($variant), " processor.")]
                $variant($settings),
            )*
        }

        impl ProcessorSettings {
            /// Returns the name of the processor that these settings belong to.
            #[must_use]
            pub fn name(&self) -> &'static str {
                match self {
                    $(Self::$variant(_) => $settings::NAME,)*
                }
            }

            /// Returns the canonical text of these settings, as the settings type
            /// of the processor renders it.
            #[must_use]
            pub fn canonical(&self) -> String {
                match self {
                    $(Self::$variant(settings) => settings.canonical(),)*
                }
            }

            /// Applies one key of the Processor Settings of the processor that
            /// these settings belong to.
            ///
            /// # Errors
            ///
            /// Returns the error of the field of `key`, as the settings type of
            /// the processor declares it.
            pub fn apply(&mut self, key: &str, value: SettingValue) -> Result<(), SettingsError> {
                match self {
                    $(Self::$variant(settings) => settings.apply(key, value),)*
                }
            }
        }

        $(
            impl Settings for $settings {
                type Asset = $asset;

                fn entry() -> ProcessorEntry {
                    ProcessorEntry {
                        name: $settings::NAME,
                        asset_type: $asset::TYPE,
                        defaults: ProcessorSettings::$variant($settings::default()),
                        fields: $settings::FIELDS,
                        construct: |settings: ProcessorSettings| -> Result<Processor, SettingsError> {
                            let ProcessorSettings::$variant(settings) = settings else {
                                unreachable!(concat!(
                                    "the ",
                                    stringify!($variant),
                                    " entry holds ",
                                    stringify!($variant),
                                    " settings"
                                ))
                            };
                            Ok(Processor::$variant(processors!(@build $build $processor, settings)))
                        },
                        part: {
                            fn part(
                                processor: &Processor,
                                pack: Pack<'_>,
                                dependencies: &mut DependencyContext,
                            ) -> Result<Outcome, PartError> {
                                let Processor::$variant(processor) = processor else {
                                    unreachable!(concat!(
                                        "the ",
                                        stringify!($variant),
                                        " entry holds its own processor"
                                    ))
                                };
                                super::pack_content(
                                    &<$importer>::new(pack.vfs),
                                    pack,
                                    |content, dependencies| {
                                        processor.process(content, dependencies)
                                    },
                                    dependencies,
                                )
                            }
                            part
                        },
                    }
                }

                fn into_settings(self) -> ProcessorSettings {
                    ProcessorSettings::$variant(self)
                }
            }
        )*

        fn every_entry() -> Vec<ProcessorEntry> {
            vec![$($settings::entry()),*]
        }
    };
    (@build infallible $processor:ident, $settings:expr) => {
        $processor::new($settings)
    };
    (@build fallible $processor:ident, $settings:expr) => {
        $processor::new($settings)?
    };
}

processors! {
    /// Packs Image Content into an Image Asset.
    Image(ImageSettings, ImageProcessor, ImageAsset, ImageImporter) => infallible;
    /// Cooks Geometry Content into a Model Asset.
    Model(ModelSettings, ModelProcessor, ModelAsset, GeometryImporter) => infallible;
    /// Cooks the Models of Geometry Content into a Model Collection Asset.
    Collection(ModelCollectionSettings, ModelCollectionProcessor, ModelCollectionAsset, GeometryImporter)
        => infallible;
    /// Compiles Shader Content into a Shader Asset.
    Shader(ShaderSettings, ShaderProcessor, ShaderAsset, ShaderImporter) => fallible;
    /// Encodes Audio Content into the Opus variant of an Audio Asset.
    Opus(OpusSettings, OpusProcessor, AudioAsset, AudioImporter) => infallible;
    /// Packs Audio Content into the PCM variant of an Audio Asset.
    Pcm(PcmSettings, PcmProcessor, AudioAsset, AudioImporter) => infallible;
}

/// One processor that the registry offers.
#[derive(Debug, Clone)]
pub struct ProcessorEntry {
    name: &'static str,
    asset_type: Uuid,
    defaults: ProcessorSettings,
    fields: &'static [FieldDescriptor],
    construct: fn(ProcessorSettings) -> Result<Processor, SettingsError>,
    part: fn(&Processor, Pack<'_>, &mut DependencyContext) -> Result<Outcome, PartError>,
}

impl ProcessorEntry {
    /// Returns the name that a Bundle Config selects this processor by.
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
    /// Returns [`SettingsError::MissingField`] when a required field holds no
    /// value.
    ///
    /// # Panics
    ///
    /// Panics when `settings` belong to another processor, which no caller can
    /// write down: the entry and its settings come from one settings type.
    pub fn construct(&self, settings: ProcessorSettings) -> Result<Processor, SettingsError> {
        (self.construct)(settings)
    }

    /// Imports the source that `pack` names and packs it into one part of a
    /// Bundle.
    ///
    /// `processor` is the processor of this entry, so the entry knows which
    /// importer feeds which processor and no caller repeats that table.
    ///
    /// # Errors
    ///
    /// Returns [`PartError::Import`] when the source does not import, and
    /// [`PartError::Process`] when its content does not process.
    ///
    /// Returns [`Outcome::Kept`] when the Bundle Record of the cook holds the
    /// Member as current, so the cook wrote no bytes for it.
    pub fn part(
        &self,
        processor: &Processor,
        pack: Pack<'_>,
        dependencies: &mut DependencyContext,
    ) -> Result<Outcome, PartError> {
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

/// The processors that a Bundle Config selects by name.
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
            entries: every_entry(),
        }
    }

    /// Returns the entry of the processor that a Bundle Config names.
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
