//! The Asset Builder: the walk over the content tree, the resolution of every
//! source, and the asset file that each source becomes.

use std::io;

use assets::file::{EXTENSION, Part, write_asset_file};
use thiserror::Error;
use vfs::{Vfs, VfsPath};

use crate::{
    AssetImportError, AssetProcessingError,
    config::{ConfigChain, ConfigError, ContentConfig, relative},
    content::{AudioImporter, ContentImporter, GeometryImporter, ImageImporter, ShaderImporter},
    processor::{ContentProcessor, Processor, ProcessorRegistry},
};

/// Reads a content tree and writes one asset file per source file.
///
/// The builder walks the content root, resolves the processor and the Processor
/// Settings of each source against the Content Configs that cover it, imports
/// the source, processes it, and writes the Main Asset into the asset file that
/// mirrors the source path. It writes through [Vfs::save], which writes a
/// temporary file and renames it, so an interrupted build leaves no partial
/// file.
pub struct AssetBuilder<'a> {
    vfs: &'a Vfs,
    content_root: VfsPath,
    output_root: VfsPath,
    registry: &'a ProcessorRegistry,
}

impl<'a> AssetBuilder<'a> {
    /// Creates a builder that reads `content_root` and writes `output_root`.
    ///
    /// One VFS instance serves both roots.
    #[must_use]
    pub fn new(
        vfs: &'a Vfs,
        content_root: VfsPath,
        output_root: VfsPath,
        registry: &'a ProcessorRegistry,
    ) -> Self {
        Self {
            vfs,
            content_root,
            output_root,
            registry,
        }
    }

    /// Builds every source of the content tree.
    ///
    /// # Errors
    ///
    /// Returns a [BuildError] when the content root holds no Content Config,
    /// when a config does not resolve, when a source does not import or does
    /// not process, when a path does not hold, or when a write fails.
    pub fn build(&self) -> Result<BuildReport, BuildError> {
        let chain = ConfigChain::load(self.vfs, &self.content_root, &self.content_root)?;
        let mut report = BuildReport::default();
        self.walk(&self.content_root, &chain, &mut report)?;
        Ok(report)
    }

    fn walk(
        &self,
        directory: &VfsPath,
        chain: &ConfigChain,
        report: &mut BuildReport,
    ) -> Result<(), BuildError> {
        let entries = self
            .vfs
            .read_dir(directory)
            .map_err(|source| BuildError::List {
                path: directory.clone(),
                source,
            })?;

        for entry in entries {
            let path = child(directory, &entry.name)?;
            if entry.is_dir {
                let mut chain = chain.clone();
                if let Some(config) = ContentConfig::load(self.vfs, &path)? {
                    chain.push(config);
                }
                self.walk(&path, &chain, report)?;
            } else {
                self.build_source(&path, chain, report)?;
            }
        }

        Ok(())
    }

    fn build_source(
        &self,
        source: &VfsPath,
        chain: &ConfigChain,
        report: &mut BuildReport,
    ) -> Result<(), BuildError> {
        let Some(resolution) = chain.resolve(self.registry, source)? else {
            report.ignored += 1;
            return Ok(());
        };
        if !resolution.build() {
            report.ignored += 1;
            return Ok(());
        }

        let bytes = self.asset_file(source, resolution.processor())?;
        let path = self.asset_path(source)?;
        self.vfs
            .save(&path, &bytes)
            .map_err(|source| BuildError::Write {
                path: path.clone(),
                source,
            })?;
        report.written += 1;
        Ok(())
    }

    /// Imports and processes `source`, and returns the bytes of its asset file.
    fn asset_file(&self, source: &VfsPath, processor: &Processor) -> Result<Vec<u8>, BuildError> {
        let bytes = match processor {
            Processor::Image(processor) => {
                let content = ImageImporter::new(self.vfs)
                    .import(source)
                    .map_err(|error| BuildError::Import {
                        source: source.clone(),
                        error,
                    })?;
                let asset = processor
                    .process(content)
                    .map_err(|error| BuildError::Process {
                        source: source.clone(),
                        error,
                    })?;
                write_asset_file(&[Part::new(&asset)])
            }
            Processor::Geometry(processor) => {
                let content = GeometryImporter::new(self.vfs)
                    .import(source)
                    .map_err(|error| BuildError::Import {
                        source: source.clone(),
                        error,
                    })?;
                let asset = processor
                    .process(content)
                    .map_err(|error| BuildError::Process {
                        source: source.clone(),
                        error,
                    })?;
                write_asset_file(&[Part::new(&asset)])
            }
            Processor::Shader(processor) => {
                let content = ShaderImporter::new(self.vfs)
                    .import(source)
                    .map_err(|error| BuildError::Import {
                        source: source.clone(),
                        error,
                    })?;
                let asset = processor
                    .process(content)
                    .map_err(|error| BuildError::Process {
                        source: source.clone(),
                        error,
                    })?;
                write_asset_file(&[Part::new(&asset)])
            }
            Processor::Opus(processor) => {
                let content = AudioImporter::new(self.vfs)
                    .import(source)
                    .map_err(|error| BuildError::Import {
                        source: source.clone(),
                        error,
                    })?;
                let asset = processor
                    .process(content)
                    .map_err(|error| BuildError::Process {
                        source: source.clone(),
                        error,
                    })?;
                write_asset_file(&[Part::new(&asset)])
            }
            Processor::Pcm(processor) => {
                let content = AudioImporter::new(self.vfs)
                    .import(source)
                    .map_err(|error| BuildError::Import {
                        source: source.clone(),
                        error,
                    })?;
                let asset = processor
                    .process(content)
                    .map_err(|error| BuildError::Process {
                        source: source.clone(),
                        error,
                    })?;
                write_asset_file(&[Part::new(&asset)])
            }
        };
        Ok(bytes)
    }

