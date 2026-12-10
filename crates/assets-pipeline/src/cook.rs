//! The Asset Cooker: the walk over the content tree, the resolution of every
//! source, and the asset file that each source becomes.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, io,
    num::NonZeroUsize,
    sync::Arc,
    thread::available_parallelism,
};

use assets::RequestIdentity;
use assets::file::{EXTENSION, Part, write_asset_file};
use async_pool::{Executor, Task};
use thiserror::Error;
use vfs::{Vfs, VfsPath};

use crate::{
    AssetImportError, AssetProcessingError,
    config::{ConfigChain, ConfigChains, ConfigError, Resolution, relative},
    dependency::{DependencyContext, Subasset},
    processor::{ContentProcessor, Pack, PartError, ProcessorRegistry},
};

/// Reads a content tree and writes one asset file per source file.
///
/// The cooker collects before it builds. The collect phase walks the content
/// root and resolves the processor and the Processor Settings of every source
/// against the Content Configs that cover it, into one plan. The build phase
/// imports each source of that plan, processes it, and writes the Main Asset and
/// the Subassets that the processor requested into the asset file that mirrors
/// the source path. It writes through [Vfs::save], which writes a temporary file
/// and renames it, so an interrupted cook leaves no partial file.
///
/// Each source file is one Task on the cooker's Executor, and each Subasset of
/// that file is one Task that its file spawns, so the cook uses every Worker of
/// the Thread Pool. A Task waits for another Task with an await and never with a
/// blocking call, so a file finishes even when its Subassets run on one Worker.
///
/// Once every Task has finished, the cooker sweeps the output root and removes
/// every file that the cook did not write and that no source that failed to cook
/// owns, so the tree holds the asset file of every source that cooked or failed
/// and no other file.
pub struct AssetCooker {
    vfs: Arc<Vfs>,
    content_root: VfsPath,
    output_root: VfsPath,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
}

impl fmt::Debug for AssetCooker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AssetCooker")
            .field("content_root", &self.content_root)
            .field("output_root", &self.output_root)
            .field("registry", &self.registry)
            .finish_non_exhaustive()
    }
}

impl AssetCooker {
    /// Creates a cooker whose Thread Pool holds one Worker per available core.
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

    /// Creates a cooker whose Thread Pool holds `workers` Workers.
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

    /// Cooks every source of the content tree, and logs every failure.
    ///
    /// Returns the first failure in the order that the cook walks the tree, and
    /// logs the rest. A failed source keeps the asset file that the last cook
    /// wrote for it, and the cook logs that it keeps it.
    ///
    /// The cook collects before it builds. The collect phase resolves every
    /// source of the content tree into one plan, and the build phase cooks the
    /// sources of that plan. A collect that stops before it holds a plan returns
    /// at once, so a cook that cannot resolve the content tree removes nothing.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when the content root holds no Content Config,
    /// when a config does not resolve, when the content tree holds a name that a
    /// virtual path cannot hold or two sources that mirror to one asset file,
    /// when a source does not import or does not process, when a
    /// processor requests a dependency that does not hold, when a write fails, or
    /// when a file of the output root that the cook did not write and that no
    /// source that failed to cook owns does not remove.
    ///
    /// The error is the first failure in the order that the cook walks the tree,
    /// and the failures of the sweep of the output root come after the failures
    /// of the sources, so the error of a failed cook does not depend on the
    /// order that the Tasks finish in.
    ///
    /// A cook that answers `Ok` leaves an output root in which every file is the
    /// asset file of a source that this cook cooked. A cook that answers `Err`
    /// leaves a tree that the caller must not trust: the asset files of the
    /// sources that failed stay as an earlier cook left them.
    ///
    /// # Panics
    ///
    /// Panics when the calling thread is a Worker of an Executor, because the
    /// cooker waits for the Tasks of the cook on the calling thread.
    pub fn cook(&self) -> Result<(), CookError> {
        let chains = Arc::new(ConfigChains::new(
            Arc::clone(&self.vfs),
            self.content_root.clone(),
        ));
        let plan = collect::Collect {
            vfs: &self.vfs,
            content_root: &self.content_root,
            output_root: &self.output_root,
            chains: &chains,
            registry: &self.registry,
        }
        .plan()?;

        Build {
            vfs: Arc::clone(&self.vfs),
            chains,
            output_root: self.output_root.clone(),
            registry: Arc::clone(&self.registry),
            executor: Arc::clone(&self.executor),
        }
        .cook(plan)
    }
}

