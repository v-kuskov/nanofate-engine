// SPDX-License-Identifier: GPL-3.0-or-later

//! The build phase: the fan-out over the Bundles of a plan, and the parts that
//! each Bundle packs wave by wave.

use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    sync::Arc,
};

use assets::debug::DebugBundleLayout;
use assets::file::{BundleLayout, LayoutError, Part};
use assets::{Asset, AssetId};
use async_pool::{Executor, Task};
use vfs::{Vfs, VfsPath};

use crate::{
    AssetProcessingError,
    bundle::RootAsset,
    dependency::{DependencyContext, Member},
    processor::{ContentProcessor, ImageSettings, ModelSettings, Outcome, ProcessorRegistry},
    requests::Requests,
};

use super::{
    CookError, CookMode,
    path::child,
    plan::{Bundle, Plan},
    record::{Hashes, Header, Record},
    report::{BundleFinished, CookReport, MemberFailed, MemberOutcome, MemberSettled},
    task::{Baked, CookTask, Describe, TaskContext},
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
    /// Runs one Task per Bundle of `plan` and returns the Members that each
    /// Debug Bundle still holds a row for, and every bundle that failed with the
    /// path of the form that it keeps.
    ///
    /// A bundle that fails keeps the file that the last cook wrote for it,
    /// because the cook writes a file only once its whole payload table holds.
    pub(super) fn cook(&self, plan: Plan) -> Built {
        let file = BundleCook {
            vfs: Arc::clone(&self.vfs),
            registry: Arc::clone(&self.registry),
            executor: Arc::clone(&self.executor),
            mode: self.mode,
            report: Arc::clone(&self.report),
            record: None,
            hashes: Arc::new(Hashes::new()),
        };

        let outcomes = self.executor.block_on(async {
            let tasks: Vec<(VfsPath, Task<BundleOutcome>)> = plan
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

        let mut built = Built::default();
        for (path, outcome) in outcomes {
            match outcome {
                Ok(Some(current)) => {
                    built.rows.insert(path, current);
                }
                Ok(None) => {}
                Err(error) => {
                    log::warn!("the cook keeps {path}, because its bundle did not cook");
                    built.failures.push((path, error));
                }
            }
        }

        built
    }
}

/// What the Task of one Bundle gives back: the Asset Ids that its Debug Bundle
/// still holds a row for, and the failure of its Bundle.
type BundleOutcome = Result<Option<BTreeSet<AssetId>>, CookError>;

/// What the build phase leaves to the sweep: the Members that each Debug Bundle
/// still holds a row for, and the bundles that failed.
#[derive(Default)]
pub(super) struct Built {
    /// The Asset Ids that still hold a row, by Debug Bundle, for every Debug
    /// Bundle whose record removed a row.
    pub(super) rows: BTreeMap<VfsPath, BTreeSet<AssetId>>,
    /// Every bundle that did not cook, with the path of the form that it keeps.
    pub(super) failures: Vec<(VfsPath, CookError)>,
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
    record: Option<Arc<Record>>,
    hashes: Arc<Hashes>,
}

impl BundleCook {
    /// Packs every part of `bundle` and writes the form that the Cook Mode
    /// selects.
    ///
    /// The report hears of a Bundle that starts at once, and of a Bundle that
    /// finishes only once its file holds, so a Bundle that fails reports its
    /// start and no finish.
    ///
    /// Returns the Asset Ids that the Debug Bundle still holds a row for, and
    /// `None` when the cook removed no row of it.
    async fn cook(self, bundle: Bundle) -> Result<Option<BTreeSet<AssetId>>, CookError> {
        let output = bundle.form(self.mode);
        self.report.bundle_started(output);

        if self.mode == CookMode::Release {
            warn_debug_beside(&self.vfs, &bundle);
        }
        let record = self.open_record(&bundle);
        let file = BundleCook {
            record: record.clone(),
            ..self
        };
        if let Some(record) = &record {
            record.mark_dirty();
        }

        let settled = file.members(&bundle).await?;
        let packed = settled.parts.len();
        let current = settled.current.len();
        let reached = match file.mode {
            CookMode::Release => None,
            CookMode::Debug => file
                .record
                .as_ref()
                .and_then(|record| record.reached(&root_ids(&bundle))),
        };
        match file.mode {
            CookMode::Release => file.write_bundle(&bundle, settled.parts)?,
            CookMode::Debug => file.write_debug_bundle(&bundle, settled, reached.as_ref())?,
        }
        let mut rows = None;
        if let Some(record) = &record {
            record.commit();
            if let Some(reached) = &reached {
                rows = record.retain(reached);
            }
        }

        file.report.bundle_finished(BundleFinished {
            output,
            packed,
            current,
        });
        Ok(rows)
    }

    /// Returns the Bundle Record of `bundle`, which a Debug cook reads and writes.
    ///
    /// A Release cook keeps no record, and a Debug cook whose Output Tree holds no
    /// physical directory keeps none either, so it packs every Member.
    fn open_record(&self, bundle: &Bundle) -> Option<Arc<Record>> {
        match self.mode {
            CookMode::Release => None,
            CookMode::Debug => Record::open(&self.vfs, &bundle.debug, Header::of(self.mode))
                .map(|record| record.with_hashes(Arc::clone(&self.hashes))),
        }
        .map(Arc::new)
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

    /// Writes the Debug Bundle of `bundle`, which holds the parts that the cook
    /// packed and keeps every Member that it did not.
    ///
    /// A Debug Bundle is a directory of one Debug Mode Asset per Member and the
    /// Name Index, so the cook writes each file that the layout of the bundle
    /// names and writes no Bundle file. A Member that the cook kept, and a Member
    /// that failed, hold no part, so the Name Index reaches them by the name that
    /// the Bundle Record holds for them.
    fn write_debug_bundle(
        &self,
        bundle: &Bundle,
        settled: Settled,
        reached: Option<&BTreeSet<AssetId>>,
    ) -> Result<(), CookError> {
        let names = self.names(bundle, &settled, reached);
        let layout = DebugBundleLayout::with_names(settled.parts, names)
            .map_err(|error| layout_error(&bundle.config, error))?;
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

    /// Returns the name that the Name Index gives every Member whose bytes this
    /// cook did not write.
    ///
    /// The writer sets the name of every Root Asset from the plan, whether or not
    /// its Member packed, so a renamed root costs no pack and a root that failed
    /// still answers its name. Every other Member that `reached` holds takes the
    /// name that the Bundle Record holds for it, so a name stays as long as its
    /// Member does: a Member under a kept Member keeps the name that it was
    /// written with, and a Member that no root reaches any more takes no name at
    /// all. A Member that the cook packed carries its own name, so the layout
    /// takes that one.
    fn names(
        &self,
        bundle: &Bundle,
        settled: &Settled,
        reached: Option<&BTreeSet<AssetId>>,
    ) -> Vec<(String, AssetId)> {
        let mut names = Vec::new();
        let mut plan_roots = BTreeSet::new();
        for root in &bundle.roots {
            let id = root.id();
            plan_roots.insert(id);
            if !settled.parts.contains_key(&id) {
                names.push((root.name().to_owned(), id));
            }
        }

        let (Some(record), Some(reached)) = (&self.record, reached) else {
            return names;
        };
        let mut unnamed: BTreeSet<AssetId> =
            settled.failed.difference(&plan_roots).copied().collect();
        unnamed.extend(reached.difference(&plan_roots).copied());
        unnamed.retain(|id| !settled.parts.contains_key(id));
        names.extend(record.names(&unnamed));
        names
    }

    /// Returns the part of every entry that `bundle` holds, by Asset Id, and the
    /// Asset Ids of the Members that the cook kept and that failed.
    ///
    /// The Members are a map keyed by Asset Id, and the cook packs them wave by
    /// wave. The Root Assets are the first wave. The cook opens one Scope per wave
    /// and spawns one Task per Member of it into that Scope, so the Scope returns
    /// only once every Task of the wave has settled. What a Task asked for is the
    /// next wave, deduplicated against every Asset Id that the cook has queued, so
    /// one Asset Id packs once and a mutual reference terminates.
    ///
    /// Every side effect of a wave applies after its Scope returns, one Member at a
    /// time, in the order that the wave spawned. The Cook Report and the Bundle
    /// Record therefore hear the Members in the order that a cook that packed them
    /// one after another gave them.
    ///
    /// The request set of the Bundle then holds one part per Asset Id, so a Member
    /// whose id a Root Asset answers packs nothing, and the form holds one entry
    /// per Asset Id. The parts become the layout of that form, so a name that two
    /// parts carry is refused there and the writer never meets one.
    ///
    /// After each wave the cook takes every Member that the wave asked for out of
    /// the request set. A request for a source file becomes a Task of the next
    /// wave, so it imports in the wave after the one that asked for it. A Model and
    /// a decoded image hold their content already, so the cook packs them at once
    /// and keeps the order that the set hands them out in. A Member that the cook
    /// packs there can ask for more Members, and those join the same pull.
    ///
    /// A Member that fails fails its Bundle, unless the Cook Mode keeps it, and
    /// then the cook packs every other Member of the Bundle as well.
    ///
    /// # Panics
    ///
    /// Panics when a Task panicked. The cook catches the payload of that panic in
    /// the Task of the wave, so the rest of the wave settles and reports, and it
    /// raises the payload once the wave has settled. Panics also when two parts
    /// answer one Asset Id, which is a defect of the request set.
    async fn members(&self, bundle: &Bundle) -> Result<Settled, CookError> {
        let mut anchor = bundle
            .roots
            .first()
            .map(|root| {
                DependencyContext::new(root.source().clone(), root.id()).with_mode(self.mode)
            })
            .expect("a Bundle Config declares at least one Root Asset");
        if let Some(record) = &self.record {
            anchor = anchor.with_record(Arc::clone(record));
        }
        let requests = anchor.requests();
        let output = bundle.form(self.mode);

        let mut wave: Wave = bundle
            .roots
            .iter()
            .map(|root| (root.id(), root.task()))
            .collect();
        // Every Asset Id of the wave is queued before any Task of it runs, so a Task
        // that asks for its own Asset Id, or for one that another Task of the same
        // wave answers, packs once.
        let mut known: BTreeSet<AssetId> = wave.keys().copied().collect();
        // The Asset Ids that the pull took out of the request set. The set counts
        // such a Member as in flight, so the wave that packs it ends that flight.
        let mut pulled: BTreeSet<AssetId> = BTreeSet::new();

        while !wave.is_empty() {
            // A Task owns the Member that it packs, so the wave gives every Task to
            // its own async block and keeps none.
            let members: Vec<WaveMember> = wave
                .into_iter()
                .map(|(id, task)| (id, task.describe().name.map(String::from), task))
                .collect();

            let results = self.executor.scope(|scope| {
                for (id, name, task) in members {
                    let dependencies = anchor.for_member(id, task.describe().source.clone());
                    let vfs = &self.vfs;
                    let registry = &self.registry;
                    scope.spawn(async move {
                        let mut context = TaskContext::new(dependencies, vfs, registry);
                        // A Task that panics would make the Scope cancel every
                        // other Task of the wave. The payload leaves the wave here
                        // instead, so the rest of the wave settles and reports
                        // before the cook raises it and fails the Bundle.
                        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            task.bake(&mut context)
                        }));
                        (id, name, result, context)
                    });
                }
            });

            let mut next: Wave = Wave::new();
            let mut panicked = None;
            for (id, name, result, mut context) in results {
                // A Member that the pull took out of the request set is in flight,
                // so the wave that settles it ends that flight as well.
                let pulled = pulled.remove(&id);
                match result {
                    Ok(Ok(baked)) => {
                        let outcome = match baked {
                            Baked::Packed(part) => Outcome::Packed(part),
                            Baked::Current => Outcome::Kept,
                        };
                        let settled =
                            self.settled(id, &outcome, context.dependencies(), name.as_deref());
                        self.report.member_settled(MemberSettled {
                            id,
                            source: context.dependencies().source(),
                            outcome: settled,
                        });
                        match outcome {
                            Outcome::Packed(part) if pulled => requests.settle(id, Ok(Ok(part))),
                            Outcome::Packed(part) => requests.finish(id, part),
                            Outcome::Kept => requests.keep(id),
                        }
                    }
                    Ok(Err(error)) => {
                        self.failure(
                            id,
                            context.dependencies().source(),
                            output,
                            error,
                            &requests,
                        )?;
                    }
                    Err(payload) => {
                        panicked.get_or_insert(payload);
                    }
                }

                // A Task that asked for three Members and then failed still queues
                // those three, so one broken source costs no work that it paid for.
                for task in context.take_asked() {
                    let asked = task.describe().id;
                    if known.insert(asked) {
                        next.insert(asked, task);
                    }
                }
            }
            if let Some(payload) = panicked {
                std::panic::resume_unwind(payload);
            }

            // What the wave asked for becomes the next wave. A request for a source
            // file becomes a Task of that wave, so it imports in the wave after the
            // one that asked for it. A Model and a decoded image hold their content
            // already, so the cook packs them here, in the order that the set hands
            // them out.
            while let Some((id, member)) = pending(&requests)? {
                match member {
                    Member::Source {
                        path,
                        entry,
                        processor,
                    } => {
                        let describe = Describe {
                            id,
                            source: &path,
                            subject: path.as_str(),
                            processor: entry.name(),
                            name: None,
                        };
                        let task = processor.task(&bundle.config, describe);
                        if known.insert(id) {
                            pulled.insert(id);
                            next.insert(id, task);
                        }
                    }
                    member => {
                        let context = member.context(&anchor, id);
                        let source = context.source().clone();
                        match self.member(id, context, member, bundle.config.clone()) {
                            Ok(Outcome::Packed(part)) => requests.settle(id, Ok(Ok(part))),
                            Ok(Outcome::Kept) => requests.keep(id),
                            Err(error) => self.failure(id, &source, output, error, &requests)?,
                        }
                    }
                }
            }
            wave = next;
        }

        Ok(Settled {
            parts: requests.parts(),
            current: requests.kept(),
            failed: requests.failed(),
        })
    }

    /// Records what the cook settled the Member of `id` as, and returns the outcome
    /// that the report gives.
    ///
    /// A Debug cook writes the row of every Member that it packed, with the Source
    /// Hash of every file that it was packed from, and the name of every Member
    /// that it kept, so the Bundle Record and the Name Index follow from the same
    /// decision.
    fn settled(
        &self,
        id: AssetId,
        outcome: &Outcome,
        dependencies: &DependencyContext,
        name: Option<&str>,
    ) -> MemberOutcome {
        match outcome {
            Outcome::Packed(part) => {
                if let Some(record) = &self.record {
                    let reads = dependencies.reads();
                    record.packed(id, part, reads.paths().iter());
                }
                MemberOutcome::Packed
            }
            Outcome::Kept => {
                if let Some(record) = &self.record {
                    record.kept(id, name);
                }
                MemberOutcome::Current
            }
        }
    }

    /// Reports that the Member of `id` did not pack, and keeps what the last cook
    /// of this Cook Mode left for it, when the Cook Mode keeps a Member that
    /// fails.
    ///
    /// A Debug cook keeps the file and the row of a Member that fails, so one
    /// broken source does not stop the Bundle that holds it. A Release cook writes
    /// one file for the whole Bundle, so a Member that fails fails its Bundle, and
    /// this method returns the failure to the caller that reports it.
    fn failure(
        &self,
        id: AssetId,
        source: &VfsPath,
        bundle: &VfsPath,
        error: CookError,
        requests: &Requests,
    ) -> Result<(), CookError> {
        if self.mode == CookMode::Release {
            return Err(error);
        }

        log::warn!("the cook keeps the Member {id} of {bundle}, because {error}");
        self.report.member_failed(MemberFailed {
            id,
            source,
            bundle,
            error: &error,
        });
        requests.fail(id);
        Ok(())
    }

    /// Packs one request of held content that a processor of this bundle made
    /// into the part that holds it.
    ///
    /// `config` is the Bundle Config that declares the bundle, which names the
    /// file that asked when a request fails.
    ///
    /// The drain runs this method inside the Task of the request, so the method
    /// holds no await and the Task settles the request as soon as it returns. It
    /// reports the Member once it settles, so the report hears of no Member that
    /// did not settle.
    ///
    /// A Model and an image that a processor decoded hold their content already,
    /// so the keep-or-pack decision comes here. A request for a source file
    /// imports in a Task of the next wave instead, and reaches this method not at
    /// all.
    fn member(
        &self,
        id: AssetId,
        mut dependencies: DependencyContext,
        member: Member,
        config: VfsPath,
    ) -> Result<Outcome, CookError> {
        let outcome = match member {
            Member::Model {
                name,
                content,
                processor,
                reads,
            } => {
                dependencies.reads().extend(&reads);
                let source = content.source().clone();
                self.held(
                    &mut dependencies,
                    &config,
                    Requested {
                        source,
                        name: &name,
                        processor: ModelSettings::NAME,
                    },
                    Some(&name),
                    |dependencies| processor.process(content, dependencies),
                )?
            }
            Member::Decoded {
                name,
                processor,
                content,
            } => {
                let source = dependencies.source().clone();
                self.held(
                    &mut dependencies,
                    &config,
                    Requested {
                        source,
                        name: &name,
                        processor: ImageSettings::NAME,
                    },
                    None,
                    |dependencies| processor.process(Arc::new(content), dependencies),
                )?
            }
            Member::Source { .. } => {
                unreachable!("a request for a source file becomes a Task of the next wave")
            }
        };

        let settled = self.settled(id, &outcome, &dependencies, None);
        self.report.member_settled(MemberSettled {
            id,
            source: dependencies.source(),
            outcome: settled,
        });
        Ok(outcome)
    }

    /// Packs the asset that a processor of held content produces, unless the cook
    /// keeps the Member.
    ///
    /// `requested` names the failure of a processor that does not produce its
    /// asset, and `name` is the name that the part carries: a Member that a
    /// processor names carries one, and a Member that it does not name carries
    /// none.
    fn held<A: Asset>(
        &self,
        dependencies: &mut DependencyContext,
        config: &VfsPath,
        requested: Requested<'_>,
        name: Option<&str>,
        process: impl FnOnce(&mut DependencyContext) -> Result<A, AssetProcessingError>,
    ) -> Result<Outcome, CookError> {
        if dependencies.keeps() {
            return Ok(Outcome::Kept);
        }

        let asset = process(dependencies).map_err(|error| CookError::Request {
            source: requested.source.clone(),
            config: config.clone(),
            name: requested.name.to_owned(),
            processor: requested.processor,
            error: Box::new(error),
        })?;
        let part = dependencies
            .mode()
            .part(&asset)
            .map_err(|error| CookError::Pack {
                source: requested.source,
                config: config.clone(),
                error,
            })?;

        Ok(Outcome::Packed(match name {
            Some(name) => part.with_name(name),
            None => part,
        }))
    }
}

/// The facts that name a request of held content when its processor fails.
struct Requested<'a> {
    /// The source file that requested the asset.
    source: VfsPath,
    /// The name of the asset that the processor requested: the name of the image
    /// inside the source file, or the name of the Model.
    name: &'a str,
    /// The name that a Bundle Config selects the processor by.
    processor: &'static str,
}

