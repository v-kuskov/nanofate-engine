//! The build phase: the fan-out over the Bundles of a plan, the parts that each
//! Bundle packs, and the drain of the requests that its processors make.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use assets::AssetId;
use assets::file::{Part, write_asset_file};
use async_pool::{Executor, Task};
use vfs::{Vfs, VfsPath};

use crate::{
    bundle::RootAsset,
    dependency::{DependencyContext, Member, source_id},
    processor::{ContentProcessor, Pack, PartError, ProcessorRegistry},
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
            while let Some((id, member)) = anchor.next_request() {
                let request = member.context(&anchor);
                let file = self.clone();
                let config = bundle.config.clone();
                drained.insert(id);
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
                    .map_err(|error| CookError::Model {
                        source,
                        config,
                        name: name.clone(),
                        error: Box::new(error),
                    })?;
                Ok(Part::named(&name, &asset))
            }
            Member::Decoded {
                name,
                processor,
                content,
            } => {
                let source = dependencies.source().clone();
                let asset = processor
                    .process(Arc::new(content), &mut dependencies)
                    .map_err(|error| CookError::Image {
                        source,
                        config,
                        name,
                        error: Box::new(error),
                    })?;
                Ok(Part::new(&asset))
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
/// The payload table ascends by Asset Id, so no entry holds a position of its
/// own and the bytes follow from the set of assets that the bundle holds and not
/// from the order in which the cook packed them.
fn write_bundle(parts: BTreeMap<AssetId, Part>) -> Vec<u8> {
    let parts: Vec<(AssetId, Part)> = parts.into_iter().collect();
    write_asset_file(&parts)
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