    /// Returns the asset path that mirrors `source`.
    fn asset_path(&self, source: &VfsPath) -> Result<VfsPath, BuildError> {
        let path = relative(self.content_root.as_str(), source.as_str()).ok_or_else(|| {
            BuildError::Outside {
                file: source.clone(),
                root: self.content_root.clone(),
            }
        })?;
        let path = with_extension(path, EXTENSION).ok_or_else(|| BuildError::NoExtension {
            file: source.clone(),
        })?;
        let root = self.output_root.as_str();
        let root = root.strip_suffix('/').unwrap_or(root);
        let path = format!("{root}/{path}");
        VfsPath::new(&path).map_err(|source| BuildError::Path { path, source })
    }
}

/// What one build did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BuildReport {
    written: usize,
    ignored: usize,
}

impl BuildReport {
    /// Returns the number of asset files that the build wrote.
    #[must_use]
    pub fn written(&self) -> usize {
        self.written
    }

    /// Returns the number of sources that the build did not turn into an asset
    /// file, because no config names them or because a rule sets
    /// `build = false`.
    #[must_use]
    pub fn ignored(&self) -> usize {
        self.ignored
    }
}

/// A reason a build did not finish.
#[derive(Debug, Error)]
pub enum BuildError {
    /// A Content Config does not hold.
    #[error(transparent)]
    Config(Box<ConfigError>),
    /// A directory of the content tree does not list.
    #[error("the directory {path} does not list: {source}")]
    List {
        /// The directory.
        path: VfsPath,
        /// The reason the directory does not list.
        #[source]
        source: io::Error,
    },
    /// A source does not import.
    #[error("the source {source} does not import: {error}")]
    Import {
        /// The source file.
        source: VfsPath,
        /// The reason the source does not import.
        #[source]
        error: AssetImportError,
    },
    /// A source does not process.
    #[error("the source {source} does not process: {error}")]
    Process {
        /// The source file.
        source: VfsPath,
        /// The reason the source does not process.
        #[source]
        error: AssetProcessingError,
    },
    /// A path of the content tree does not hold a virtual path.
    #[error("{path} does not name a virtual path: {source}")]
    Path {
        /// The path that does not hold.
        path: String,
        /// The reason the path does not hold.
        #[source]
        source: vfs::PathError,
    },
    /// A source does not lie under the content root.
    #[error("the source {file} does not lie under the content root {root}")]
    Outside {
        /// The source file.
        file: VfsPath,
        /// The content root.
        root: VfsPath,
    },
    /// A source file holds no extension, so its asset path does not follow.
    #[error("the source {file} holds no extension to replace")]
    NoExtension {
        /// The source file.
        file: VfsPath,
    },
    /// An asset file does not write.
    #[error("the asset file {path} does not write: {source}")]
    Write {
        /// The asset file.
        path: VfsPath,
        /// The reason the asset file does not write.
        #[source]
        source: io::Error,
    },
}

impl From<ConfigError> for BuildError {
    fn from(error: ConfigError) -> Self {
        Self::Config(Box::new(error))
    }
}

/// Returns the path of the entry `name` in `directory`.
fn child(directory: &VfsPath, name: &str) -> Result<VfsPath, BuildError> {
    let path = if directory.as_str() == "/" {
        format!("/{name}")
    } else {
        format!("{}/{name}", directory.as_str())
    };
    VfsPath::new(&path).map_err(|source| BuildError::Path {
        path: path.clone(),
        source,
    })
}

/// Returns `relative` with its extension replaced by `extension`.
fn with_extension(relative: &str, extension: &str) -> Option<String> {
    let (directory, name) = relative
        .rsplit_once('/')
        .map_or(("", relative), |(directory, name)| (directory, name));
    let (stem, _) = name.rsplit_once('.')?;
    if directory.is_empty() {
        Some(format!("{stem}.{extension}"))
    } else {
        Some(format!("{directory}/{stem}.{extension}"))
    }
}
