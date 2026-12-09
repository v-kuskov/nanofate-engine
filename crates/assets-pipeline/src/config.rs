//! The Content Config: the file that selects the processor of each source file
//! and the Processor Settings that processor uses.
//!
//! A config lives in a directory of the content tree. The config of the content
//! root is required, and a config below it overrides the one above it. One
//! source resolves against the chain of configs that covers it, from the root
//! config down to the config of its own directory.

use std::{
    collections::BTreeMap,
    fmt, io,
    string::FromUtf8Error,
    sync::{Arc, Mutex},
};

use globset::GlobMatcher;
use thiserror::Error;
use vfs::{Vfs, VfsPath};

use crate::processor::{
    GeometrySettings, ImageSettings, OpusSettings, Processor, ProcessorEntry, ProcessorRegistry,
    ProcessorSettings, SettingValue, SettingsError, ShaderSettings,
};

/// The name of the file that holds one Content Config.
pub const FILE_NAME: &str = "assets.toml";

/// The format version that this build reads.
pub const FORMAT_VERSION: u32 = 1;

/// The extension table: the processor that a source extension selects.
const EXTENSIONS: &[(&str, &str)] = &[
    ("gltf", GeometrySettings::NAME),
    ("glb", GeometrySettings::NAME),
    ("png", ImageSettings::NAME),
    ("jpg", ImageSettings::NAME),
    ("jpeg", ImageSettings::NAME),
    ("tga", ImageSettings::NAME),
    ("bmp", ImageSettings::NAME),
    ("hdr", ImageSettings::NAME),
    ("dds", ImageSettings::NAME),
    ("slang", ShaderSettings::NAME),
    ("wav", OpusSettings::NAME),
    ("flac", OpusSettings::NAME),
    ("ogg", OpusSettings::NAME),
    ("mp3", OpusSettings::NAME),
];

/// Returns the name of the processor that the extension table selects for
/// `extension`, or `None` when the table does not name it.
#[must_use]
pub fn extension_processor(extension: &str) -> Option<&'static str> {
    EXTENSIONS
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, processor)| *processor)
}

/// The place in a Content Config that one value comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Location {
    /// A Content Config file as a whole.
    Config {
        /// The config file.
        file: VfsPath,
    },
    /// The default block of one processor.
    Defaults {
        /// The config file.
        file: VfsPath,
        /// The name of the processor.
        processor: String,
    },
    /// One rule of a config file, counted from one as an editor counts it.
    Rule {
        /// The config file.
        file: VfsPath,
        /// The number of the rule.
        rule: usize,
    },
}

impl Location {
    /// Returns the Content Config file that the location lies in.
    fn file(&self) -> &VfsPath {
        match self {
            Self::Config { file } | Self::Defaults { file, .. } | Self::Rule { file, .. } => file,
        }
    }
}

impl fmt::Display for Location {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config { file } => write!(formatter, "the config {file}"),
            Self::Defaults { file, processor } => {
                write!(
                    formatter,
                    "the default block of the {processor} processor in {file}"
                )
            }
            Self::Rule { file, rule } => write!(formatter, "rule {rule} of {file}"),
        }
    }
}