/// The build phase: cooks every source of a [Plan] and sweeps the output root.
///
/// The value holds no content root, so the build phase takes its sources from
/// the [Plan] alone and cannot reach the walk over the content tree.
struct Build {
    vfs: Arc<Vfs>,
    chains: Arc<ConfigChains>,
    output_root: VfsPath,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
}

impl Build {
    /// Runs one Task per source file of `plan`, and sweeps the output root once
    /// every Task has finished.
    ///
    /// A source that fails keeps the asset file that the last cook wrote for it,
    /// so the sweep leaves that file where it is.
    fn cook(&self, plan: Plan) -> Result<(), CookError> {
        let Plan { sources } = plan;

        let file = FileCook {
            vfs: Arc::clone(&self.vfs),
            chains: Arc::clone(&self.chains),
            output_root: self.output_root.clone(),
            registry: Arc::clone(&self.registry),
            executor: Arc::clone(&self.executor),
        };

        let outcomes = self.executor.block_on(async {
            let tasks: Vec<FileTask> = sources
                .into_iter()
                .map(|source| {
                    let path = source.output.as_ref().map(|output| output.path.clone());
                    let file = file.clone();
                    (path, self.executor.spawn(file.cook(source)))
                })
                .collect();

            let mut outcomes = Vec::with_capacity(tasks.len());
            for (path, task) in tasks {
                outcomes.push((path, task.await));
            }
            outcomes
        });

        let mut keep = BTreeSet::new();
        let mut failures = Vec::new();
        for (path, outcome) in outcomes {
            match outcome {
                Ok(Some(written)) => {
                    keep.insert(written);
                }
                Ok(None) => {}
                Err(error) => {
                    if let Some(path) = path {
                        log::warn!("the cook keeps {path}, because its source did not cook");
                        keep.insert(path);
                    }
                    failures.push(error);
                }
            }
        }
        failures.extend(self.sweep(&keep));
        for error in &failures {
            log::error!("{error}");
        }

        match failures.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Removes every file under the output root that this cook did not write and
    /// that no source that failed to cook owns.
    ///
    /// The sweep is the one rule that the output root loses a file by: a source
    /// that the content tree no longer holds, a source that a rule stops
    /// cooking, and a source that did not cook leave no written file behind, so
    /// the sweep covers them all. A source that fails to cook keeps the asset
    /// file that the last cook wrote for it, and that file is in `keep`, so the
    /// sweep leaves it where it is. The sweep removes files and leaves empty
    /// directories in place, and a missing output root sweeps nothing.
    ///
    /// Returns every failure in path order, which is a file that does not remove
    /// or a directory that does not list. Either one means that the output root
    /// still holds a file that this cook did not write.
    fn sweep(&self, keep: &BTreeSet<VfsPath>) -> Vec<CookError> {
        let mut sweep = Sweep::default();
        self.stale_files(&self.output_root, keep, &mut sweep);
        sweep.failures
    }

    /// Removes every file below `directory` that this cook did not write and that
    /// no source that failed to cook owns.
    fn stale_files(&self, directory: &VfsPath, keep: &BTreeSet<VfsPath>, sweep: &mut Sweep) {
        let entries = match self.vfs.read_dir(directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                sweep.fail(CookError::List {
                    path: directory.clone(),
                    source: error,
                });
                return;
            }
        };

        for entry in entries {
            let path = match child(directory, &entry.name) {
                Ok(path) => path,
                Err(error) => {
                    sweep.fail(error);
                    continue;
                }
            };

            if entry.is_dir {
                self.stale_files(&path, keep, sweep);
            } else if !keep.contains(&path) {
                sweep.remove(&self.vfs, &path);
            }
        }
    }
}

/// The collect phase: reads the content tree and resolves every source into a
/// [Plan] before the build phase cooks any of them.
///
/// The walk is private to this module, so the build phase reaches the tree
/// through [Collect::plan] alone and cannot cook a source while a walk runs.
mod collect {
    use vfs::{Vfs, VfsPath};

    use crate::{
        config::{ConfigChain, ConfigChains},
        processor::ProcessorRegistry,
    };

    use super::{CookError, Output, Plan, Source, child, mirrored_path};

