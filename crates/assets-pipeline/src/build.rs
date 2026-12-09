//! The Asset Builder: the walk over the content tree, the resolution of every
//! source, and the asset file that each source becomes.

use std::{
    io,
    num::NonZeroUsize,
    sync::{Arc, Mutex},
    thread::available_parallelism,
};

use assets::Asset;
use assets::file::{EXTENSION, Part, write_asset_file};
use async_pool::{Executor, Task};
use thiserror::Error;
use vfs::{Vfs, VfsPath};

use crate::{
    AssetImportError, AssetProcessingError,
    config::{ConfigChain, ConfigChains, ConfigError, Resolution, relative},
    content::{
        AudioImporter, Content, ContentImporter, GeometryImporter, ImageImporter, ShaderImporter,
    },
    dependency::{DependencyContext, Subasset},
    processor::{ContentProcessor, Processor, ProcessorRegistry},
};

/// Reads a content tree and writes one asset file per source file.
///
/// The builder walks the content root, resolves the processor and the Processor
/// Settings of each source against the Content Configs that cover it, imports
/// the source, processes it, and writes the Main Asset and the Subassets that
/// the processor requested into the asset file that mirrors the source path. It
/// writes through [Vfs::save], which writes a temporary file and renames it, so
/// an interrupted build leaves no partial file.
///
/// Each source file is one Task on the builder's Executor, and each Subasset of
/// that file is one Task that its file spawns, so the build uses every Worker of
/// the Thread Pool. A Task waits for another Task with an await and never with a
/// blocking call, so a file finishes even when its Subassets run on one Worker.
pub struct AssetBuilder {
    vfs: Arc<Vfs>,
    content_root: VfsPath,
    output_root: VfsPath,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
}

impl AssetBuilder {
    /// Creates a builder whose Thread Pool holds one Worker per available core.
    ///
    /// One VFS instance serves both roots.
    #[must_use]
    pub fn new(
        vfs: Arc<Vfs>,
        content_root: VfsPath,
        output_root: VfsPath,
        registry: Arc<ProcessorRegistry>,
    ) -> Self {
        Self::with_workers(
            vfs,
            content_root,
            output_root,
            registry,
            available_workers(),
        )
    }

    /// Creates a builder whose Thread Pool holds `workers` Workers.
    ///
    /// One VFS instance serves both roots.
    #[must_use]
    pub fn with_workers(
        vfs: Arc<Vfs>,
        content_root: VfsPath,
        output_root: VfsPath,
        registry: Arc<ProcessorRegistry>,
        workers: NonZeroUsize,
    ) -> Self {
        Self {
            vfs,
            content_root,
            output_root,
            registry,
            executor: Arc::new(Executor::new(workers)),
        }
    }

    /// Builds every source of the content tree.
    ///
    /// # Errors
    ///
    /// Returns a [BuildError] when the content root holds no Content Config,
    /// when a config does not resolve, when a source does not import or does
    /// not process, when a processor requests a dependency that does not hold,
    /// when a path does not hold, or when a write fails. The error is the first
    /// one in the order that the build walks the tree, so the report of a failed
    /// build does not depend on the order that the Tasks finish in.
    ///
    /// # Panics
    ///
    /// Panics when the calling thread is a Worker of an Executor, because the
    /// builder waits for the Tasks of the build on the calling thread.
    pub fn build(&self) -> Result<BuildReport, BuildError> {
        let chains = Arc::new(ConfigChains::new(
            Arc::clone(&self.vfs),
            self.content_root.clone(),
        ));
        let chain = chains.chain(&self.content_root)?;
        let mut sources = Vec::new();
        self.walk(&chains, &self.content_root, &chain, &mut sources)?;

        let report = Arc::new(Mutex::new(BuildReport::default()));
        let file = FileBuild {
            vfs: Arc::clone(&self.vfs),
            chains,
            content_root: self.content_root.clone(),
            output_root: self.output_root.clone(),
            registry: Arc::clone(&self.registry),
            executor: Arc::clone(&self.executor),
            report: Arc::clone(&report),
        };

        self.executor.block_on(async {
            let tasks: Vec<Task<Result<(), BuildError>>> = sources
                .into_iter()
                .map(|source| {
                    let file = file.clone();
                    self.executor.spawn(file.build(source.path, source.chain))
                })
                .collect();

            let mut failure = None;
            for task in tasks {
                let result = task.await;
                if failure.is_none() {
                    failure = result.err();
                }
            }

            match failure {
                Some(error) => Err(error),
                None => Ok(()),
            }
        })?;

        Ok(*report.lock().expect("the report sink"))
    }