/// A reason a Content Config did not parse or did not resolve.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// The content root holds no Content Config.
    #[error("the content root {root} holds no {FILE_NAME}")]
    MissingRoot {
        /// The content root that holds no config.
        root: VfsPath,
    },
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
    /// A config file does not read as TOML.
    #[error("the config {file} does not read as TOML: {source}")]
    Toml {
        /// The config file.
        file: VfsPath,
        /// The reason the text does not parse.
        #[source]
        source: toml::de::Error,
    },
    /// A path does not hold a virtual path.
    #[error("{path} does not name a virtual path: {source}")]
    Path {
        /// The path that does not hold.
        path: String,
        /// The reason the path does not hold.
        #[source]
        source: vfs::PathError,
    },
    /// A config file holds no version.
    #[error("{at} holds no version")]
    MissingVersion {
        /// The config file.
        at: Location,
    },
    /// A config file holds a version that this build does not read.
    #[error("{at} holds version {found}, and this build reads version {FORMAT_VERSION}")]
    Version {
        /// The config file.
        at: Location,
        /// The version that the config file holds.
        found: u32,
    },
    /// A config file holds another version than the root config.
    #[error("{at} holds version {found}, and the root config holds version {expected}")]
    VersionMismatch {
        /// The config file.
        at: Location,
        /// The version that the config file holds.
        found: u32,
        /// The version that the root config holds.
        expected: u32,
    },
    /// A config file holds a key that a Content Config does not hold.
    #[error("{at} holds the key {key}, which a Content Config does not hold")]
    UnknownKey {
        /// The config file.
        at: Location,
        /// The key that the config file holds.
        key: String,
    },
    /// A value has another shape than its key holds.
    #[error("{at} holds {key} as something other than {expected}")]
    Shape {
        /// The config file.
        at: Location,
        /// The key of the value.
        key: String,
        /// The shape that the key holds.
        expected: &'static str,
    },
    /// A rule holds no glob.
    #[error("{at} holds no match glob")]
    MissingMatch {
        /// The rule.
        at: Location,
    },
    /// The glob of a rule is malformed.
    #[error("{at} holds the glob {pattern}, which does not compile: {source}")]
    Pattern {
        /// The rule.
        at: Location,
        /// The glob that the rule holds.
        pattern: String,
        /// The reason the glob does not compile.
        #[source]
        source: Box<globset::Error>,
    },
    /// A config file names a processor that the registry does not hold.
    #[error("{at} names the processor {name}, which the registry does not hold")]
    UnknownProcessor {
        /// The config file.
        at: Location,
        /// The name that the config file holds.
        name: String,
    },
    /// A rule sets a setting, and nothing selects a processor for the source.
    #[error(
        "{at} sets a setting, and neither the extension table nor a rule selects a processor for a .{extension} source"
    )]
    NoProcessor {
        /// The rule.
        at: Location,
        /// The extension of the source.
        extension: String,
    },
    /// A value does not hold for its field.
    #[error("{at} gives a value that does not hold: {source}")]
    Settings {
        /// The config file.
        at: Location,
        /// The reason the value does not hold.
        #[source]
        source: Box<SettingsError>,
    },
    /// A required field holds no value.
    #[error("{at} leaves the field {key} unset, and no default exists for it")]
    MissingField {
        /// The place that selected the processor.
        at: Location,
        /// The key of the field that holds no value.
        key: &'static str,
    },
}

/// One parsed Content Config file.
#[derive(Debug, Clone)]
pub struct ContentConfig {
    path: VfsPath,
    version: u32,
    defaults: BTreeMap<String, Vec<(String, SettingValue)>>,
    rules: Vec<Rule>,
}

impl ContentConfig {
    /// Parses the Content Config that `path` holds from `text`.
    ///
    /// # Errors
    ///
    /// Returns a [ConfigError] when the text is not TOML, when it holds a key
    /// that a Content Config does not hold, when a value has the wrong shape,
    /// when it holds no version, or when a rule holds no glob or a glob that
    /// does not compile.
    pub fn parse(path: VfsPath, text: &str) -> Result<Self, ConfigError> {
        let document: toml::Table = toml::from_str(text).map_err(|source| ConfigError::Toml {
            file: path.clone(),
            source,
        })?;
        let at = Location::Config { file: path.clone() };
        let mut version = None;
        let mut defaults = BTreeMap::new();
        let mut rules = Vec::new();

        for (key, value) in document {
            match key.as_str() {
                "version" => version = Some(version_of(&at, &value)?),
                "default" => {
                    let table = value.as_table().ok_or_else(|| ConfigError::Shape {
                        at: at.clone(),
                        key: key.clone(),
                        expected: "a table of processor tables",
                    })?;
                    for (name, block) in table {
                        let block = block.as_table().ok_or_else(|| ConfigError::Shape {
                            at: at.clone(),
                            key: format!("default.{name}"),
                            expected: "a table of settings",
                        })?;
                        let block_at = Location::Defaults {
                            file: path.clone(),
                            processor: name.clone(),
                        };
                        let mut settings = Vec::with_capacity(block.len());
                        for (setting, value) in block {
                            settings
                                .push((setting.clone(), setting_value(&block_at, setting, value)?));
                        }
                        defaults.insert(name.clone(), settings);
                    }
                }
                "rule" => {
                    let array = value.as_array().ok_or_else(|| ConfigError::Shape {
                        at: at.clone(),
                        key: key.clone(),
                        expected: "an array of rules",
                    })?;
                    for (offset, element) in array.iter().enumerate() {
                        rules.push(Rule::parse(&path, offset + 1, element)?);
                    }
                }
                _ => {
                    return Err(ConfigError::UnknownKey {
                        at,
                        key: key.clone(),
                    });
                }
            }
        }

        let version = version.ok_or_else(|| ConfigError::MissingVersion {
            at: Location::Config { file: path.clone() },
        })?;

        Ok(Self {
            path,
            version,
            defaults,
            rules,
        })
    }