/// Returns the Asset Id of every Root Asset of `bundle`.
fn root_ids(bundle: &Bundle) -> BTreeSet<AssetId> {
    bundle.roots.iter().map(RootAsset::id).collect()
}

/// One wave of a cook: the Tasks of one Bundle, keyed by the Asset Id that each
/// Task answers.
type Wave = BTreeMap<AssetId, Box<dyn CookTask>>;

/// One Member of a wave: the Asset Id that it answers, the name that its Part
/// carries, and the Task that cooks it.
type WaveMember = (AssetId, Option<String>, Box<dyn CookTask>);

/// Returns the next Member that no Task packs yet, and `None` when no Member is
/// pending.
///
/// The set counts a Member that this call returns as in flight, and the Task that
/// the next wave gives it ends that flight. The cook therefore takes the Members
/// that are pending now, and it waits for no Task of a wave that has not started.
fn pending(requests: &Requests) -> Result<Option<(AssetId, Member)>, CookError> {
    let mut next = std::pin::pin!(requests.next());
    match next
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(result) => result,
        std::task::Poll::Pending => Ok(None),
    }
}

/// What a cook settled the Members of one Bundle as: the parts that answer the
/// Asset Ids that it packed, and the Asset Ids that it kept and that failed.
struct Settled {
    /// The parts that the cook packed, by Asset Id.
    parts: BTreeMap<AssetId, Part>,
    /// The Asset Ids of the Members that the cook left as the last cook of its
    /// Cook Mode left them, because its Bundle Record holds them as current.
    current: BTreeSet<AssetId>,
    /// The Asset Ids of the Members that failed to pack, and that the cook left as
    /// the last cook of its Cook Mode left them.
    ///
    /// A Release cook writes one file for the whole Bundle, so a Member that fails
    /// fails its Bundle and the set is empty.
    failed: BTreeSet<AssetId>,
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
