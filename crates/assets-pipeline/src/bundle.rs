// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle Config: the file that declares the Root Assets of one Bundle.
//!
//! A config lives under the directory of Bundle Configs, which is `bundles` in
//! the project. Its path below that directory, without its extension and with
//! the `asset` extension, is the path of its Bundle under the directory of
//! Bundles.
//!
//! A config declares a list of Root Assets: a name, a source, and the Processor
//! Settings whose block names the processor. Nothing else selects a processor,
//! so the extension of a source selects nothing, and no default, pattern or rule
//! changes the identity of an asset behind the author's back.

use std::{collections::BTreeMap, fmt, io, string::FromUtf8Error};

use assets::AssetId;
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, Visitor},
};
use thiserror::Error;
use vfs::{Vfs, VfsPath};

use crate::{
    cook::{CookTask, Describe},
    dependency::source_id,
    processor::{Processor, ProcessorRegistry, ProcessorSettings, SettingValue, SettingsError},
};

/// Extension of every Bundle Config file, without the dot.
pub const EXTENSION: &str = "toml";

/// The format version of a Bundle Config that this crate reads.
pub const FORMAT_VERSION: u32 = 1;

/// One parsed Bundle Config file.
#[derive(Debug, Clone)]
pub struct BundleConfig {
    path: VfsPath,
    roots: Vec<Root>,
}

impl BundleConfig {
    /// Parses the Bundle Config that `path` holds from `text`.
    ///
    /// # Errors
    ///
    /// Returns a [ConfigError] when the text is not a valid Bundle Config, when
    /// it holds a version that this crate does not read, when it declares no
    /// Root Asset, when a Root Asset holds no settings block or more than one,
    /// or when a source does not name a virtual path.
    pub fn parse(path: VfsPath, text: &str) -> Result<Self, ConfigError> {
        let raw: RawConfig = toml::from_str(text).map_err(|source| ConfigError::Invalid {
            file: path.clone(),
            source,
        })?;

        if raw.version != FORMAT_VERSION {
            return Err(ConfigError::Version {
                file: path,
                found: raw.version,
            });
        }
        if raw.root.is_empty() {
            return Err(ConfigError::Empty { file: path });
        }

        let mut roots = Vec::with_capacity(raw.root.len());
        for root in raw.root {
            roots.push(Root::new(&path, root)?);
        }

        Ok(Self { path, roots })
    }

    /// Loads the Bundle Config that `path` holds.
    ///
    /// # Errors
    ///
    /// Returns [ConfigError::Read] when the file does not read, and any error
    /// that [Self::parse] returns.
    pub fn load(vfs: &Vfs, path: &VfsPath) -> Result<Self, ConfigError> {
        let bytes = vfs.load(path).map_err(|source| ConfigError::Read {
            file: path.clone(),
            source,
        })?;
        let text = String::from_utf8(bytes.to_vec()).map_err(|source| ConfigError::Text {
            file: path.clone(),
            source,
        })?;
        Self::parse(path.clone(), &text)
    }

    /// Returns the path of the config file.
    #[must_use]
    pub fn path(&self) -> &VfsPath {
        &self.path
    }

    /// Returns the Root Asset that each root of the config declares, resolved
    /// against `registry`.
    ///
    /// # Errors
    ///
    /// Returns a [ConfigError] when a settings block names a processor that the
    /// registry does not hold, when it names a setting that its field does not
    /// hold, or when a required field holds no value.
    pub fn roots(&self, registry: &ProcessorRegistry) -> Result<Vec<RootAsset>, ConfigError> {
        self.roots
            .iter()
            .map(|root| root.resolve(&self.path, registry))
            .collect()
    }
}

/// One Root Asset that a Bundle Config declares, before the registry resolves
/// its processor.
#[derive(Debug, Clone)]
struct Root {
    /// The name that the game asks for.
    name: String,
    /// The source file, as a virtual path.
    source: VfsPath,
    /// The processor that the settings block names.
    processor: String,
    /// The settings that the block of that processor gives.
    settings: BTreeMap<String, SettingValue>,
}