    /// Loads the Content Config of `directory`, or `None` when it holds none.
    ///
    /// # Errors
    ///
    /// Returns a [ConfigError] when the config file does not read, does not
    /// parse, or holds an invalid path.
    pub fn load(vfs: &Vfs, directory: &VfsPath) -> Result<Option<Self>, ConfigError> {
        let path = config_path(directory)?;
        let Some(text) = read(vfs, &path)? else {
            return Ok(None);
        };
        Self::parse(path, &text).map(Some)
    }

    /// Returns the path of the config file.
    #[must_use]
    pub fn path(&self) -> &VfsPath {
        &self.path
    }

    /// Returns the format version that the config file holds.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }

    /// Returns the directory that the config file covers.
    fn directory(&self) -> &str {
        parent(self.path.as_str())
    }
}

/// The Content Configs that cover one source file, the root config first.
#[derive(Debug, Clone)]
pub struct ConfigChain {
    configs: Vec<ContentConfig>,
}

impl ConfigChain {
    /// Creates a chain that starts at the config of the content root.
    #[must_use]
    pub fn new(root: ContentConfig) -> Self {
        Self {
            configs: vec![root],
        }
    }

    /// Adds the config of one directory below the last config of the chain.
    pub fn push(&mut self, config: ContentConfig) {
        self.configs.push(config);
    }

    /// Loads the chain of `directory`, from the content root down.
    ///
    /// # Errors
    ///
    /// Returns [ConfigError::MissingRoot] when the content root holds no config,
    /// and any error that [ContentConfig::load] returns.
    pub fn load(
        vfs: &Vfs,
        content_root: &VfsPath,
        directory: &VfsPath,
    ) -> Result<Self, ConfigError> {
        let root =
            ContentConfig::load(vfs, content_root)?.ok_or_else(|| ConfigError::MissingRoot {
                root: content_root.clone(),
            })?;
        let mut chain = Self::new(root);

        let relative = relative(content_root.as_str(), directory.as_str()).unwrap_or("");
        let mut path = content_root.as_str().to_owned();
        for component in relative.split('/').filter(|part| !part.is_empty()) {
            path.push('/');
            path.push_str(component);
            let directory = VfsPath::new(&path).map_err(|source| ConfigError::Path {
                path: path.clone(),
                source,
            })?;
            if let Some(config) = ContentConfig::load(vfs, &directory)? {
                chain.push(config);
            }
        }

        Ok(chain)
    }