    fn walk(
        &self,
        chains: &ConfigChains,
        directory: &VfsPath,
        chain: &ConfigChain,
        sources: &mut Vec<Source>,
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
                let chain = chains.chain(&path)?;
                self.walk(chains, &path, &chain, sources)?;
            } else {
                sources.push(Source {
                    path,
                    chain: chain.clone(),
                });
            }
        }

        Ok(())
    }
}

/// Returns the number of Workers that a build uses when the caller names none.
fn available_workers() -> NonZeroUsize {
    available_parallelism().unwrap_or(NonZeroUsize::MIN)
}

/// One source file of the content tree, with the Content Configs that cover it.
struct Source {
    path: VfsPath,
    chain: ConfigChain,
}

/// What the build of one Asset File needs from the build that holds it.
///
/// The value is one file's whole input, so the work of one file stands on its
/// own and the build turns it into a Task.
#[derive(Clone)]
struct FileBuild {
    vfs: Arc<Vfs>,
    chains: Arc<ConfigChains>,
    content_root: VfsPath,
    output_root: VfsPath,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
    report: Arc<Mutex<BuildReport>>,
}

impl FileBuild {
    /// Resolves, imports, and processes `source`, and writes the Asset File that
    /// it becomes.
    async fn build(self, source: VfsPath, chain: ConfigChain) -> Result<(), BuildError> {
        let Some(resolution) = chain.resolve(&self.registry, &source)? else {
            self.count_ignored();
            return Ok(());
        };
        if !resolution.build() {
            self.count_ignored();
            return Ok(());
        }

        let parts = self.parts(&source, &chain, &resolution).await?;
        let path = mirrored_path(&self.content_root, &self.output_root, &source)?;
        self.vfs
            .save(&path, &write_asset_file(&parts))
            .map_err(|error| BuildError::Write {
                path: path.clone(),
                source: error,
            })?;
        self.count_written();
        Ok(())
    }

    /// Returns the parts of the Asset File of `source`: the Main Asset first,
    /// then one part per Subasset in index order.
    async fn parts(
        &self,
        source: &VfsPath,
        chain: &ConfigChain,
        resolution: &Resolution,
    ) -> Result<Vec<Part>, BuildError> {
        let mut dependencies = self.dependencies(source, chain);
        let main = self.source_part(source, resolution.processor(), &mut dependencies)?;

        let mut tasks = Vec::new();
        while let Some(subasset) = dependencies.next_request() {
            let request = subasset.context(&dependencies);
            let file = self.clone();
            tasks.push(
                self.executor
                    .spawn(async move { file.subasset(request, subasset).await }),
            );
        }

        let mut parts = vec![main];
        for task in tasks {
            parts.push(task.await?);
        }
        Ok(parts)
    }

    /// Imports `source` and packs its content with `processor` into the part
    /// that holds it.
    fn source_part(
        &self,
        source: &VfsPath,
        processor: &Processor,
        dependencies: &mut DependencyContext,
    ) -> Result<Part, BuildError> {
        match processor {
            Processor::Image(processor) => self.part(
                source,
                &ImageImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
            Processor::Geometry(processor) => self.part(
                source,
                &GeometryImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
            Processor::Shader(processor) => self.part(
                source,
                &ShaderImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
            Processor::Opus(processor) => self.part(
                source,
                &AudioImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
            Processor::Pcm(processor) => self.part(
                source,
                &AudioImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
        }
    }

    /// Packs one Subasset that a processor of this file requested into the part
    /// that holds it.
    async fn subasset(
        self,
        mut dependencies: DependencyContext,
        subasset: Subasset,
    ) -> Result<Part, BuildError> {
        match subasset {
            Subasset::Decoded {
                name,
                processor,
                content,
            } => {
                let source = dependencies.source().clone();
                let asset = processor
                    .process(content, &mut dependencies)
                    .map_err(|error| BuildError::Subasset {
                        source,
                        name,
                        error,
                    })?;
                Ok(Part::new(&asset))
            }
            Subasset::Source {
                path, processor, ..
            } => self.source_part(&path, &processor, &mut dependencies),
        }
    }

    /// Creates the Dependency Context of `source`, whose stack holds the one
    /// source that the build packs.
    ///
    /// The context holds the chains of the whole build, so a reference resolves
    /// against the Content Configs that cover it and not against the ones that
    /// cover `source`.
    fn dependencies(&self, source: &VfsPath, chain: &ConfigChain) -> DependencyContext {
        DependencyContext::new(
            Arc::clone(&self.chains),
            self.output_root.clone(),
            chain.clone(),
            (*self.registry).clone(),
            vec![source.clone()],
        )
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

    fn count_written(&self) {
        self.report.lock().expect("the report sink").written += 1;
    }

    fn count_ignored(&self) {
        self.report.lock().expect("the report sink").ignored += 1;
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
