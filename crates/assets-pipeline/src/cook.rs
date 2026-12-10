//! The Asset Cooker: the walk over the Bundle Configs, the plan that they
//! declare, and the Bundle that each config becomes.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, io,
    num::NonZeroUsize,
    sync::Arc,
    thread::available_parallelism,
};

use assets::AssetId;
use assets::file::{EXTENSION as ASSET_EXTENSION, Part, write_asset_file};
use async_pool::{Executor, Task};
use thiserror::Error;
use vfs::{Vfs, VfsPath};

use crate::{
    AssetImportError, AssetProcessingError,
    bundle::{ConfigError, RootAsset},
    dependency::{DependencyContext, Subasset, source_id},
    processor::{ContentProcessor, Pack, PartError, ProcessorRegistry},
};

/// Reads the Bundle Configs and writes one Bundle per config.
///
/// The cooker collects before it builds. The collect phase walks the directory
/// of Bundle Configs, resolves every Root Asset of every config against the
/// Processor Registry, and checks that no root name repeats across the project
/// and that no bundle holds two roots of one Asset Id, into one plan. The build
/// phase packs the Root Assets of one bundle with one request map and writes the
/// payload table and the name table of its file. It writes through [Vfs::save],
/// which writes a temporary file and renames it, so an interrupted cook leaves
/// no partial file.
///
/// Each bundle is one Task on the cooker's Executor, and each Member that a
/// bundle requests is one Task that its bundle spawns, so the cook uses every
/// Worker of the Thread Pool. A Task waits for another Task with an await and
/// never with a blocking call, so a bundle finishes even when its Members run on
/// one Worker.
///
/// A bundle that fails to cook keeps the file that the last cook wrote for it,
/// so one broken source does not stop the game from running. The cook reports
/// the first failure in the order that it walks the configs.
pub struct AssetCooker {
    vfs: Arc<Vfs>,
    config_root: VfsPath,
    output_root: VfsPath,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
}

impl fmt::Debug for AssetCooker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AssetCooker")
            .field("config_root", &self.config_root)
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
        config_root: VfsPath,
        output_root: VfsPath,
        registry: Arc<ProcessorRegistry>,
    ) -> Self {
        Self::with_workers(vfs, config_root, output_root, registry, available_workers())
    }

    /// Creates a cooker whose Thread Pool holds `workers` Workers.
    ///
    /// One VFS instance serves both roots.
    #[must_use]
    pub fn with_workers(
        vfs: Arc<Vfs>,
        config_root: VfsPath,
        output_root: VfsPath,
        registry: Arc<ProcessorRegistry>,
        workers: NonZeroUsize,
    ) -> Self {
        Self {
            vfs,
            config_root,
            output_root,
            registry,
            executor: Arc::new(Executor::new(workers)),
        }
    }

    /// Cooks every Bundle Config of the config tree, and logs every failure.
    ///
    /// The cook collects before it builds. The collect phase resolves every
    /// config of the tree into one plan, and the build phase cooks the bundles
    /// of that plan. A collect that stops before it holds a plan returns at once,
    /// so a cook that cannot resolve the config tree writes nothing.
    ///
    /// # Errors
    ///
    /// Returns a [CookError] when the config tree does not list, when a config
    /// does not read or does not resolve, when two configs declare one root name,
    /// when one bundle declares two roots of one Asset Id, when a source does not
    /// import or does not process, when a processor requests a dependency that
    /// does not hold, when a bundle holds two parts of one name, or when a file
    /// does not write.
    ///
    /// The error is the first failure in the order that the cook walks the
    /// configs, so it does not depend on the order that the Tasks finish in.
    ///
    /// A cook that answers `Ok` leaves a bundle for every config that it cooked.
    /// A cook that answers `Err` leaves the file of every bundle that failed as
    /// an earlier cook left it.
    ///
    /// # Panics
    ///
    /// Panics when the calling thread is a Worker of an Executor, because the
    /// cooker waits for the Tasks of the cook on the calling thread.
    pub fn cook(&self) -> Result<(), CookError> {
        let plan = collect::Collect {
            vfs: &self.vfs,
            config_root: &self.config_root,
            output_root: &self.output_root,
            registry: &self.registry,
        }
        .plan()?;

        Build {
            vfs: Arc::clone(&self.vfs),
            registry: Arc::clone(&self.registry),
            executor: Arc::clone(&self.executor),
        }
        .cook(plan)
    }
}