    /// Resolves the processor and the Processor Settings of `source`.
    ///
    /// Returns `None` when neither the extension table nor a rule selects a
    /// processor, so the source is no asset of its own.
    ///
    /// # Errors
    ///
    /// Returns a [ConfigError] when a config file of the chain holds a version
    /// that this build does not read or another version than the root config,
    /// when a rule names an unknown processor or an unknown setting, when a
    /// value does not hold for its field, or when a required field holds no
    /// value.
    pub fn resolve(
        &self,
        registry: &ProcessorRegistry,
        source: &VfsPath,
    ) -> Result<Option<Resolution>, ConfigError> {
        let root = &self.configs[0];
        if root.version != FORMAT_VERSION {
            return Err(ConfigError::Version {
                at: Location::Config {
                    file: root.path.clone(),
                },
                found: root.version,
            });
        }
        for config in &self.configs[1..] {
            if config.version != root.version {
                return Err(ConfigError::VersionMismatch {
                    at: Location::Config {
                        file: config.path.clone(),
                    },
                    found: config.version,
                    expected: root.version,
                });
            }
        }

        let defaults = self.defaults(registry)?;

        let extension = extension_of(source).unwrap_or_default();
        let mut processor = extension_processor(extension).and_then(|name| registry.get(name));
        let mut settings = processor.map(|entry| defaults[entry.name()].clone());
        let mut build = true;
        let mut origin = Location::Config {
            file: self.configs[self.configs.len() - 1].path.clone(),
        };

        for config in &self.configs {
            let directory = config.directory();
            let Some(relative) = relative(directory, source.as_str()) else {
                continue;
            };
            for (offset, rule) in config.rules.iter().enumerate() {
                if !rule.matcher.is_match(relative) {
                    continue;
                }
                let at = Location::Rule {
                    file: config.path.clone(),
                    rule: offset + 1,
                };
                if let Some(name) = &rule.processor {
                    let entry =
                        registry
                            .get(name)
                            .ok_or_else(|| ConfigError::UnknownProcessor {
                                at: at.clone(),
                                name: name.clone(),
                            })?;
                    if processor.map(ProcessorEntry::name) != Some(entry.name()) {
                        processor = Some(entry);
                        settings = Some(defaults[entry.name()].clone());
                    }
                    origin = at.clone();
                }
                for (key, value) in &rule.settings {
                    let Some(current) = settings.as_mut() else {
                        return Err(ConfigError::NoProcessor {
                            at: at.clone(),
                            extension: extension.to_owned(),
                        });
                    };
                    current
                        .apply(key, value.clone())
                        .map_err(|source| ConfigError::Settings {
                            at: at.clone(),
                            source: Box::new(source),
                        })?;
                }
                if let Some(flag) = rule.build {
                    build = flag;
                }
            }
        }

        let Some(entry) = processor else {
            return Ok(None);
        };
        let settings = settings.expect("a selected processor holds settings");

        match entry.construct(settings.clone()) {
            Ok(processor) => Ok(Some(Resolution {
                processor,
                settings,
                build,
                config: origin.file().clone(),
            })),
            Err(SettingsError::MissingField { key }) => {
                Err(ConfigError::MissingField { at: origin, key })
            }
            Err(source) => Err(ConfigError::Settings {
                at: origin,
                source: Box::new(source),
            }),
        }
    }

    /// Returns the Processor Settings that the chain gives to the processor
    /// `name`, or `None` when the registry does not hold that processor.
    ///
    /// # Errors
    ///
    /// Returns a [ConfigError] when a config file of the chain holds a version
    /// that this build does not read or another version than the root config,
    /// when a default block names an unknown processor, or when a default block
    /// gives a value that does not hold for its field.
    pub fn settings(
        &self,
        registry: &ProcessorRegistry,
        name: &str,
    ) -> Result<Option<ProcessorSettings>, ConfigError> {
        Ok(self.defaults(registry)?.remove(name))
    }

    /// Returns the Processor Settings that the chain gives to each processor:
    /// the default of the type, and then every default block of the chain, the
    /// root config first.
    fn defaults(
        &self,
        registry: &ProcessorRegistry,
    ) -> Result<BTreeMap<&'static str, ProcessorSettings>, ConfigError> {
        for config in &self.configs {
            for name in config.defaults.keys() {
                if registry.get(name).is_none() {
                    return Err(ConfigError::UnknownProcessor {
                        at: Location::Defaults {
                            file: config.path.clone(),
                            processor: name.clone(),
                        },
                        name: name.clone(),
                    });
                }
            }
        }

        let mut defaults = BTreeMap::new();
        for entry in registry.entries() {
            defaults.insert(entry.name(), self.settings_of(entry)?);
        }
        Ok(defaults)
    }

    /// Returns the Processor Settings that the chain gives to one processor.
    fn settings_of(&self, entry: &ProcessorEntry) -> Result<ProcessorSettings, ConfigError> {
        let mut settings = entry.defaults().clone();
        for config in &self.configs {
            let Some(block) = config.defaults.get(entry.name()) else {
                continue;
            };
            let at = Location::Defaults {
                file: config.path.clone(),
                processor: entry.name().to_owned(),
            };
            for (key, value) in block {
                settings
                    .apply(key, value.clone())
                    .map_err(|source| ConfigError::Settings {
                        at: at.clone(),
                        source: Box::new(source),
                    })?;
            }
        }
        Ok(settings)
    }
}