impl Root {
    /// Returns the root that `raw` declares in the config file `file`.
    fn new(file: &VfsPath, raw: RawRoot) -> Result<Self, ConfigError> {
        let RawRoot {
            name,
            source,
            settings,
        } = raw;

        let mut blocks = settings.into_iter();
        let Some((processor, settings)) = blocks.next() else {
            return Err(ConfigError::NoProcessor {
                file: file.clone(),
                root: name,
            });
        };
        if let Some((second, _)) = blocks.next() {
            return Err(ConfigError::TwoProcessors {
                file: file.clone(),
                root: name,
                first: processor,
                second,
            });
        }

        let path = format!("/{source}");
        let source = VfsPath::new(&path).map_err(|source| ConfigError::Source {
            file: file.clone(),
            root: name.clone(),
            path,
            source,
        })?;

        Ok(Self {
            name,
            source,
            processor,
            settings,
        })
    }

    /// Returns the Root Asset that this root declares, with the processor and
    /// the Processor Settings that `registry` gives it.
    fn resolve(
        &self,
        file: &VfsPath,
        registry: &ProcessorRegistry,
    ) -> Result<RootAsset, ConfigError> {
        let entry = registry
            .get(&self.processor)
            .ok_or_else(|| ConfigError::UnknownProcessor {
                file: file.clone(),
                root: self.name.clone(),
                name: self.processor.clone(),
            })?;

        let settings =
            entry
                .settings(self.settings.clone())
                .map_err(|source| ConfigError::Settings {
                    file: file.clone(),
                    root: self.name.clone(),
                    source: Box::new(source),
                })?;
        let processor = entry.construct(settings.clone());

        let id = source_id(&self.source, &settings);

        Ok(RootAsset {
            name: self.name.clone(),
            source: self.source.clone(),
            processor,
            settings,
            id,
            config: file.clone(),
        })
    }
}

/// One Root Asset of a Bundle: the name that the game asks for, the source that
/// it comes from, and the processor and the Processor Settings that pack it.
#[derive(Debug)]
pub struct RootAsset {
    name: String,
    source: VfsPath,
    processor: Processor,
    settings: ProcessorSettings,
    id: AssetId,
    config: VfsPath,
}

impl RootAsset {
    /// Builds a Root Asset from the processor and the Processor Settings that
    /// a declaration resolves to.
    pub(crate) fn new(
        name: String,
        source: VfsPath,
        processor: Processor,
        settings: ProcessorSettings,
        config: VfsPath,
    ) -> Self {
        let id = source_id(&source, &settings);
        Self {
            name,
            source,
            processor,
            settings,
            id,
            config,
        }
    }

    /// Returns the name that the game asks this Root Asset by.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the source file of the Root Asset.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        &self.source
    }

    /// Returns the processor that packs the Root Asset.
    #[must_use]
    pub fn processor(&self) -> &Processor {
        &self.processor
    }

    /// Returns the Processor Settings that the processor packs with.
    #[must_use]
    pub fn settings(&self) -> &ProcessorSettings {
        &self.settings
    }

    /// Returns the Asset Id of the Member that this Root Asset becomes.
    ///
    /// The Root Asset computes it once, from its source and its Processor
    /// Settings, so no caller derives it again.
    #[must_use]
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// Returns the Task that cooks this Root Asset.
    ///
    /// A Root Asset is a source file, so its Task imports it in its load step and
    /// packs the Content that the import read in its pack step. The Task owns
    /// every fact that it describes, and it reads through the Vfs of the
    /// [`TaskContext`](crate::cook::TaskContext) that bakes it.
    #[must_use]
    pub fn task(&self) -> Box<dyn CookTask> {
        self.processor.task(
            &self.config,
            Describe {
                id: self.id,
                source: &self.source,
                subject: &self.name,
                processor: self.processor.name(),
                name: Some(&self.name),
            },
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    version: u32,
    #[serde(default)]
    root: Vec<RawRoot>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRoot {
    name: String,
    source: String,
    #[serde(default)]
    settings: BTreeMap<String, BTreeMap<String, SettingValue>>,
}

struct TableValue(Option<String>);

impl<'de> Deserialize<'de> for TableValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct TableValueVisitor;

        impl<'de> Visitor<'de> for TableValueVisitor {
            type Value = TableValue;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a name or true")
            }

            fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                if value {
                    Ok(TableValue(None))
                } else {
                    Err(E::invalid_value(de::Unexpected::Bool(value), &self))
                }
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(TableValue(Some(value.to_owned())))
            }
        }

        deserializer.deserialize_any(TableValueVisitor)
    }
}