/// The build phase: cooks every Bundle of a [Plan].
///
/// The value holds no config root, so the build phase takes its bundles from the
/// [Plan] alone and cannot reach the walk over the config tree.
struct Build {
    vfs: Arc<Vfs>,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
}

impl Build {
    /// Runs one Task per Bundle of `plan`.
    ///
    /// A bundle that fails keeps the file that the last cook wrote for it,
    /// because the cook writes a file only once its whole payload table holds.
    fn cook(&self, plan: Plan) -> Result<(), CookError> {
        let file = BundleCook {
            vfs: Arc::clone(&self.vfs),
            registry: Arc::clone(&self.registry),
            executor: Arc::clone(&self.executor),
        };

        let outcomes = self.executor.block_on(async {
            let tasks: Vec<(VfsPath, Task<Result<(), CookError>>)> = plan
                .bundles
                .into_iter()
                .map(|bundle| {
                    let path = bundle.output.clone();
                    let file = file.clone();
                    (path, self.executor.spawn(file.cook(bundle)))
                })
                .collect();

            let mut outcomes = Vec::with_capacity(tasks.len());
            for (path, task) in tasks {
                outcomes.push((path, task.await));
            }
            outcomes
        });

        let mut failures = Vec::new();
        for (path, outcome) in outcomes {
            if let Err(error) = outcome {
                log::warn!("the cook keeps {path}, because its bundle did not cook");
                failures.push(error);
            }
        }
        for error in &failures {
            log::error!("{error}");
        }

        match failures.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

/// The collect phase: reads the config tree and resolves every Root Asset of
/// every config into a [Plan] before the build phase cooks any of them.
///
/// The walk is private to this module, so the build phase reaches the tree
/// through [Collect::plan] alone and cannot cook a bundle while a walk runs.
mod collect {
    use vfs::{Vfs, VfsPath};

    use crate::{bundle, bundle::BundleConfig, processor::ProcessorRegistry};

    use super::{Bundle, CookError, Plan, child, extension_of, mirrored_path};

    /// The config tree, the Output Tree, and the Processor Registry that
    /// resolves the processor of every Root Asset.
    pub(super) struct Collect<'a> {
        pub(super) vfs: &'a Vfs,
        pub(super) config_root: &'a VfsPath,
        pub(super) output_root: &'a VfsPath,
        pub(super) registry: &'a ProcessorRegistry,
    }

    impl Collect<'_> {
        /// Returns the Bundle of every config of the tree, resolved, in walk
        /// order.
        ///
        /// # Errors
        ///
        /// Returns a [CookError] when the config tree does not list, when a
        /// config does not read or does not resolve, when a name of the tree does
        /// not name a virtual path, when a config does not lie under the config
        /// root, when two configs declare one root name, or when one bundle
        /// declares two roots of one Asset Id.
        pub(super) fn plan(&self) -> Result<Plan, CookError> {
            let mut bundles = Vec::new();
            self.walk(self.config_root, &mut bundles)?;
            Plan::new(bundles)
        }

        /// Collects the Bundle of every config below `directory`.
        ///
        /// The walk resolves each config, so a config that does not resolve stops
        /// the cook before any Task spawns.
        fn walk(&self, directory: &VfsPath, bundles: &mut Vec<Bundle>) -> Result<(), CookError> {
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
                    self.walk(&path, bundles)?;
                } else if extension_of(&path) == Some(bundle::EXTENSION) {
                    bundles.push(self.bundle(&path)?);
                }
            }

            Ok(())
        }

        /// Returns the Bundle that the config file `config` declares.
        fn bundle(&self, config: &VfsPath) -> Result<Bundle, CookError> {
            let file = BundleConfig::load(self.vfs, config)?;
            let roots = file.roots(self.registry)?;
            let output = mirrored_path(self.config_root, self.output_root, config)?;

            Ok(Bundle {
                config: config.clone(),
                output,
                roots,
            })
        }
    }
}

/// Returns the number of Workers that a cook uses when the caller names none.
fn available_workers() -> NonZeroUsize {
    available_parallelism().unwrap_or(NonZeroUsize::MIN)
}

