// SPDX-License-Identifier: GPL-3.0-or-later

//! The build phase: the fan-out over the Bundles of a plan, the parts that each
//! Bundle packs, and the drain of the requests that its processors make.

use std::{collections::BTreeMap, sync::Arc};

use assets::AssetId;
use assets::debug::DebugBundleLayout;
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
    CookError, CookMode,
    path::child,
    plan::{Bundle, Plan},
    report::{BundleFinished, CookReport, MemberOutcome, MemberSettled},
};

/// The build phase: cooks every Bundle of a [Plan].
///
/// The value holds no config root, so the build phase takes its bundles from the
/// [Plan] alone and cannot reach the walk over the config tree.
pub(super) struct Build {
    pub(super) vfs: Arc<Vfs>,
    pub(super) registry: Arc<ProcessorRegistry>,
    pub(super) executor: Arc<Executor>,
    pub(super) mode: CookMode,
    pub(super) report: Arc<dyn CookReport>,
}

impl Build {
    /// Runs one Task per Bundle of `plan` and returns every bundle that failed,
    /// with the path of the form that it keeps.
    ///
    /// A bundle that fails keeps the file that the last cook wrote for it,
    /// because the cook writes a file only once its whole payload table holds.
    pub(super) fn cook(&self, plan: Plan) -> Vec<(VfsPath, CookError)> {
        let file = BundleCook {
            vfs: Arc::clone(&self.vfs),
            registry: Arc::clone(&self.registry),
            executor: Arc::clone(&self.executor),
            mode: self.mode,
            report: Arc::clone(&self.report),
        };

        let outcomes = self.executor.block_on(async {
            let tasks: Vec<(VfsPath, Task<Result<(), CookError>>)> = plan
                .bundles
                .into_iter()
                .map(|bundle| {
                    let path = bundle.form(self.mode).clone();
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
    mode: CookMode,
    report: Arc<dyn CookReport>,
}

impl BundleCook {
    /// Packs every part of `bundle` and writes the form that the Cook Mode
    /// selects.
    ///
    /// The report hears of a Bundle that starts at once, and of a Bundle that
    /// finishes only once its file holds, so a Bundle that fails reports its
    /// start and no finish.
    async fn cook(self, bundle: Bundle) -> Result<(), CookError> {
        let output = bundle.form(self.mode);
        self.report.bundle_started(output);
        if self.mode == CookMode::Release {
            warn_debug_beside(&self.vfs, &bundle);
        }
        let (parts, packed) = self.parts(&bundle).await?;
        match self.mode {
            CookMode::Release => self.write_bundle(&bundle, parts)?,
            CookMode::Debug => self.write_debug_bundle(&bundle, parts)?,
        }
        self.report.bundle_finished(BundleFinished {
            output,
            packed,
            kept: 0,
        });
        Ok(())
    }

    /// Writes the Bundle file of `bundle`, which holds `parts`.
    fn write_bundle(
        &self,
        bundle: &Bundle,
        parts: BTreeMap<AssetId, Part>,
    ) -> Result<(), CookError> {
        let layout = layout(&bundle.config, parts)?;
        let bytes = layout.write();
        self.vfs
            .save(&bundle.output, &bytes)
            .map_err(|error| CookError::Write {
                config: bundle.config.clone(),
                path: bundle.output.clone(),
                error,
            })
    }

    /// Writes the Debug Bundle of `bundle`, which holds `parts`.
    ///
    /// A Debug Bundle is a directory of one Debug Mode Asset per Member and the
    /// Name Index, so the cook writes each file that the layout of the bundle
    /// names and writes no Bundle file.
    fn write_debug_bundle(
        &self,
        bundle: &Bundle,
        parts: BTreeMap<AssetId, Part>,
    ) -> Result<(), CookError> {
        let layout =
            DebugBundleLayout::new(parts).map_err(|error| layout_error(&bundle.config, error))?;
        for (name, bytes) in layout.files() {
            let path = child(&bundle.debug, &name)?;
            self.vfs
                .save(&path, &bytes)
                .map_err(|error| CookError::Write {
                    config: bundle.config.clone(),
                    path,
                    error,
                })?;
        }
        Ok(())
    }

    /// Returns the part of every entry that `bundle` holds, by Asset Id, and the
    /// number of Members that it packed.
    ///
    /// The Root Assets go in first. The request set of the Bundle then holds one
    /// part per Asset Id, so a Member whose id a Root Asset answers packs
    /// nothing, and the form holds one entry per Asset Id. The parts become the
    /// layout of that form, so a name that two parts carry is refused there and
    /// the writer never meets one.
    ///
    /// The drain gives every request to a Task. It takes the next request at
    /// once, so no Task waits for another Task. The set counts the requests that
    /// a Task packs, and the drain stops when that count is zero and no request
    /// is pending.
    ///
    /// # Panics
    ///
    /// Panics when a Task panicked. The set keeps the payload of that panic, and
    /// the drain raises it again when it stops. Panics also when two parts answer
    /// one Asset Id, which is a defect of the request set.
    async fn parts(&self, bundle: &Bundle) -> Result<(BTreeMap<AssetId, Part>, usize), CookError> {
        let anchor = bundle
            .roots
            .first()
            .map(|root| DependencyContext::new(root.source().clone()).with_mode(self.mode))
            .expect("a Bundle Config declares at least one Root Asset");
        let requests = anchor.requests();

        for root in &bundle.roots {
            let mut dependencies = anchor.for_source(root.source().clone());
            let part = self.root(root, &bundle.config, &mut dependencies)?;
            let id = source_id(root.source(), root.settings());
            self.report.member_settled(MemberSettled {
                id,
                source: root.source(),
                outcome: MemberOutcome::Packed,
            });
            requests.finish(id, part);
        }

        // Every request of this Bundle lands in the one request set of this
        // Bundle, at any depth, so the cook drains that set until no request
        // remains. The set claims the id of a request as the processor records
        // it, so a Task that packs an id keeps a second request of that id out,
        // and one Asset Id packs once. A Member packs in its own Task, and the
        // request that it makes joins the set, which wakes the drain even when
        // the set looked empty.
        while let Some((id, member)) = requests.next().await? {
            let request = member.context(&anchor);
            let file = self.clone();
            let config = bundle.config.clone();
            let requests = Arc::clone(&requests);
            self.executor
                .spawn(async move {
                    // A Task that panics must still end its flight, or the drain
                    // waits for it forever. The set keeps the payload, and the
                    // drain raises it again.
                    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        file.member(id, request, member, config)
                    }));
                    requests.settle(id, outcome);
                })
                .detach();
        }

        let parts = requests.parts();
        let packed = parts.len();
        Ok((parts, packed))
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
    ///
    /// The drain runs this method inside the Task of the request, so the method
    /// holds no await and the Task settles the request as soon as it returns. It
    /// reports the Member as packed once its part holds, so the report hears of
    /// no Member that did not pack.
    fn member(
        self,
        id: AssetId,
        mut dependencies: DependencyContext,
        member: Member,
        config: VfsPath,
    ) -> Result<Part, CookError> {
        let part = match member {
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
                dependencies
                    .mode()
                    .part(&asset)
                    .map(|part| part.with_name(&name))
                    .map_err(|error| CookError::Pack {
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
                dependencies
                    .mode()
                    .part(&asset)
                    .map_err(|error| CookError::Pack {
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
        }?;

        self.report.member_settled(MemberSettled {
            id,
            source: dependencies.source(),
            outcome: MemberOutcome::Packed,
        });
        Ok(part)
    }
}

/// Warns that the game reads the Debug Bundle of `bundle`, when one lies beside
/// the Bundle that a Release cook writes.
///
/// The reader serves a Debug Bundle in place of the Bundle of the same config,
/// and a Release cook leaves it in place, so the file that this cook writes is
/// not the file that the game reads until the author deletes the Debug Bundle.
fn warn_debug_beside(vfs: &Vfs, bundle: &Bundle) {
    if assets::debug::holds(vfs, &bundle.debug) {
        log::warn!(
            "the game reads the Debug Bundle {} and not the Bundle {}, which this cook writes; a Debug cook wrote it, so delete it to read the Bundle",
            bundle.debug,
            bundle.output
        );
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
fn layout(config: &VfsPath, parts: BTreeMap<AssetId, Part>) -> Result<BundleLayout, CookError> {
    BundleLayout::new(parts).map_err(|error| layout_error(config, error))
}

/// Returns the reason that the parts of `config` do not form the layout of its
/// Bundle, naming the config.
///
/// Both forms hold the same parts under the same rules, so a Debug cook reports
/// the failure that a Release cook reports.
///
/// # Panics
///
/// Panics when two parts carry one Asset Id. The cook cannot give this function
/// one: the request set of a Bundle holds one part per id, [Plan] refuses a
/// bundle that declares two Root Assets of one Asset Id, and a request whose
/// Asset Id a part answers never enters that set, so two parts of one id meet
/// nowhere.
fn layout_error(config: &VfsPath, error: LayoutError) -> CookError {
    match error {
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
    }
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