/// The Content Config chains of one build, one chain per directory.
///
/// A build loads the chain of a directory once and gives the same chain to
/// every source that resolves against that directory, so a source with ten
/// dependencies in one directory reads the config of that directory once.
pub struct ConfigChains {
    vfs: Arc<Vfs>,
    content_root: VfsPath,
    chains: Mutex<BTreeMap<VfsPath, ConfigChain>>,
}

impl ConfigChains {
    /// Creates the chains of a build whose content root is `content_root`.
    #[must_use]
    pub fn new(vfs: Arc<Vfs>, content_root: VfsPath) -> Self {
        Self {
            vfs,
            content_root,
            chains: Mutex::new(BTreeMap::new()),
        }
    }

    /// Returns the content root that every chain of this build starts at.
    #[must_use]
    pub fn content_root(&self) -> &VfsPath {
        &self.content_root
    }

    /// Returns the chain that covers a source file of `directory`.
    ///
    /// # Errors
    ///
    /// Returns [ConfigError::MissingRoot] when the content root holds no config,
    /// and any error that [ContentConfig::load] returns.
    pub fn chain(&self, directory: &VfsPath) -> Result<ConfigChain, ConfigError> {
        {
            let chains = self.chains.lock().expect("the chain cache");
            if let Some(chain) = chains.get(directory) {
                return Ok(chain.clone());
            }
        }

        let chain = ConfigChain::load(&self.vfs, &self.content_root, directory)?;
        self.chains
            .lock()
            .expect("the chain cache")
            .insert(directory.clone(), chain.clone());
        Ok(chain)
    }

    /// Returns the chain that covers `source`.
    ///
    /// # Errors
    ///
    /// Returns any error that [Self::chain] returns, and [ConfigError::Path] when
    /// the directory of `source` does not name a virtual path.
    pub fn chain_of(&self, source: &VfsPath) -> Result<ConfigChain, ConfigError> {
        let directory = parent(source.as_str());
        let directory = if directory.is_empty() { "/" } else { directory };
        let directory = VfsPath::new(directory).map_err(|source| ConfigError::Path {
            path: directory.to_owned(),
            source,
        })?;
        self.chain(&directory)
    }
}

/// The processor and the Processor Settings that a Content Config resolves for
/// one source file.
#[derive(Debug)]
pub struct Resolution {
    processor: Processor,
    settings: ProcessorSettings,
    build: bool,
    config: VfsPath,
}

impl Resolution {
    /// Returns the processor that the settings describe.
    #[must_use]
    pub fn processor(&self) -> &Processor {
        &self.processor
    }

    /// Returns the Content Config file that selected the processor.
    #[must_use]
    pub fn config(&self) -> &VfsPath {
        &self.config
    }

    /// Returns the Processor Settings of the processor.
    #[must_use]
    pub fn settings(&self) -> &ProcessorSettings {
        &self.settings
    }

    /// Returns whether the source becomes an asset file of its own.
    #[must_use]
    pub fn build(&self) -> bool {
        self.build
    }

    /// Returns the processor that the settings describe, so the build packs the
    /// content of an embedded source with it.
    pub(crate) fn into_processor(self) -> Processor {
        self.processor
    }
}

/// One ordered rule of a Content Config.
#[derive(Debug, Clone)]
struct Rule {
    matcher: GlobMatcher,
    processor: Option<String>,
    build: Option<bool>,
    settings: Vec<(String, SettingValue)>,
}