/// One Bundle of a plan: the config that declares it, the file that it becomes,
/// and the Root Assets that the config declares.
struct Bundle {
    /// The Bundle Config file.
    config: VfsPath,
    /// The Bundle file that the config becomes.
    output: VfsPath,
    /// The Root Assets of the config, in the order that it declares them.
    roots: Vec<RootAsset>,
}

/// Every Bundle of the config tree, resolved.
///
/// A plan holds no two configs that declare one root name, and no bundle that
/// declares two roots of one Asset Id, so the build phase cannot give one name
/// two assets and cannot give one asset two payloads.
struct Plan {
    /// The bundles, in the order that the cook walks the tree.
    bundles: Vec<Bundle>,
}

impl Plan {
    /// Returns the plan of `bundles`.
    ///
    /// # Errors
    ///
    /// Returns [CookError::RootName] when two configs declare one root name, and
    /// [CookError::AssetId] when one bundle declares two roots of one Asset Id.
    fn new(bundles: Vec<Bundle>) -> Result<Self, CookError> {
        let mut names: BTreeMap<&str, &VfsPath> = BTreeMap::new();
        for bundle in &bundles {
            for root in &bundle.roots {
                if let Some(first) = names.insert(root.name(), &bundle.config) {
                    return Err(CookError::RootName {
                        name: root.name().to_owned(),
                        first: first.clone(),
                        second: bundle.config.clone(),
                    });
                }
            }
        }

        for bundle in &bundles {
            let mut ids: BTreeMap<AssetId, &str> = BTreeMap::new();
            for root in &bundle.roots {
                let id = source_id(root.source(), root.settings());
                if let Some(first) = ids.insert(id, root.name()) {
                    return Err(CookError::AssetId {
                        config: bundle.config.clone(),
                        id,
                        first: first.to_owned(),
                        second: root.name().to_owned(),
                    });
                }
            }
        }

        Ok(Self { bundles })
    }
}

/// What the cook of one Bundle needs from the cook that holds it.
///
/// The value is one bundle's whole input, so the work of one bundle stands on
/// its own and the cook turns it into a Task.
#[derive(Clone)]
struct BundleCook {
    vfs: Arc<Vfs>,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
}

impl BundleCook {
    /// Packs every part of `bundle` and writes its Bundle file.
    async fn cook(self, bundle: Bundle) -> Result<(), CookError> {
        let parts = self.parts(&bundle).await?;
        let bytes = write_bundle(parts);
        self.vfs
            .save(&bundle.output, &bytes)
            .map_err(|error| CookError::Write {
                config: bundle.config.clone(),
                path: bundle.output.clone(),
                error,
            })
    }

    /// Returns the pair of Asset Id and part of every entry that `bundle`
    /// holds.
    ///
    /// The Root Assets go in first, and a Member whose id a Root Asset already
    /// holds is dropped, because the file holds one entry per Asset Id and the
    /// payload of that id is the same one.
    ///
    /// # Panics
    ///
    /// Panics when two parts answer one request, and when a request that the
    /// cook drained produced no part, because a ref of the file would then name
    /// no entry.
    async fn parts(&self, bundle: &Bundle) -> Result<BTreeMap<AssetId, Part>, CookError> {
        let anchor = bundle
            .roots
            .first()
            .map(|root| DependencyContext::new(root.source().clone()))
            .expect("a Bundle Config declares at least one Root Asset");

        let mut parts: BTreeMap<AssetId, Part> = BTreeMap::new();
        for root in &bundle.roots {
            let mut dependencies = anchor.for_source(root.source().clone());
            let part = self.root(root, &bundle.config, &mut dependencies)?;
            parts.insert(source_id(root.source(), root.settings()), part);
        }

        // Every request of this Bundle lands in the one map of this Bundle, at
        // any depth, so the cook drains that map until no request remains. A
        // Member packs in its own Task, and the requests that it makes join the
        // map for the next round.
        let mut members: BTreeMap<AssetId, Part> = BTreeMap::new();
        let mut drained: BTreeSet<AssetId> = BTreeSet::new();
        loop {
            let mut tasks = Vec::new();
            while let Some((id, subasset)) = anchor.next_request() {
                let request = subasset.context(&anchor);
                let file = self.clone();
                let config = bundle.config.clone();
                drained.insert(id);
                tasks.push((
                    id,
                    self.executor
                        .spawn(async move { file.subasset(request, subasset, config).await }),
                ));
            }
            if tasks.is_empty() {
                break;
            }

            for (id, task) in tasks {
                let part = task.await?;
                assert!(
                    members.insert(id, part).is_none(),
                    "two parts answer one request"
                );
            }
        }
        assert_eq!(
            members.len(),
            drained.len(),
            "every request that the cook drained produced one part"
        );

        for (id, part) in members {
            parts.entry(id).or_insert(part);
        }

        self.unique_names(bundle, &parts)?;
        Ok(parts)
    }

