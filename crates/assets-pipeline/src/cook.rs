//! The Asset Cooker: the walk over the content tree, the resolution of every
//! source, and the asset file that each source becomes.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, io,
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
/// The cooker walks the content root, resolves the processor and the Processor
/// Settings of each source against the Content Configs that cover it, imports
/// the source, processes it, and writes the Main Asset and the Subassets that
/// the processor requested into the asset file that mirrors the source path. It
/// writes through [Vfs::save], which writes a temporary file and renames it, so
/// an interrupted cook leaves no partial file.
///
/// Each source file is one Task on the cooker's Executor, and each Subasset of
/// that file is one Task that its file spawns, so the cook uses every Worker of
/// the Thread Pool. A Task waits for another Task with an await and never with a
/// blocking call, so a file finishes even when its Subassets run on one Worker.
///
/// Once every Task has finished, the cooker sweeps the output root and removes
/// every file that the cook did not write, so the tree holds the asset file of
/// every source that cooked and no other file.
pub struct AssetCooker {
    vfs: Arc<Vfs>,
    content_root: VfsPath,
    output_root: VfsPath,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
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

    /// Cooks every source of the content tree.
    ///
    /// # Errors
    ///
    /// Returns a [CookFailure] when the content root holds no Content Config,
    /// when a config does not resolve, when the content tree holds a name that a
    /// virtual path cannot hold or two sources that mirror to one asset file,
    /// when a source does not import or does not process, when a
    /// processor requests a dependency that does not hold, when a write fails, or
    /// when a file of the output root that the cook did not write does not
    /// remove.
    ///
    /// The failure holds the first error in the order that the cook walks the
    /// tree, and then the first path that the sweep of the output root did not
    /// clean, so the error of a failed cook does not depend on the order that
    /// the Tasks finish in. The report holds what the cook did before it
    /// stopped.
    ///
    /// A cook that answers `Ok` leaves an output root in which every file is the
    /// asset file of a source that this cook cooked. A cook that answers `Err`
    /// leaves a tree that the caller must not trust.
    ///
    /// # Panics
    ///
    /// Panics when the calling thread is a Worker of an Executor, because the
    /// cooker waits for the Tasks of the cook on the calling thread.
    pub fn cook(&self) -> Result<CookReport, CookFailure> {
        let chains = Arc::new(ConfigChains::new(
            Arc::clone(&self.vfs),
            self.content_root.clone(),
        ));
        let sink = Arc::new(Mutex::new(ReportSink::default()));
        let result = self.run(chains, Arc::clone(&sink));
        let report = sink.lock().expect("the report sink").report();

        match result {
            Ok(()) => Ok(report),
            Err(error) => Err(CookFailure { error, report }),
        }
    }