impl<'de> Deserialize<'de> for SettingValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ValueVisitor;

        impl<'de> Visitor<'de> for ValueVisitor {
            type Value = SettingValue;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter
                    .write_str("a yes or no value, a number, a name, or a table of names to values")
            }

            fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(SettingValue::Bool(value))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(SettingValue::Integer(value))
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                i64::try_from(value)
                    .map(SettingValue::Integer)
                    .map_err(|_| E::invalid_value(de::Unexpected::Unsigned(value), &self))
            }

            fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(SettingValue::Float(value))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                Ok(SettingValue::Text(value.to_owned()))
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut values = BTreeMap::new();
                while let Some((name, value)) = map.next_entry::<String, TableValue>()? {
                    values.insert(name, value.0);
                }
                Ok(SettingValue::Table(values))
            }
        }

        deserializer.deserialize_any(ValueVisitor)
    }
}

/// A reason a Bundle Config does not parse or does not resolve.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// A config file does not read.
    #[error("the config {file} does not read: {source}")]
    Read {
        /// The config file.
        file: VfsPath,
        /// The reason the read failed.
        #[source]
        source: io::Error,
    },
    /// A config file is not text.
    #[error("the config {file} is not UTF-8 text: {source}")]
    Text {
        /// The config file.
        file: VfsPath,
        /// The reason the bytes are not text.
        #[source]
        source: FromUtf8Error,
    },
    /// A config file is not a valid Bundle Config: the parser names the line
    /// and the key.
    #[error("the config {file} is not a valid config: {source}")]
    Invalid {
        /// The config file.
        file: VfsPath,
        /// The reason the text does not read as a Bundle Config.
        #[source]
        source: toml::de::Error,
    },
    /// A config file holds a version that this crate does not read.
    #[error(
        "the config {file} holds version {found}, and this crate reads version {FORMAT_VERSION}"
    )]
    Version {
        /// The config file.
        file: VfsPath,
        /// The version that the config file holds.
        found: u32,
    },
    /// A config file declares no Root Asset.
    #[error("the config {file} declares no root asset")]
    Empty {
        /// The config file.
        file: VfsPath,
    },
    /// A Root Asset declares no settings block, so nothing names its processor.
    #[error(
        "the config {file} declares the root {root} with no settings block, so nothing names its processor"
    )]
    NoProcessor {
        /// The config file.
        file: VfsPath,
        /// The name of the Root Asset.
        root: String,
    },
    /// A Root Asset declares a settings block for more than one processor.
    #[error(
        "the config {file} declares the root {root} with settings for {first} and {second}, and one settings block names one processor"
    )]
    TwoProcessors {
        /// The config file.
        file: VfsPath,
        /// The name of the Root Asset.
        root: String,
        /// One processor that the settings block names.
        first: String,
        /// The other processor that the settings block names.
        second: String,
    },
    /// A settings block names a processor that the registry does not hold.
    #[error(
        "the config {file} declares the root {root} with settings for {name}, which the registry does not hold"
    )]
    UnknownProcessor {
        /// The config file.
        file: VfsPath,
        /// The name of the Root Asset.
        root: String,
        /// The name of the processor.
        name: String,
    },
    /// A settings block gives a value that does not hold for its field.
    #[error("the config {file} gives the root {root} a setting that does not hold: {source}")]
    Settings {
        /// The config file.
        file: VfsPath,
        /// The name of the Root Asset.
        root: String,
        /// The reason the setting does not hold.
        #[source]
        source: Box<SettingsError>,
    },
    /// A source does not name a virtual path.
    #[error("the source {path} of the root {root} does not name a virtual path: {source}")]
    Source {
        /// The config file.
        file: VfsPath,
        /// The name of the Root Asset.
        root: String,
        /// The source as the config writes it, below the root of the project.
        path: String,
        /// The reason the path does not hold.
        #[source]
        source: vfs::PathError,
    },
}