    /// Packs the part of one Root Asset, under the name that its config gives it.
    fn root(
        &self,
        root: &RootAsset,
        config: &VfsPath,
        dependencies: &mut DependencyContext,
    ) -> Result<Part, CookError> {
        let entry = self
            .registry
            .get(root.processor().name())
            .expect("the registry built the processor");
        let part = entry
            .part(
                root.processor(),
                Pack {
                    vfs: &self.vfs,
                    source: root.source(),
                },
                dependencies,
            )
            .map_err(|error| part_error(root.source(), config, error))?;

        Ok(part.with_name(root.name()))
    }

    /// Packs one request that a processor of this bundle made into the part that
    /// holds it.
    ///
    /// `config` is the Bundle Config that declares the bundle, which names the
    /// file that asked when a request fails.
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
                        name: name.clone(),
                        error: Box::new(error),
                    })?;
                Ok(Part::named(&name, &asset))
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
                entry,
                processor,
            } => entry
                .part(
                    &processor,
                    Pack {
                        vfs: &self.vfs,
                        source: &path,
                    },
                    &mut dependencies,
                )
                .map_err(|error| part_error(&path, &config, error)),
        }
    }

    /// Refuses a bundle in which two parts carry one name.
    ///
    /// A name reaches one entry of the file, so two parts of one name would give
    /// the game two answers to one question. A root name is unique across the
    /// project, so the only repeat that reaches here is a name that a processor
    /// gave a Member.
    ///
    /// # Errors
    ///
    /// Returns [CookError::Name] when two parts carry one name.
    fn unique_names(
        &self,
        bundle: &Bundle,
        parts: &BTreeMap<AssetId, Part>,
    ) -> Result<(), CookError> {
        let mut names: BTreeMap<&str, AssetId> = BTreeMap::new();
        for (id, part) in parts {
            let Some(name) = part.name() else {
                continue;
            };
            if let Some(first) = names.insert(name, *id) {
                return Err(CookError::Name {
                    config: bundle.config.clone(),
                    name: name.to_owned(),
                    first,
                    second: *id,
                });
            }
        }

        Ok(())
    }
}

/// Returns the bytes of the Bundle that holds `parts`.
///
/// The least Asset Id is the root entry of the file and the rest are its
/// members, so the entry that a file opens on follows from the set of assets that
/// the bundle holds and not from the order in which the cook packed them.
fn write_bundle(mut parts: BTreeMap<AssetId, Part>) -> Vec<u8> {
    let (root_id, root) = parts.pop_first().expect("a bundle holds a part");
    let members: Vec<(AssetId, Part)> = parts.into_iter().collect();
    write_asset_file(root_id, &root, &members)
}

/// Returns the reason that the source did not become a part of its Bundle,
/// naming the source and the Bundle Config that declares it.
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

/// Returns the path of the Bundle that mirrors `config`.
///
/// # Errors
///
/// Returns an [AssetPathError] when `config` does not lie under `config_root`,
/// when it holds no extension to replace, or when the mirrored path does not name
/// a virtual path.
pub fn mirrored_path(
    config_root: &VfsPath,
    output_root: &VfsPath,
    config: &VfsPath,
) -> Result<VfsPath, AssetPathError> {
    let path =
        relative(config_root.as_str(), config.as_str()).ok_or_else(|| AssetPathError::Outside {
            file: config.clone(),
            root: config_root.clone(),
        })?;
    let path =
        with_extension(path, ASSET_EXTENSION).ok_or_else(|| AssetPathError::NoExtension {
            file: config.clone(),
        })?;
    let root = output_root.as_str();
    let root = root.strip_suffix('/').unwrap_or(root);
    let path = format!("{root}/{path}");
    VfsPath::new(&path).map_err(|source| AssetPathError::Path { path, source })
}

