//! The build phase: the fan-out over the Bundles of a plan, the parts that each
//! Bundle packs, and the drain of the requests that its processors make.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use assets::AssetId;
use assets::file::{BundleLayout, LayoutError, Part};
use async_pool::{Executor, Task};
use vfs::{Vfs, VfsPath};

use crate::{
    bundle::RootAsset,
    dependency::{DependencyContext, Member, source_id},
    processor::{
        ContentProcessor, ImageSettings, ModelSettings, Pack, PartError, ProcessorRegistry,
    },
};

use super::{
    CookError,
    plan::{Bundle, Plan},
};

/// The build phase: cooks every Bundle of a [Plan].
///
/// The value holds no config root, so the build phase takes its bundles from the
/// [Plan] alone and cannot reach the walk over the config tree.
pub(super) struct Build {
    pub(super) vfs: Arc<Vfs>,
    pub(super) registry: Arc<ProcessorRegistry>,
    pub(super) executor: Arc<Executor>,
}

impl Build {
    /// Runs one Task per Bundle of `plan` and returns every bundle that failed,
    /// with the path of the file that it keeps.
    ///
    /// A bundle that fails keeps the file that the last cook wrote for it,
    /// because the cook writes a file only once its whole payload table holds.
    pub(super) fn cook(&self, plan: Plan) -> Vec<(VfsPath, CookError)> {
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
                failures.push((path, error));
            }
        }

        failures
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
        let layout = self.parts(&bundle).await?;
        let bytes = layout.write();
        self.vfs
            .save(&bundle.output, &bytes)
            .map_err(|error| CookError::Write {
                config: bundle.config.clone(),
                path: bundle.output.clone(),
                error,
            })
    }

    /// Returns the layout of every entry that `bundle` holds.
    ///
    /// The Root Assets go in first, and a Member whose id a Root Asset already
    /// holds is dropped, because the file holds one entry per Asset Id and the
    /// payload of that id is the same one. The parts become the layout of the
    /// file, so a name that two parts carry is refused here and the writer
    /// never meets one.
    ///
    /// # Panics
    ///
    /// Panics when two parts answer one request, and when a request that the
    /// cook drained produced no part, because a ref of the file would then name
    /// no entry.
    async fn parts(&self, bundle: &Bundle) -> Result<BundleLayout, CookError> {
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

        // An Asset Id is claimed once, and the claim decides which work packs it:
        // a Root Asset claims the id that it answers, and a Task claims the id
        // that it packs before it starts. A Task records into the request map of
        // this Bundle while the cook drains that map, so one id can leave the map
        // twice unless the claim refuses the second take. The claim also refuses a
        // request that a Root Asset answers, so that id packs once.
        //
        // Every request of this Bundle lands in the one map of this Bundle, at
        // any depth, so the cook drains that map until no request remains. A
        // Member packs in its own Task, and the requests that it makes join the
        // map for the next round.
        let mut claimed: BTreeSet<AssetId> = parts.keys().copied().collect();
        let mut members: BTreeMap<AssetId, Part> = BTreeMap::new();
        loop {
            let mut tasks = Vec::new();
            while let Some((id, member)) = anchor.next_request() {
                if !claimed.insert(id) {
                    continue;
                }
                let request = member.context(&anchor);
                let file = self.clone();
                let config = bundle.config.clone();
                tasks.push((
                    id,
                    self.executor
                        .spawn(async move { file.member(request, member, config).await }),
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
            claimed.len() - parts.len(),
            "every request that the cook drained produced one part"
        );

        for (id, part) in members {
            parts.entry(id).or_insert(part);
        }

        layout(&bundle.config, parts)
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
    async fn member(
        self,
        mut dependencies: DependencyContext,
        member: Member,
        config: VfsPath,
    ) -> Result<Part, CookError> {
        match member {
            Member::Model {
                name,
                content,
                processor,
            } => {
                let source = content.source().clone();
                let asset = processor
                    .process(content, &mut dependencies)
                    .map_err(|error| CookError::Request {
                        source: source.clone(),
                        config: config.clone(),
                        name: name.clone(),
                        processor: ModelSettings::NAME,
                        error: Box::new(error),
                    })?;
                Part::named(&name, &asset).map_err(|error| CookError::Pack {
                    source,
                    config,
                    error,
                })
            }
            Member::Decoded {
                name,
                processor,
                content,
            } => {
                let source = dependencies.source().clone();
                let asset = processor
                    .process(Arc::new(content), &mut dependencies)
                    .map_err(|error| CookError::Request {
                        source: source.clone(),
                        config: config.clone(),
                        name,
                        processor: ImageSettings::NAME,
                        error: Box::new(error),
                    })?;
                Part::new(&asset).map_err(|error| CookError::Pack {
                    source,
                    config,
                    error,
                })
            }
            Member::Source {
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
}

/// Returns the layout of the parts of the bundle that `config` declares.
///
/// The parts arrive in a map keyed by Asset Id, so the layout meets one part
/// per id.
///
/// # Errors
///
/// Returns [CookError::Name] when two parts carry one name,
/// [CookError::NameText] when a name holds a character that is not ASCII, and
/// [CookError::NameLength] when a name holds more characters than a Bundle
/// records.
///
/// # Panics
///
/// Panics when two parts carry one Asset Id. The cook cannot give this function
/// one: the map of parts holds one part per id, [Plan] refuses a bundle that
/// declares two Root Assets of one Asset Id, and a Member whose Asset Id a Root
/// Asset already holds is dropped, so two parts of one id meet nowhere.
fn layout(config: &VfsPath, parts: BTreeMap<AssetId, Part>) -> Result<BundleLayout, CookError> {
    BundleLayout::new(parts).map_err(|error| match error {
        LayoutError::Name {
            name,
            first,
            second,
        } => CookError::Name {
            config: config.clone(),
            name,
            first,
            second,
        },
        LayoutError::AssetId { id } => {
            unreachable!("the map of parts holds one part per asset id, and {id} arrives twice")
        }
        LayoutError::NameText { name } => CookError::NameText {
            config: config.clone(),
            name,
        },
        LayoutError::NameLength { len, limit } => CookError::NameLength {
            config: config.clone(),
            len,
            limit,
        },
    })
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
        PartError::Pack(error) => CookError::Pack {
            source: source.clone(),
            config: config.clone(),
            error,
        },
    }
}