    /// Guards the content tree, runs one Task per source file that it holds, and
    /// sweeps the output root once every Task has finished.
    ///
    /// A walk that stops before it spawns a Task returns at once, so a cook that
    /// cannot resolve the content tree removes nothing.
    fn run(
        &self,
        chains: Arc<ConfigChains>,
        sink: Arc<Mutex<ReportSink>>,
    ) -> Result<(), Arc<CookError>> {
        let chain = chains.chain(&self.content_root).map_err(shared)?;
        let mut sources = Vec::new();
        self.walk(&chains, &self.content_root, &chain, &mut sources)
            .map_err(shared)?;
        guard_mirrors(&sources).map_err(shared)?;

        let file = FileCook {
            vfs: Arc::clone(&self.vfs),
            chains,
            output_root: self.output_root.clone(),
            registry: Arc::clone(&self.registry),
            executor: Arc::clone(&self.executor),
            sink: Arc::clone(&sink),
        };

        let failure = self.executor.block_on(async {
            let tasks: Vec<Task<Result<(), Arc<CookError>>>> = sources
                .into_iter()
                .map(|source| {
                    let file = file.clone();
                    self.executor.spawn(file.cook(source))
                })
                .collect();

            let mut failure = None;
            for task in tasks {
                let result = task.await;
                if failure.is_none() {
                    failure = result.err();
                }
            }

            failure
        });

        let sweep = self.sweep(&sink);
        match failure.or(sweep) {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Removes every file under the output root that this cook did not write.
    ///
    /// The sweep is the one rule that the output root loses a file by: a source
    /// that the content tree no longer holds, a source that a rule stops
    /// cooking, and a source that did not cook leave no written file behind, so
    /// the sweep covers them all. It removes files and leaves empty directories
    /// in place, and a missing output root sweeps nothing.
    ///
    /// Returns the first failure in path order, which is a file that does not
    /// remove or a directory that does not list. Either one means that the output
    /// root still holds a file that this cook did not write.
    fn sweep(&self, sink: &Mutex<ReportSink>) -> Option<Arc<CookError>> {
        let written = sink.lock().expect("the report sink").written.clone();
        let mut sweep = Sweep::default();
        self.stale_files(&self.output_root, &written, &mut sweep);

        let failure = sweep
            .failures
            .first()
            .map(|failed| Arc::clone(&failed.error));
        let mut sink = sink.lock().expect("the report sink");
        sink.removed = sweep.removed;
        sink.sweep_failures = sweep.failures;
        failure
    }

    /// Removes every file below `directory` that this cook did not write.
    fn stale_files(&self, directory: &VfsPath, written: &BTreeSet<VfsPath>, sweep: &mut Sweep) {
        let entries = match self.vfs.read_dir(directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                sweep.fail(
                    directory,
                    CookError::List {
                        path: directory.clone(),
                        source: error,
                    },
                );
                return;
            }
        };

        for entry in entries {
            let path = match child(directory, &entry.name) {
                Ok(path) => path,
                Err(error) => {
                    sweep.fail(directory, error);
                    continue;
                }
            };

            if entry.is_dir {
                self.stale_files(&path, written, sweep);
            } else if !written.contains(&path) {
                sweep.remove(&self.vfs, &path);
            }
        }
    }

    /// Collects every source file of the tree below `directory`.
    ///
    /// The walk resolves each source, so a config that does not resolve and a
    /// name that a virtual path cannot hold stop the cook before any Task
    /// spawns.
    fn walk(
        &self,
        chains: &ConfigChains,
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
                let chain = chains.chain(&path)?;
                self.walk(chains, &path, &chain, sources)?;
            } else {
                sources.push(self.source(&path, chain)?);
            }
        }