/// A reason the Bundle path of a config does not follow from its config path.
#[derive(Debug, Error)]
pub enum AssetPathError {
    /// A config does not lie under the config root.
    #[error("the config {file} does not lie under the config root {root}")]
    Outside {
        /// The config file.
        file: VfsPath,
        /// The config root.
        root: VfsPath,
    },
    /// A config file holds no extension, so its Bundle path does not follow.
    #[error("the config {file} holds no extension to replace")]
    NoExtension {
        /// The config file.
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
    /// A Bundle Config does not hold.
    #[error(transparent)]
    Config(Box<ConfigError>),
    /// A directory of the config tree does not list.
    #[error("the directory {path} does not list: {source}")]
    List {
        /// The directory.
        path: VfsPath,
        /// The reason the directory does not list.
        #[source]
        source: io::Error,
    },
    /// Two Bundle Configs declare one root name.
    #[error(
        "the configs {first} and {second} both declare the root {name}, and a root name is unique across the project"
    )]
    RootName {
        /// The root name that both configs declare.
        name: String,
        /// The config that the cook walks first.
        first: VfsPath,
        /// The config that the cook walks second.
        second: VfsPath,
    },
    /// One Bundle Config declares two Root Assets of one Asset Id.
    #[error(
        "the config {config} gives the roots {first} and {second} the same Asset Id {id}, and a bundle holds one entry per Asset Id"
    )]
    AssetId {
        /// The config file.
        config: VfsPath,
        /// The Asset Id that both roots give.
        id: AssetId,
        /// The root that the config declares first.
        first: String,
        /// The root that the config declares second.
        second: String,
    },
    /// Two parts of one Bundle carry one name.
    #[error(
        "the bundle {config} holds two parts named {name}, the assets {first} and {second}, and a name reaches one entry"
    )]
    Name {
        /// The config file.
        config: VfsPath,
        /// The name that both parts carry.
        name: String,
        /// One part of that name.
        first: AssetId,
        /// The other part of that name.
        second: AssetId,
    },
    /// A source does not import.
    #[error("the source {source} of the bundle {config} does not import: {error}")]
    Import {
        /// The source file.
        source: VfsPath,
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The reason the source does not import.
        #[source]
        error: AssetImportError,
    },
    /// A source does not process.
    #[error("the source {source} of the bundle {config} does not process: {error}")]
    Process {
        /// The source file.
        source: VfsPath,
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The reason the source does not process.
        #[source]
        error: AssetProcessingError,
    },
    /// An image that a source requested does not process.
    #[error(
        "the image {name} of the source {source} in the bundle {config} does not process: {error}"
    )]
    Subasset {
        /// The source file that requested the image.
        source: VfsPath,
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The name of the image inside the source file.
        name: String,
        /// The reason the image does not process.
        #[source]
        error: Box<AssetProcessingError>,
    },
    /// A Model that a source requested does not process.
    #[error(
        "the model {name} of the source {source} in the bundle {config} does not process: {error}"
    )]
    Model {
        /// The source file that requested the Model.
        source: VfsPath,
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The name of the Model.
        name: String,
        /// The reason the Model does not process.
        #[source]
        error: Box<AssetProcessingError>,
    },
    /// The Bundle path of a config does not follow from its config path.
    #[error(transparent)]
    AssetPath(#[from] AssetPathError),
    /// A path of the config tree does not hold a virtual path.
    #[error("{path} does not name a virtual path: {source}")]
    Path {
        /// The path that does not hold.
        path: String,
        /// The reason the path does not hold.
        #[source]
        source: vfs::PathError,
    },
    /// A Bundle file does not write.
    #[error("the bundle {config} does not write the file {path}: {error}")]
    Write {
        /// The Bundle Config that declares the bundle.
        config: VfsPath,
        /// The Bundle file.
        path: VfsPath,
        /// The reason the file does not write.
        #[source]
        error: io::Error,
    },
}

impl From<ConfigError> for CookError {
    fn from(error: ConfigError) -> Self {
        Self::Config(Box::new(error))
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

/// Returns `path` relative to `directory`, or `None` when it does not lie under
/// it.
fn relative<'a>(directory: &str, path: &'a str) -> Option<&'a str> {
    if directory.is_empty() {
        return path.strip_prefix('/');
    }
    path.strip_prefix(directory)?.strip_prefix('/')
}

/// Returns the extension of `path`, without the dot.
fn extension_of(path: &VfsPath) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    (!stem.is_empty() && !extension.is_empty()).then_some(extension)
}