impl Rule {
    fn parse(file: &VfsPath, number: usize, value: &toml::Value) -> Result<Self, ConfigError> {
        let at = Location::Rule {
            file: file.clone(),
            rule: number,
        };
        let table = value.as_table().ok_or_else(|| ConfigError::Shape {
            at: at.clone(),
            key: "rule".to_owned(),
            expected: "a table",
        })?;
        let pattern = table
            .get("match")
            .ok_or_else(|| ConfigError::MissingMatch { at: at.clone() })?;
        let pattern = pattern.as_str().ok_or_else(|| ConfigError::Shape {
            at: at.clone(),
            key: "match".to_owned(),
            expected: "a glob",
        })?;
        let matcher = globset::GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .map_err(|source| ConfigError::Pattern {
                at: at.clone(),
                pattern: pattern.to_owned(),
                source: Box::new(source),
            })?
            .compile_matcher();

        let mut processor = None;
        let mut build = None;
        let mut settings = Vec::new();
        for (key, value) in table {
            match key.as_str() {
                "match" => {}
                "processor" => {
                    processor = Some(
                        value
                            .as_str()
                            .ok_or_else(|| ConfigError::Shape {
                                at: at.clone(),
                                key: key.clone(),
                                expected: "a processor name",
                            })?
                            .to_owned(),
                    );
                }
                "build" => {
                    build = Some(value.as_bool().ok_or_else(|| ConfigError::Shape {
                        at: at.clone(),
                        key: key.clone(),
                        expected: "a yes or no value",
                    })?);
                }
                _ => settings.push((key.clone(), setting_value(&at, key, value)?)),
            }
        }

        Ok(Self {
            matcher,
            processor,
            build,
            settings,
        })
    }
}

fn version_of(at: &Location, value: &toml::Value) -> Result<u32, ConfigError> {
    let integer = value.as_integer().ok_or_else(|| ConfigError::Shape {
        at: at.clone(),
        key: "version".to_owned(),
        expected: "a whole number",
    })?;
    u32::try_from(integer).map_err(|_| ConfigError::Shape {
        at: at.clone(),
        key: "version".to_owned(),
        expected: "a whole number from 0 through 4294967295",
    })
}

fn setting_value(
    at: &Location,
    key: &str,
    value: &toml::Value,
) -> Result<SettingValue, ConfigError> {
    match value {
        toml::Value::Boolean(value) => Ok(SettingValue::Bool(*value)),
        toml::Value::Float(value) => Ok(SettingValue::Float(*value)),
        toml::Value::Integer(value) => Ok(SettingValue::Integer(*value)),
        toml::Value::String(value) => Ok(SettingValue::Text(value.clone())),
        toml::Value::Table(table) => {
            let mut values = BTreeMap::new();
            for (name, value) in table {
                let value = if value.as_bool() == Some(true) {
                    None
                } else if let Some(text) = value.as_str() {
                    Some(text.to_owned())
                } else {
                    return Err(ConfigError::Shape {
                        at: at.clone(),
                        key: format!("{key}.{name}"),
                        expected: "a name or true",
                    });
                };
                values.insert(name.clone(), value);
            }
            Ok(SettingValue::Table(values))
        }
        _ => Err(ConfigError::Shape {
            at: at.clone(),
            key: key.to_owned(),
            expected: "a yes or no value, a number, a name, or a table of names to values",
        }),
    }
}

/// Returns the path of the config file of `directory`.
pub(crate) fn config_path(directory: &VfsPath) -> Result<VfsPath, ConfigError> {
    let path = if directory.as_str() == "/" {
        format!("/{FILE_NAME}")
    } else {
        format!("{}/{FILE_NAME}", directory.as_str())
    };
    VfsPath::new(&path).map_err(|source| ConfigError::Path {
        path: path.clone(),
        source,
    })
}

/// Reads the text of `path`, or `None` when the path holds no file.
pub(crate) fn read(vfs: &Vfs, path: &VfsPath) -> Result<Option<String>, ConfigError> {
    match vfs.load(path) {
        Ok(bytes) => {
            let text = String::from_utf8(bytes.to_vec()).map_err(|source| ConfigError::Text {
                file: path.clone(),
                source,
            })?;
            Ok(Some(text))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(ConfigError::Read {
            file: path.clone(),
            source,
        }),
    }
}

/// Returns `path` relative to `directory`, or `None` when it does not lie under
/// it.
pub(crate) fn relative<'a>(directory: &str, path: &'a str) -> Option<&'a str> {
    if directory.is_empty() {
        return path.strip_prefix('/');
    }
    path.strip_prefix(directory)?.strip_prefix('/')
}

/// Returns the directory of `path`, which is empty for a path at the root.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(directory, _)| directory)
}

/// Returns the extension of `path`, without the dot.
fn extension_of(path: &VfsPath) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    (!stem.is_empty() && !extension.is_empty()).then_some(extension)
}