    /// The content tree, the Content Configs that cover it, and the Processor
    /// Registry that resolves the processor of every source.
    pub(super) struct Collect<'a> {
        pub(super) vfs: &'a Vfs,
        pub(super) content_root: &'a VfsPath,
        pub(super) output_root: &'a VfsPath,
        pub(super) chains: &'a ConfigChains,
        pub(super) registry: &'a ProcessorRegistry,
    }

    impl Collect<'_> {
        /// Returns every source of the content tree, resolved, in walk order.
        ///
        /// # Errors
        ///
        /// Returns a [CookError] when the content root holds no Content Config,
        /// when a config does not resolve, when the content tree holds a name
        /// that a virtual path cannot hold, or when two sources mirror to one
        /// asset file.
        pub(super) fn plan(&self) -> Result<Plan, CookError> {
            let chain = self.chains.chain(self.content_root)?;
            let mut sources = Vec::new();
            self.walk(self.content_root, &chain, &mut sources)?;
            Plan::new(sources)
        }

        /// Collects every source file of the tree below `directory`.
        ///
        /// The walk resolves each source, so a config that does not resolve and
        /// a name that a virtual path cannot hold stop the cook before any Task
        /// spawns.
        fn walk(
            &self,
            directory: &VfsPath,
            chain: &ConfigChain,
            sources: &mut Vec<Source>,
        ) -> Result<(), CookError> {
            let entries = self
                .vfs
                .read_dir(directory)
                .map_err(|source| CookError::List {
                    path: directory.clone(),
                    source,
                })?;

            for entry in entries {
                let path = child(directory, &entry.name)?;
                if entry.is_dir {
                    let chain = self.chains.chain(&path)?;
                    self.walk(&path, &chain, sources)?;
                } else {
                    sources.push(self.source(&path, chain)?);
                }
            }

            Ok(())
        }

        /// Returns the source that `path` is, with the asset file that it
        /// becomes.
        fn source(&self, path: &VfsPath, chain: &ConfigChain) -> Result<Source, CookError> {
            let resolution = chain.resolve(self.registry, path)?;
            let output = match resolution {
                Some(resolution) if resolution.cook() => Some(Output {
                    path: mirrored_path(self.content_root, self.output_root, path)?,
                    resolution,
                }),
                _ => None,
            };

            Ok(Source {
                path: path.clone(),
                chain: chain.clone(),
                output,
            })
        }
    }
}

/// Returns the number of Workers that a cook uses when the caller names none.
fn available_workers() -> NonZeroUsize {
    available_parallelism().unwrap_or(NonZeroUsize::MIN)
}

/// The asset file that one source mirrors to, and the Task that cooks the source.
///
/// The path stays beside the Task, so a failure names the asset file that the
/// cook keeps when its source did not cook.
type FileTask = (Option<VfsPath>, Task<Result<Option<VfsPath>, CookError>>);

/// One source file of the content tree, with the Content Configs that cover it.
struct Source {
    /// The source file.
    path: VfsPath,
    /// The Content Configs that cover the file, the root config first.
    chain: ConfigChain,
    /// The asset file that the source becomes, or `None` when it becomes none.
    output: Option<Output>,
}

/// The asset file that one source file cooks.
struct Output {
    /// The path of the asset file.
    path: VfsPath,
    /// The processor and the Processor Settings that cook the file.
    resolution: Resolution,
}

/// Every source of the content tree, resolved: its path, the processor and the
/// Processor Settings that cook it, and the asset file that it becomes.
///
/// A plan holds no two sources that mirror to one asset file, so the build phase
/// cannot write the file of one source over the file of another.
struct Plan {
    /// The sources, in the order that the cook walks the tree.
    sources: Vec<Source>,
}

impl Plan {
    /// Returns the plan of `sources`.
    ///
    /// # Errors
    ///
    /// Returns [CookError::Collision] when two sources mirror to one asset file.
    fn new(sources: Vec<Source>) -> Result<Self, CookError> {
        let mut mirrors: BTreeMap<&VfsPath, &VfsPath> = BTreeMap::new();

        for source in &sources {
            let Some(output) = &source.output else {
                continue;
            };
            if let Some(first) = mirrors.insert(&output.path, &source.path) {
                return Err(CookError::Collision {
                    first: first.clone(),
                    second: source.path.clone(),
                    path: output.path.clone(),
                });
            }
        }

        Ok(Self { sources })
    }
}

/// What the cook of one Asset File needs from the cook that holds it.
///
/// The value is one file's whole input, so the work of one file stands on its
/// own and the cook turns it into a Task.
#[derive(Clone)]
struct FileCook {
    vfs: Arc<Vfs>,
    chains: Arc<ConfigChains>,
    output_root: VfsPath,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
}