        Ok(())
    }

    /// Returns the source that `path` is, with the asset file that it becomes.
    fn source(&self, path: &VfsPath, chain: &ConfigChain) -> Result<Source, CookError> {
        let resolution = chain.resolve(&self.registry, path)?;
        let output = match resolution {
            Some(resolution) if resolution.cook() => Some(Output {
                path: mirrored_path(&self.content_root, &self.output_root, path)?,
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

/// Returns `error` as the error that a Task of the cook hands back.
///
/// The cook shares one error with the report and with the caller, so a reader
/// learns the reason of a failed source from either of them.
fn shared(error: impl Into<CookError>) -> Arc<CookError> {
    Arc::new(error.into())
}

/// Returns the number of Workers that a cook uses when the caller names none.
fn available_workers() -> NonZeroUsize {
    available_parallelism().unwrap_or(NonZeroUsize::MIN)
}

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

/// Returns an error when two sources of the tree mirror to one asset file.
fn guard_mirrors(sources: &[Source]) -> Result<(), CookError> {
    let mut mirrors: BTreeMap<&VfsPath, &VfsPath> = BTreeMap::new();

    for source in sources {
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

    Ok(())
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
    sink: Arc<Mutex<ReportSink>>,
}

impl FileCook {
    /// Imports, processes, and writes the Asset File that `source` becomes.
    ///
    /// A source that cooks no file writes nothing, and the sweep of the output
    /// root removes the asset file that an earlier cook wrote for it.
    async fn cook(self, source: Source) -> Result<(), Arc<CookError>> {
        let Source {
            path,
            chain,
            output,
        } = source;

        let Some(output) = output else {
            self.count_ignored();
            return Ok(());
        };

        self.write(&path, &chain, &output)
            .await
            .map_err(|error| self.fail(&path, error))
    }

    /// Imports `source`, processes it, and writes the Asset File of `output`.
    async fn write(
        &self,
        source: &VfsPath,
        chain: &ConfigChain,
        output: &Output,
    ) -> Result<(), CookError> {
        let parts = self.parts(source, chain, &output.resolution).await?;
        self.vfs
            .save(&output.path, &write_asset_file(&parts.parts))
            .map_err(|error| CookError::Write {
                source: source.clone(),
                config: output.resolution.config().clone(),
                path: output.path.clone(),
                error,
            })?;
        self.record_written(&output.path);
        self.count_embedded(&parts.embedded);
        Ok(())
    }

    /// Returns the parts of the Asset File of `source`: the Main Asset first,
    /// then one part per Subasset in index order.
    async fn parts(
        &self,
        source: &VfsPath,
        chain: &ConfigChain,
        resolution: &Resolution,
    ) -> Result<FileParts, CookError> {
        let mut dependencies = self.dependencies(source, chain);
        let main = self.source_part(
            source,
            resolution.processor(),
            resolution.config(),
            &mut dependencies,
        )?;
        let config = resolution.config().clone();

        let mut tasks = Vec::new();
        while let Some(subasset) = dependencies.next_request() {
            let request = subasset.context(&dependencies);
            let file = self.clone();
            let config = config.clone();
            tasks.push(
                self.executor
                    .spawn(async move { file.subasset(request, subasset, config).await }),
            );
        }

        let mut parts = FileParts {
            parts: vec![main.part],
            embedded: Vec::new(),
        };
        for task in tasks {
            let (part, embedded) = task.await?;
            parts.parts.push(part.part);
            if let Some(embedded) = embedded {
                parts.embedded.push(embedded);
            }
        }
        Ok(parts)
    }

    /// Imports `source` and packs its content with `processor` into the part
    /// that holds it.
    ///
    /// `config` is the Content Config that selected `processor`, so a failure
    /// names the file that the author edits.
    fn source_part(
        &self,
        source: &VfsPath,
        processor: &Processor,
        config: &VfsPath,
        dependencies: &mut DependencyContext,
    ) -> Result<Packed, CookError> {
        match processor {
            Processor::Image(processor) => self.part(
                source,
                config,
                &ImageImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
            Processor::Geometry(processor) => self.part(
                source,
                config,
                &GeometryImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
            Processor::Shader(processor) => self.part(
                source,
                config,
                &ShaderImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
            Processor::Opus(processor) => self.part(
                source,
                config,
                &AudioImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
            Processor::Pcm(processor) => self.part(
                source,
                config,
                &AudioImporter::new(&self.vfs),
                |content, dependencies| processor.process(content, dependencies),
                dependencies,
            ),
        }
    }

    /// Packs one Subasset that a processor of this file requested into the part
    /// that holds it, with the source that the part embeds.
    ///
    /// `config` is the Content Config that selected the processor of this file,
    /// which is the config of an image that the processor decoded.
    async fn subasset(
        self,
        mut dependencies: DependencyContext,
        subasset: Subasset,
        config: VfsPath,
    ) -> Result<(Packed, Option<(VfsPath, u64)>), CookError> {
        match subasset {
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
                Ok((packed(&asset), None))
            }
            Subasset::Source {
                path,
                config,
                processor,
                ..
            } => {
                let packed = self.source_part(&path, &processor, &config, &mut dependencies)?;
                let payload = packed.payload;
                Ok((packed, Some((path, payload))))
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

    /// Imports `source`, processes the content, and returns the part that holds
    /// the asset.
    fn part<C: Content, A: Asset>(
        &self,
        source: &VfsPath,
        config: &VfsPath,
        importer: &impl ContentImporter<C>,
        process: impl FnOnce(C, &mut DependencyContext) -> Result<A, AssetProcessingError>,
        dependencies: &mut DependencyContext,
    ) -> Result<Packed, CookError> {
        let content = importer.import(source).map_err(|error| CookError::Import {
            source: source.clone(),
            config: config.clone(),
            error,
        })?;
        let asset = process(content, dependencies).map_err(|error| CookError::Process {
            source: source.clone(),
            config: config.clone(),
            error,
        })?;
        Ok(packed(&asset))
    }

    /// Records the asset file that this cook wrote, so the sweep keeps it.
    fn record_written(&self, path: &VfsPath) {
        self.sink
            .lock()
            .expect("the report sink")
            .written
            .insert(path.clone());
    }

    fn count_ignored(&self) {
        self.sink.lock().expect("the report sink").ignored += 1;
    }

    /// Records the reason that `source` did not cook, and returns it.
    ///
    /// The cook keeps every failure, and the error that the cook returns is the
    /// first one in the order that the cook walks the tree, so the report and the
    /// error tell the same story.
    fn fail(&self, source: &VfsPath, error: CookError) -> Arc<CookError> {
        let error = Arc::new(error);
        self.sink
            .lock()
            .expect("the report sink")
            .failures
            .push(FailedSource {
                source: source.clone(),
                error: Arc::clone(&error),
            });
        error
    }

    /// Records that this file stores the payload of every source that it embeds,
    /// so the report counts the bytes that two files store twice.
    fn count_embedded(&self, embedded: &[(VfsPath, u64)]) {
        let mut sink = self.sink.lock().expect("the report sink");

        for (source, payload) in embedded {
            *sink.embedded.entry((source.clone(), *payload)).or_default() += 1;
        }
    }
}

/// Serializes `asset` into the part of an Asset File that holds it, with the
/// length of the payload that the part stores.
///
/// # Panics
///
/// Panics when `asset` does not serialize into memory, which [Part::new] rejects
/// the same way.
fn packed<A: Asset>(asset: &A) -> Packed {
    let payload = asset
        .write_to_vec()
        .expect("an asset serializes into memory")
        .len() as u64;

    Packed {
        part: Part::new(asset),
        payload,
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

/// One part of an Asset File, with the length of the payload that it stores.
struct Packed {
    /// The part that the file stores.
    part: Part,
    /// The length of the serialized payload, before the compression of its type.
    payload: u64,
}

/// The parts of one Asset File, with the payload of every source that it embeds.
struct FileParts {
    /// The Main Asset first, then one part per Subasset in index order.
    parts: Vec<Part>,
    /// The source and the payload length of every Subasset that the file embeds.
    embedded: Vec<(VfsPath, u64)>,
}

/// What the Tasks of one cook report into.
#[derive(Default)]
struct ReportSink {
    /// Every asset file that the cook wrote, which the sweep keeps.
    written: BTreeSet<VfsPath>,
    ignored: usize,
    /// How many files the sweep removed.
    removed: usize,
    failures: Vec<FailedSource>,
    sweep_failures: Vec<FailedSweep>,
    /// How many files of the cook store one payload of one source.
    embedded: BTreeMap<(VfsPath, u64), usize>,
}

impl ReportSink {
    /// Returns the report of the cook.
    ///
    /// The failures come out in path order, so a cook on one Worker and a cook
    /// on four Workers report the same.
    fn report(&mut self) -> CookReport {
        let mut failures = std::mem::take(&mut self.failures);
        failures.sort_by(|left, right| left.source.cmp(&right.source));
        let mut sweep_failures = std::mem::take(&mut self.sweep_failures);
        sweep_failures.sort_by(|left, right| left.path.cmp(&right.path));

        let duplicated = self
            .embedded
            .iter()
            .map(|((_, payload), files)| (*files as u64 - 1) * payload)
            .sum();

        CookReport {
            written: self.written.len(),
            ignored: self.ignored,
            removed: self.removed,
            failures,
            sweep_failures,
            duplicated,
        }
    }
}

/// What one cook did.
#[derive(Debug, Default)]
pub struct CookReport {
    written: usize,
    ignored: usize,
    removed: usize,
    failures: Vec<FailedSource>,
    sweep_failures: Vec<FailedSweep>,
    duplicated: u64,
}

impl CookReport {
    /// Returns the number of asset files that the cook wrote.
    #[must_use]
    pub fn written(&self) -> usize {
        self.written
    }

    /// Returns the number of sources that the cook passed over on purpose,
    /// because no Content Config names them or because a rule sets
    /// `cook = false` for them.
    ///
    /// An ignored source is no failure: the cook never attempted it.
    #[must_use]
    pub fn ignored(&self) -> usize {
        self.ignored
    }

    /// Returns the number of files that the cook removed from the output root,
    /// because no source of the cook wrote them.
    ///
    /// A removed file is no failure: the cook keeps the output root clean.
    #[must_use]
    pub fn removed(&self) -> usize {
        self.removed
    }

    /// Returns every path of the output root that the cook did not clean, in
    /// path order.
    ///
    /// A path that the cook did not clean is a failure, because the output root
    /// still holds a file that no source of the cook wrote.
    #[must_use]
    pub fn sweep_failures(&self) -> &[FailedSweep] {
        &self.sweep_failures
    }

    /// Returns every source that the cook attempted and did not turn into an
    /// asset file, with the reason, in path order.
    ///
    /// A failure is not an ignored source: the cook attempted the source and an
    /// error stopped it.
    #[must_use]
    pub fn failures(&self) -> &[FailedSource] {
        &self.failures
    }

    /// Returns the number of sources that the cook attempted and did not turn
    /// into an asset file, which is the length of [CookReport::failures].
    #[must_use]
    pub fn failed(&self) -> usize {
        self.failures.len()
    }

    /// Returns the number of payload bytes that the cook stored more than once.
    ///
    /// A source that cooks no asset file of its own is embedded in every file
    /// that references it, so its payload is stored once per referencing file.
    /// The count is the serialized length of the payload, and a payload that
    /// several files store counts once for each file after the first.
    #[must_use]
    pub fn duplicated_bytes(&self) -> u64 {
        self.duplicated
    }
}

/// One source that the cook attempted and did not turn into an asset file.
#[derive(Debug)]
pub struct FailedSource {
    source: VfsPath,
    error: Arc<CookError>,
}

impl FailedSource {
    /// Returns the source file that did not cook.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        &self.source
    }

    /// Returns the reason the source did not cook.
    ///
    /// Every error of one source names the Content Config that selected its
    /// processor, so a reader learns which file to edit.
    #[must_use]
    pub fn error(&self) -> &CookError {
        &self.error
    }
}

/// One path of the output root that the sweep of the cook did not clean.
#[derive(Debug)]
pub struct FailedSweep {
    path: VfsPath,
    error: Arc<CookError>,
}

impl FailedSweep {
    /// Returns the file that does not remove, or the directory that the sweep
    /// cannot read or that holds an entry whose name a Virtual Path cannot hold.
    /// In the second case the error names the entry, because no Virtual Path
    /// names it and the sweep can only report it.
    #[must_use]
    pub fn path(&self) -> &VfsPath {
        &self.path
    }

    /// Returns the reason the sweep did not clean the path.
    #[must_use]
    pub fn error(&self) -> &CookError {
        &self.error
    }
}

/// A cook that did not finish, with what it did before it stopped.
#[derive(Debug)]
pub struct CookFailure {
    error: Arc<CookError>,
    report: CookReport,
}

impl CookFailure {
    /// Returns the first failure of the cook, in the order that the cook walks
    /// the tree.
    #[must_use]
    pub fn error(&self) -> &CookError {
        &self.error
    }

    /// Returns what the cook did before it stopped.
    #[must_use]
    pub fn report(&self) -> &CookReport {
        &self.report
    }
}

impl fmt::Display for CookFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.error)
    }
}

impl std::error::Error for CookFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.error.as_ref())
    }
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
    /// A file of the output root that this cook did not write does not remove.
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
    /// How many files the sweep removed.
    removed: usize,
    /// Every path that the sweep did not clean.
    failures: Vec<FailedSweep>,
}

impl Sweep {
    /// Removes `path`, which no source of the cook wrote.
    ///
    /// A file that the VFS does not hold is nothing to remove.
    fn remove(&mut self, vfs: &Vfs, path: &VfsPath) {
        match vfs.remove(path) {
            Ok(()) => self.removed += 1,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => self.fail(
                path,
                CookError::Remove {
                    path: path.clone(),
                    error,
                },
            ),
        }
    }

    /// Records that the sweep did not clean `path`.
    fn fail(&mut self, path: &VfsPath, error: CookError) {
        self.failures.push(FailedSweep {
            path: path.clone(),
            error: Arc::new(error),
        });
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
