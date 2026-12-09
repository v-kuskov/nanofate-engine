//! The Asset Builder: the walk over the content tree, the resolution of every
//! source, and the asset file that each source becomes.

use std::io;

use assets::Asset;
use assets::file::{EXTENSION, Part, write_asset_file};
use thiserror::Error;
use vfs::{Vfs, VfsPath};

use crate::{
    AssetImportError, AssetProcessingError,
    config::{ConfigChain, ConfigError, ContentConfig, Resolution, relative},
    content::{
        AudioImporter, Content, ContentImporter, GeometryImporter, ImageImporter, ShaderImporter,
    },
    dependency::DependencyContext,
    processor::{ContentProcessor, ImageProcessor, Processor, ProcessorRegistry},
};

/// Reads a content tree and writes one asset file per source file.
///
/// The builder walks the content root, resolves the processor and the Processor
/// Settings of each source against the Content Configs that cover it, imports
/// the source, processes it, and writes the Main Asset and the Subassets that
/// the processor requested into the asset file that mirrors the source path. It
/// writes through [Vfs::save], which writes a temporary file and renames it, so
/// an interrupted build leaves no partial file.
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
    /// not process, when a processor requests a dependency that does not hold,
    /// when a path does not hold, or when a write fails.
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

        let stack = [source.clone()];
        let build = FileBuild {
            vfs: self.vfs,
            content_root: &self.content_root,
            output_root: &self.output_root,
            registry: self.registry,
            chain,
            stack: &stack,
        };
        let bytes = build.bytes(source, &resolution)?;
        let path = mirrored_path(&self.content_root, &self.output_root, source)?;
        self.vfs
            .save(&path, &bytes)
            .map_err(|source| BuildError::Write {
                path: path.clone(),
                source,
            })?;
        report.written += 1;
        Ok(())
    }
}

/// What the build of one Asset File needs from the build that holds it.
///
/// The value is one file's whole input, so the work of one file stands on its
/// own and a later parallel build can turn it into a task.
struct FileBuild<'a> {
    vfs: &'a Vfs,
    content_root: &'a VfsPath,
    output_root: &'a VfsPath,
    registry: &'a ProcessorRegistry,
    chain: &'a ConfigChain,
    stack: &'a [VfsPath],
}

impl FileBuild<'_> {
    /// Imports and processes `source`, and returns the bytes of its Asset File.
    fn bytes(&self, source: &VfsPath, resolution: &Resolution) -> Result<Vec<u8>, BuildError> {
        let mut dependencies = DependencyContext::new(
            self.content_root.clone(),
            self.output_root.clone(),
            self.chain.clone(),
            self.registry.clone(),
            self.stack.to_vec(),
        );
        let main = match resolution.processor() {
            Processor::Image(processor) => self.part(
                source,
                &ImageImporter::new(self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                &mut dependencies,
            )?,
            Processor::Geometry(processor) => self.part(
                source,
                &GeometryImporter::new(self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                &mut dependencies,
            )?,
            Processor::Shader(processor) => self.part(
                source,
                &ShaderImporter::new(self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                &mut dependencies,
            )?,
            Processor::Opus(processor) => self.part(
                source,
                &AudioImporter::new(self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                &mut dependencies,
            )?,
            Processor::Pcm(processor) => self.part(
                source,
                &AudioImporter::new(self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                &mut dependencies,
            )?,
        };

        let mut parts = vec![main];
        while let Some(subasset) = dependencies.next_request() {
            let asset = ImageProcessor::new(subasset.settings)
                .process(subasset.content, &mut dependencies)
                .map_err(|error| BuildError::Subasset {
                    source: source.clone(),
                    name: subasset.name,
                    error,
                })?;
            parts.push(Part::new(&asset));
        }
        Ok(write_asset_file(&parts))
    }

    /// Imports `source`, processes the content, and returns the part that holds
    /// the asset.
    fn part<C: Content, A: Asset>(
        &self,
        source: &VfsPath,
        importer: &impl ContentImporter<C>,
        process: impl FnOnce(C, &mut DependencyContext) -> Result<A, AssetProcessingError>,
        dependencies: &mut DependencyContext,
    ) -> Result<Part, BuildError> {
        let content = importer
            .import(source)
            .map_err(|error| BuildError::Import {
                source: source.clone(),
                error,
            })?;
        let asset = process(content, dependencies).map_err(|error| BuildError::Process {
            source: source.clone(),
            error,
        })?;
        Ok(Part::new(&asset))
    }
}

/// Returns the path of the Asset File that mirrors `source`.
///
/// # Errors
///
/// Returns an [AssetPathError] when `source` does not lie under `content_root`,
/// when it holds no extension to replace, or when the mirrored path does not
/// name a virtual path.
pub fn mirrored_path(
    content_root: &VfsPath,
    output_root: &VfsPath,
    source: &VfsPath,
) -> Result<VfsPath, AssetPathError> {
    let path = relative(content_root.as_str(), source.as_str()).ok_or_else(|| {
        AssetPathError::Outside {
            file: source.clone(),
            root: content_root.clone(),
        }
    })?;
    let path = with_extension(path, EXTENSION).ok_or_else(|| AssetPathError::NoExtension {
        file: source.clone(),
    })?;
    let root = output_root.as_str();
    let root = root.strip_suffix('/').unwrap_or(root);
    let path = format!("{root}/{path}");
    VfsPath::new(&path).map_err(|source| AssetPathError::Path { path, source })
}

/// A reason the asset path of a source does not follow from its content path.
#[derive(Debug, Error)]
pub enum AssetPathError {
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
    /// The mirrored path does not name a virtual path.
    #[error("{path} does not name a virtual path: {source}")]
    Path {
        /// The path that does not hold.
        path: String,
        /// The reason the path does not hold.
        #[source]
        source: vfs::PathError,
    },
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
    /// A Subasset that the source requested does not process.
    #[error("the image {name} of the source {source} does not process: {error}")]
    Subasset {
        /// The source file that requested the Subasset.
        source: VfsPath,
        /// The name of the image inside the source file.
        name: String,
        /// The reason the Subasset does not process.
        #[source]
        error: AssetProcessingError,
    },
    /// The asset path of a source does not follow from its content path.
    #[error(transparent)]
    AssetPath(#[from] AssetPathError),
    /// A path of the content tree does not hold a virtual path.
    #[error("{path} does not name a virtual path: {source}")]
    Path {
        /// The path that does not hold.
        path: String,
        /// The reason the path does not hold.
        #[source]
        source: vfs::PathError,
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