impl FileCook {
    /// Imports, processes, and writes the Asset File that `source` becomes.
    ///
    /// `Ok(Some(path))` is the Asset File that this source wrote, `Ok(None)` is a
    /// source that cooks no file of its own, and `Err` is a source that failed.
    async fn cook(self, source: Source) -> Result<Option<VfsPath>, CookError> {
        let Source {
            path,
            chain,
            output,
        } = source;

        let Some(output) = output else {
            return Ok(None);
        };

        self.write(&path, &chain, &output).await
    }

    /// Imports `source`, processes it, and writes the Asset File of `output`.
    async fn write(
        &self,
        source: &VfsPath,
        chain: &ConfigChain,
        output: &Output,
    ) -> Result<Option<VfsPath>, CookError> {
        let (main, subassets) = self.parts(source, chain, &output.resolution).await?;
        self.vfs
            .save(&output.path, &write_asset_file(&main, &subassets))
            .map_err(|error| CookError::Write {
                source: source.clone(),
                config: output.resolution.config().clone(),
                path: output.path.clone(),
                error,
            })?;
        Ok(Some(output.path.clone()))
    }

    /// Returns the Main Asset of the Asset File of `source`, and the pair of
    /// request identity and part of every Subasset that the file holds.
    ///
    /// # Panics
    ///
    /// Panics when two parts answer one request, and when a request that the
    /// cook drained produced no part, because a ref of the file would then name
    /// no entry.
    async fn parts(
        &self,
        source: &VfsPath,
        chain: &ConfigChain,
        resolution: &Resolution,
    ) -> Result<(Part, Vec<(RequestIdentity, Part)>), CookError> {
        let mut dependencies = self.dependencies(source, chain);
        let processor = resolution.processor();
        let config = resolution.config();
        let entry = self
            .registry
            .get(processor.name())
            .expect("the registry built the processor");
        let main = entry
            .part(
                processor,
                Pack {
                    vfs: &self.vfs,
                    source,
                },
                &mut dependencies,
            )
            .map_err(|error| part_error(source, config, error))?;

        // Every request of this Asset File lands in the one map of this file, at
        // any depth, so the cook drains that map until no request remains. A
        // Subasset packs in its own Task, and the requests that it makes join
        // the map for the next round.
        let mut parts: BTreeMap<RequestIdentity, Part> = BTreeMap::new();
        let mut drained: BTreeSet<RequestIdentity> = BTreeSet::new();
        loop {
            let mut tasks = Vec::new();
            while let Some((identity, subasset)) = dependencies.next_request() {
                let request = subasset.context(&dependencies);
                let file = self.clone();
                let config = config.clone();
                drained.insert(identity);
                tasks.push((
                    identity,
                    self.executor
                        .spawn(async move { file.subasset(request, subasset, config).await }),
                ));
            }
            if tasks.is_empty() {
                break;
            }

            for (identity, task) in tasks {
                let part = task.await?;
                assert!(
                    parts.insert(identity, part).is_none(),
                    "two parts answer one request"
                );
            }
        }
        assert_eq!(
            parts.len(),
            drained.len(),
            "every request that the cook drained produced one part"
        );
        Ok((main, parts.into_iter().collect()))
    }

    /// Packs one Subasset that a processor of this file requested into the part
    /// that holds it.
    ///
    /// `config` is the Content Config that selected the processor of this file,
    /// which is the config of an image that the processor decoded.
    async fn subasset(
        self,
        mut dependencies: DependencyContext,
        subasset: Subasset,
        config: VfsPath,
    ) -> Result<Part, CookError> {
        match subasset {
            Subasset::Model {
                name,
                content,
                processor,
            } => {
                let source = content.source().clone();
                let content = Arc::try_unwrap(content).unwrap_or_else(|shared| (*shared).clone());
                let asset = processor
                    .process(content, &mut dependencies)
                    .map_err(|error| CookError::Model {
                        source,
                        config,
                        name,
                        error: Box::new(error),
                    })?;
                Ok(Part::new(&asset))
            }
            Subasset::Decoded {
                name,
                processor,
                content,
            } => {
                let source = dependencies.source().clone();
                let asset = processor
                    .process(content, &mut dependencies)
                    .map_err(|error| CookError::Subasset {
                        source,
                        config,
                        name,
                        error: Box::new(error),
                    })?;
                Ok(Part::new(&asset))
            }
            Subasset::Source {
                path,
                config,
                processor,
                ..
            } => {
                let entry = self
                    .registry
                    .get(processor.name())
                    .expect("the registry built the processor");
                entry
                    .part(
                        &processor,
                        Pack {
                            vfs: &self.vfs,
                            source: &path,
                        },
                        &mut dependencies,
                    )
                    .map_err(|error| part_error(&path, &config, error))
            }
        }
    }

    /// Creates the Dependency Context of `source`, whose stack holds the one
    /// source that the cook packs.
    ///
    /// The context holds the chains of the whole cook, so a reference resolves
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
}

/// Returns the reason that the source did not become a part of its Asset File,
/// naming the source and the Content Config that selected its processor.
fn part_error(source: &VfsPath, config: &VfsPath, error: PartError) -> CookError {
    match error {
        PartError::Import(error) => CookError::Import {
            source: source.clone(),
            config: config.clone(),
            error,
        },
        PartError::Process(error) => CookError::Process {
            source: source.clone(),
            config: config.clone(),
            error,
        },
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

/// A reason a cook did not finish.
#[derive(Debug, Error)]
pub enum CookError {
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
    /// Two sources mirror to one asset file.
    #[error("the sources {first} and {second} both mirror to the asset file {path}")]
    Collision {
        /// The source that the cook walks first.
        first: VfsPath,
        /// The source that the cook walks second.
        second: VfsPath,
        /// The asset file that both become.
        path: VfsPath,
    },
    /// A source does not import.
    #[error(
        "the source {source} does not import: {error}. The config {config} selects its processor."
    )]
    Import {
        /// The source file.
        source: VfsPath,
        /// The Content Config that selected the processor.
        config: VfsPath,
        /// The reason the source does not import.
        #[source]
        error: AssetImportError,
    },
    /// A source does not process.
    #[error(
        "the source {source} does not process: {error}. The config {config} selects its processor."
    )]
    Process {
        /// The source file.
        source: VfsPath,
        /// The Content Config that selected the processor.
        config: VfsPath,
        /// The reason the source does not process.
        #[source]
        error: AssetProcessingError,
    },
    /// A Subasset that the source requested does not process.
    #[error(
        "the image {name} of the source {source} does not process: {error}. The config {config} selects its processor."
    )]
    Subasset {
        /// The source file that requested the Subasset.
        source: VfsPath,
        /// The Content Config that selected the processor.
        config: VfsPath,
        /// The name of the image inside the source file.
        name: String,
        /// The reason the Subasset does not process.
        #[source]
        error: Box<AssetProcessingError>,
    },
    /// A Model that the source requested does not process.
    #[error(
        "the model {name} of the source {source} does not process: {error}. The config {config} selects its processor."
    )]
    Model {
        /// The source file that requested the Model.
        source: VfsPath,
        /// The Content Config that selected the processor.
        config: VfsPath,
        /// The name of the root inside the source file that the Model comes
        /// from.
        name: String,
        /// The reason the Model does not process.
        #[source]
        error: Box<AssetProcessingError>,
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
    #[error(
        "the source {source} does not write the asset file {path}: {error}. The config {config} selects its processor."
    )]
    Write {
        /// The source file.
        source: VfsPath,
        /// The Content Config that selected the processor.
        config: VfsPath,
        /// The asset file.
        path: VfsPath,
        /// The reason the asset file does not write.
        #[source]
        error: io::Error,
    },
    /// A file of the output root that this cook did not write, and that no source
    /// that failed to cook owns, does not remove.
    #[error("the file {path} of the output root does not remove: {error}")]
    Remove {
        /// The file.
        path: VfsPath,
        /// The reason the file does not remove.
        #[source]
        error: io::Error,
    },
}

impl From<ConfigError> for CookError {
    fn from(error: ConfigError) -> Self {
        Self::Config(Box::new(error))
    }
}

/// What the sweep of one output root did.
#[derive(Default)]
struct Sweep {
    /// Every reason the sweep did not clean a path, in path order.
    failures: Vec<CookError>,
}

impl Sweep {
    /// Removes `path`, which no source of the cook wrote.
    ///
    /// A file that the VFS does not hold is nothing to remove.
    fn remove(&mut self, vfs: &Vfs, path: &VfsPath) {
        match vfs.remove(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => self.fail(CookError::Remove {
                path: path.clone(),
                error,
            }),
        }
    }

    /// Records that the sweep did not clean a path.
    fn fail(&mut self, error: CookError) {
        self.failures.push(error);
    }
}

/// Returns the path of the entry `name` in `directory`.
fn child(directory: &VfsPath, name: &str) -> Result<VfsPath, CookError> {
    let path = if directory.as_str() == "/" {
        format!("/{name}")
    } else {
        format!("{}/{name}", directory.as_str())
    };
    VfsPath::new(&path).map_err(|source| CookError::Path {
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
