// SPDX-License-Identifier: GPL-3.0-or-later

//! The build phase: the Bundles of a plan, run in one scope, and the payloads
//! that each Bundle packs wave by wave.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Instant,
};

use assets::AssetId;
use assets::debug::DebugBundleLayout;
use assets::file::{BundleLayout, CookedAssetData, LayoutError};
use rayon::scope;
use vfs::{Vfs, VfsPath};

use crate::{bundle::RootAsset, dependency::DependencyContext};

use super::{
    CookError, CookMode, CookSelection,
    outcome::{CookedBundle, FailedMember},
    path::child,
    plan::{Bundle, Plan},
    record::{Hashes, Header, Record},
    report::{BundleFinished, CookReport, MemberFailed, MemberOutcome, MemberSettled},
    task::{Baked, CookTask, TaskContext},
};

/// The build phase: cooks every Bundle of a [Plan].
///
/// The value takes its Bundles from the [Plan] alone and cannot reach the Asset
/// Script or its declarations.
pub(super) struct Build {
    pub(super) vfs: Arc<Vfs>,
    pub(super) mode: CookMode,
    pub(super) report: Arc<dyn CookReport>,
    pub(super) start: Instant,
    pub(super) script: VfsPath,
}

impl Build {
    /// Cooks every Bundle of `plan` that `selection` holds on the global rayon
    /// pool and returns what the run built: the Members that each Debug Bundle
    /// still holds a row for, every bundle that failed with the path of the
    /// Bundle Artifact that it keeps, the Bundles that the cook wrote, and the
    /// Members that failed.
    ///
    /// The selection narrows the build phase alone: the plan holds every Bundle of
    /// the project, so a Bundle that the selection does not hold keeps the file
    /// that the last cook wrote for it.
    ///
    /// The cook runs one [rayon::scope] over the Bundles that the selection holds,
    /// and each Bundle writes its outcome into the slot of its position, so the
    /// settled order, the report order and the failure order stay the order of
    /// the plan.
    ///
    /// A bundle that fails keeps the file that the last cook wrote for it,
    /// because the cook writes a file only once its whole payload table holds.
    pub(super) fn cook(&self, plan: Plan, selection: &CookSelection) -> Built {
        let file = BundleCook {
            vfs: Arc::clone(&self.vfs),
            mode: self.mode,
            report: Arc::clone(&self.report),
            start: self.start,
            script: self.script.clone(),
            record: None,
            hashes: Arc::new(Hashes::new()),
        };

        let (paths, bundles): (Vec<VfsPath>, Vec<Bundle>) = plan
            .bundles
            .into_iter()
            .filter(|bundle| selection.holds(bundle.mirror.name().as_str()))
            .map(|bundle| (bundle.form(self.mode).clone(), bundle))
            .unzip();
        let outcomes: Vec<BundleOutcome> = in_scope(bundles, |bundle| file.clone().cook(bundle));

        let mut built = Built::default();
        for (path, outcome) in paths.into_iter().zip(outcomes) {
            match outcome {
                Ok(result) => {
                    if let Some(current) = result.rows {
                        built.rows.insert(path.clone(), current);
                    }
                    built
                        .bundles
                        .push(CookedBundle::new(path, result.packed, result.current));
                    built.failed_members.extend(result.failed);
                }
                Err(error) => {
                    log::warn!("the cook keeps {path}, because its bundle did not cook");
                    built.failures.push((path, error));
                }
            }
        }

        built
    }
}

/// What the cook of one Bundle gives back: what the Bundle wrote, and the
/// failure of its Bundle.
type BundleOutcome = Result<BundleResult, CookError>;

/// What the cook of one Bundle gives back: the Asset Ids that its Debug Bundle
/// still holds a row for, the counts of its Members, and the Members that failed.
struct BundleResult {
    /// The Asset Ids that the Debug Bundle still holds a row for, and `None` when
    /// the cook removed no row of it.
    rows: Option<BTreeSet<AssetId>>,
    /// The number of Members that the cook packed.
    packed: usize,
    /// The number of Members that the cook left current.
    current: usize,
    /// The Members that failed and that the cook left in place.
    failed: Vec<FailedMember>,
}

/// What the build phase leaves to the sweep and to the answer of the cook: the
/// Members that each Debug Bundle still holds a row for, the bundles that
/// failed, the Bundles that the cook wrote, and the Members that failed.
#[derive(Default)]
pub(super) struct Built {
    /// The Asset Ids that still hold a row, by Debug Bundle, for every Debug
    /// Bundle whose record removed a row.
    pub(super) rows: BTreeMap<VfsPath, BTreeSet<AssetId>>,
    /// Every bundle that did not cook, with the path of the form that it keeps.
    pub(super) failures: Vec<(VfsPath, CookError)>,
    /// Every Bundle that the cook wrote.
    pub(super) bundles: Vec<CookedBundle>,
    /// Every Member that failed and that the cook left in place.
    pub(super) failed_members: Vec<FailedMember>,
}

/// What the cook of one Bundle needs from the cook that holds it.
///
/// The value is one bundle's whole input, so the work of one bundle stands on
/// its own and the cook turns it into a task of the global rayon pool.
#[derive(Clone)]
struct BundleCook {
    vfs: Arc<Vfs>,
    mode: CookMode,
    report: Arc<dyn CookReport>,
    start: Instant,
    script: VfsPath,
    record: Option<Arc<Record>>,
    hashes: Arc<Hashes>,
}

impl BundleCook {
    /// Packs every payload of `bundle` and writes the form that the Cook Mode
    /// selects.
    ///
    /// The report hears of a Bundle that starts at once, and of a Bundle that
    /// finishes only once its file holds, so a Bundle that fails reports its
    /// start and no finish.
    ///
    /// Returns what the Bundle wrote and the Members that it kept after they
    /// failed.
    fn cook(self, bundle: Bundle) -> Result<BundleResult, CookError> {
        let started = Instant::now();
        let output = bundle.form(self.mode);
        self.report.bundle_started(output, self.start.elapsed());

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

        let Settled {
            data,
            current: current_ids,
            failed,
            failed_members,
        } = file.members(&bundle)?;
        let packed = data.len();
        let current = current_ids.len();
        let reached = match file.mode {
            CookMode::Release => None,
            CookMode::Debug => file
                .record
                .as_ref()
                .and_then(|record| record.reached(&root_ids(&bundle))),
        };
        match file.mode {
            CookMode::Release => file.write_bundle(&bundle, data)?,
            CookMode::Debug => {
                file.write_debug_bundle(&bundle, data, &failed, reached.as_ref())?;
            }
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
            members: packed + current + failed.len(),
            at: self.start.elapsed(),
            took: started.elapsed(),
        });
        Ok(BundleResult {
            rows,
            packed,
            current,
            failed: failed_members,
        })
    }

    /// Returns the Bundle Record of `bundle`, which a Debug cook reads and writes.
    ///
    /// A Release cook keeps no record, and a Debug cook whose Output Tree holds no
    /// physical directory keeps none either, so it packs every Member.
    fn open_record(&self, bundle: &Bundle) -> Option<Arc<Record>> {
        match self.mode {
            CookMode::Release => None,
            CookMode::Debug => Record::open(
                Arc::clone(&self.vfs),
                bundle.mirror.debug(),
                Header::of(self.mode),
            )
            .map(|record| record.with_hashes(Arc::clone(&self.hashes))),
        }
        .map(Arc::new)
    }

    /// Writes the Bundle file of `bundle`, which holds `data`.
    fn write_bundle(
        &self,
        bundle: &Bundle,
        data: BTreeMap<AssetId, CookedAssetData>,
    ) -> Result<(), CookError> {
        let layout = layout(&self.script, data)?;
        let bytes = layout.write();
        self.vfs
            .save(bundle.mirror.output(), &bytes)
            .map_err(|error| CookError::Write {
                script: self.script.clone(),
                path: bundle.mirror.output().clone(),
                error,
            })
    }

    /// Writes the Debug Bundle of `bundle`, which holds the payloads that the
    /// cook packed and keeps every Member that it did not.
    ///
    /// A Debug Bundle is a directory of one Debug Mode Asset per Member and the
    /// Name Index, so the cook writes each file that the layout of the bundle
    /// names and writes no Bundle file. A Member that the cook kept, and a Member
    /// that failed, hold no payload, so the Name Index reaches them by the name
    /// that the Bundle Record holds for them.
    fn write_debug_bundle(
        &self,
        bundle: &Bundle,
        data: BTreeMap<AssetId, CookedAssetData>,
        failed: &BTreeSet<AssetId>,
        reached: Option<&BTreeSet<AssetId>>,
    ) -> Result<(), CookError> {
        let names = self.names(bundle, &data, failed, reached);
        let layout = DebugBundleLayout::with_names(data, names)
            .map_err(|error| layout_error(&self.script, error))?;
        for (name, bytes) in layout.files() {
            let path = child(bundle.mirror.debug(), &name)?;
            self.vfs
                .save(&path, &bytes)
                .map_err(|error| CookError::Write {
                    script: self.script.clone(),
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
        data: &BTreeMap<AssetId, CookedAssetData>,
        failed: &BTreeSet<AssetId>,
        reached: Option<&BTreeSet<AssetId>>,
    ) -> Vec<(String, AssetId)> {
        let mut names = Vec::new();
        let mut plan_roots = BTreeSet::new();
        for root in &bundle.roots {
            let id = root.id();
            plan_roots.insert(id);
            if !data.contains_key(&id) {
                names.push((root.name().to_owned(), id));
            }
        }

        let (Some(record), Some(reached)) = (&self.record, reached) else {
            return names;
        };
        let mut unnamed: BTreeSet<AssetId> = failed.difference(&plan_roots).copied().collect();
        unnamed.extend(reached.difference(&plan_roots).copied());
        unnamed.retain(|id| !data.contains_key(id));
        names.extend(record.names(&unnamed));
        names
    }

    /// Returns the payload of every entry that `bundle` holds, by Asset Id, and
    /// the Asset Ids of the Members that the cook kept and that failed.
    ///
    /// The Members are a map keyed by Asset Id, and the cook packs them wave by
    /// wave. The Root Assets are the first wave. The cook opens one [rayon::scope]
    /// per wave and spawns one task per Member of it into that scope, so the scope
    /// returns only once every task of the wave has settled. Each task writes its
    /// result into its own slot of a pre-sized vector, at its position in the
    /// wave, so the settled order stays the order of the wave.
    /// What a task asked for is the next wave, deduplicated against every Asset Id
    /// that the cook has queued, so one Asset Id packs once and a mutual reference
    /// terminates.
    ///
    /// Every side effect of a wave applies after its scope returns, one Member at a
    /// time, in the order of the slots. The Cook Report and the Bundle Record
    /// therefore hear the Members in the order that a cook that packed them one
    /// after another gave them.
    ///
    /// Every Asset Id of a wave enters the set of the Asset Ids that the cook has
    /// queued before any task of that wave runs, so a task that asks for its own
    /// Asset Id, or for one that another task of the same wave answers, packs once.
    ///
    /// The cook accumulates one payload per Asset Id, so a Member whose id a
    /// Root Asset answers packs nothing, and the form holds one entry per Asset
    /// Id. The payloads become the layout of that form, so a name that two
    /// payloads carry is refused there and the writer never meets one.
    ///
    /// After each wave the cook takes the Members that its tasks asked for out of
    /// their Dependency Contexts, and every one of them becomes a task of the next
    /// wave, in the order that the tasks asked for them. A request for a source
    /// file imports in the wave after the one that asked for it, and Content that
    /// a processor already holds packs in that wave too. A task of that wave can
    /// ask for more Members, and those join the same pull. A task that asked for
    /// Members and then failed still queues them, so one broken source costs no
    /// work that it paid for.
    ///
    /// A Member that fails fails its Bundle, unless the Cook Mode keeps it, and
    /// then the cook packs every other Member of the Bundle as well.
    ///
    /// # Panics
    ///
    /// Panics when a task panicked. The cook catches the payload of that panic in
    /// the task of the wave, so the rest of the wave settles and reports, and it
    /// raises the payload once the wave has settled.
    fn members(&self, bundle: &Bundle) -> Result<Settled, CookError> {
        let mut anchor = bundle
            .roots
            .first()
            .map(|root| {
                DependencyContext::new(root.source().clone(), root.id()).with_mode(self.mode)
            })
            .expect("a Bundle declares at least one Root Asset");
        if let Some(record) = &self.record {
            anchor = anchor.with_record(Arc::clone(record));
        }
        let output = bundle.form(self.mode);

        let mut wave: Wave = bundle
            .roots
            .iter()
            .map(|root| (root.id(), root.task()))
            .collect();
        let mut known: BTreeSet<AssetId> = wave.keys().copied().collect();
        let mut data: BTreeMap<AssetId, CookedAssetData> = BTreeMap::new();
        let mut current: BTreeSet<AssetId> = BTreeSet::new();
        let mut failed: BTreeSet<AssetId> = BTreeSet::new();
        let mut failed_members: Vec<FailedMember> = Vec::new();

        while !wave.is_empty() {
            let members: Vec<WaveMember> = wave
                .into_iter()
                .map(|(id, task)| (id, task.describe().name.map(String::from), task))
                .collect();

            let results: Vec<MemberResult<'_>> = in_scope(members, |(id, name, task)| {
                let dependencies = anchor.for_member(id, task.describe().source.clone());
                let member_started = Instant::now();
                let mut context = TaskContext::new(dependencies, &self.vfs, &self.script);
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    task.bake(&mut context)
                }));
                (id, name, result, context, member_started.elapsed())
            });

            let mut next: Wave = Wave::new();
            let mut panicked = None;
            for (id, name, result, mut context, took) in results {
                match result {
                    Ok(Ok(baked)) => {
                        let settled =
                            self.settled(id, &baked, context.dependencies(), name.as_deref());
                        self.report.member_settled(MemberSettled {
                            id,
                            source: context.dependencies().source(),
                            outcome: settled,
                            at: self.start.elapsed(),
                            took,
                        });
                        match baked {
                            Baked::Packed(cooked) => {
                                data.insert(id, cooked);
                            }
                            Baked::Current => {
                                current.insert(id);
                            }
                        }
                    }
                    Ok(Err(error)) => {
                        let source = context.dependencies().source();
                        if let Some(failure) = self.failure(id, source, output, error)? {
                            failed_members.push(failure);
                        }
                        failed.insert(id);
                    }
                    Err(payload) => {
                        panicked.get_or_insert(payload);
                    }
                }

                for (asked, member) in context.dependencies().take_asked() {
                    if known.insert(asked) {
                        next.insert(asked, member.task(asked, &anchor));
                    }
                }
            }
            if let Some(payload) = panicked {
                std::panic::resume_unwind(payload);
            }

            wave = next;
        }

        Ok(Settled {
            data,
            current,
            failed,
            failed_members,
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
        baked: &Baked,
        dependencies: &DependencyContext,
        name: Option<&str>,
    ) -> MemberOutcome {
        match baked {
            Baked::Packed(cooked) => {
                if let Some(record) = &self.record {
                    let reads = dependencies.reads();
                    record.packed(id, cooked, reads.paths().iter());
                }
                MemberOutcome::Packed
            }
            Baked::Current => {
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
    ///
    /// Answers `Ok` only for a Debug cook, so a caller that records the Member as
    /// one that failed reaches that line only when the cook keeps it.
    fn failure(
        &self,
        id: AssetId,
        source: &VfsPath,
        bundle: &VfsPath,
        error: CookError,
    ) -> Result<Option<FailedMember>, CookError> {
        if self.mode == CookMode::Release {
            return Err(error);
        }

        log::warn!("the cook keeps the Member {id} of {bundle}, because {error}");
        self.report.member_failed(MemberFailed {
            id,
            source,
            bundle,
            error: &error,
            at: self.start.elapsed(),
        });
        Ok(Some(FailedMember::new(
            id,
            source.clone(),
            bundle.clone(),
            error,
        )))
    }
}

/// Returns what `work` answers for every item of `items`, in the order of
/// `items`.
///
/// Each item runs in one task of a [rayon::scope], and its task writes the result
/// into the slot of the item's position in `items`, so a task that finishes early
/// waits for no other task and the results stay in the order of `items`. The scope
/// returns only after every task of it has settled.
///
/// # Panics
///
/// Panics when a task of the scope panicked, because [rayon::scope] resumes the
/// panic of a task after every task of the scope has settled.
fn in_scope<I, R, F>(items: Vec<I>, work: F) -> Vec<R>
where
    I: Send,
    R: Send,
    F: Fn(I) -> R + Sync,
{
    let mut slots: Vec<Option<R>> = items.iter().map(|_| None).collect();
    scope(|scope| {
        for (item, slot) in items.into_iter().zip(slots.iter_mut()) {
            let work = &work;
            scope.spawn(move |_| {
                *slot = Some(work(item));
            });
        }
    });
    slots
        .into_iter()
        .map(|slot| slot.expect("every item of the scope settled"))
        .collect()
}

/// Returns the Asset Id of every Root Asset of `bundle`.
fn root_ids(bundle: &Bundle) -> BTreeSet<AssetId> {
    bundle.roots.iter().map(RootAsset::id).collect()
}

/// One wave of a cook: the Tasks of one Bundle, keyed by the Asset Id that each
/// Task answers.
type Wave = BTreeMap<AssetId, Box<dyn CookTask>>;

/// One Member of a wave: the Asset Id that it answers, the name that its
/// CookedAssetData carries, and the Task that cooks it.
type WaveMember = (AssetId, Option<String>, Box<dyn CookTask>);

/// What one task of a wave leaves to the wave: the Asset Id that it answers, the
/// name that its CookedAssetData carries, the result of its bake, its
/// dependency context and its duration.
type MemberResult<'a> = (
    AssetId,
    Option<String>,
    std::thread::Result<Result<Baked, CookError>>,
    TaskContext<'a>,
    std::time::Duration,
);

/// What a cook settled the Members of one Bundle as: the payloads that answer
/// the Asset Ids that it packed, and the Asset Ids that it kept and that failed.
struct Settled {
    /// The payloads that the cook packed, by Asset Id.
    data: BTreeMap<AssetId, CookedAssetData>,
    /// The Asset Ids of the Members that the cook left as the last cook of its
    /// Cook Mode left them, because its Bundle Record holds them as current.
    current: BTreeSet<AssetId>,
    /// The Asset Ids of the Members that failed to pack, and that the cook left as
    /// the last cook of its Cook Mode left them.
    ///
    /// A Release cook writes one file for the whole Bundle, so a Member that fails
    /// fails its Bundle and the set is empty.
    failed: BTreeSet<AssetId>,
    /// The Members that failed to pack, with the source, the Bundle and the
    /// reason of each one.
    failed_members: Vec<FailedMember>,
}

/// Warns that the game reads the Debug Bundle of `bundle`, when one lies beside
/// the Bundle that a Release cook writes.
///
/// The reader serves a Debug Bundle in place of the Bundle of the same Bundle Name,
/// and a Release cook leaves it in place, so the file that this cook writes is
/// not the file that the game reads until the author deletes the Debug Bundle.
fn warn_debug_beside(vfs: &Vfs, bundle: &Bundle) {
    if assets::debug::holds(vfs, bundle.mirror.debug()) {
        log::warn!(
            "the game reads the Debug Bundle {} and not the Bundle {}, which this cook writes; a Debug cook wrote it, so delete it to read the Bundle",
            bundle.mirror.debug(),
            bundle.mirror.output()
        );
    }
}

/// Returns the layout of the payloads of the Bundle that the Asset Script `script` declares.
///
/// The payloads arrive in a map keyed by Asset Id, so the layout meets one
/// payload per id.
///
/// # Errors
///
/// Returns [CookError::Name] when two payloads carry one name,
/// [CookError::NameText] when a name holds a character that is not ASCII, and
/// [CookError::NameLength] when a name holds more characters than a Bundle
/// records.
fn layout(
    script: &VfsPath,
    data: BTreeMap<AssetId, CookedAssetData>,
) -> Result<BundleLayout, CookError> {
    BundleLayout::new(data).map_err(|error| layout_error(script, error))
}

/// Returns the reason that the payloads of the Bundle do not form its layout,
/// naming the Asset Script `script`.
///
/// Both forms hold the same payloads under the same rules, so a Debug cook
/// reports the failure that a Release cook reports.
///
/// # Panics
///
/// Panics when two payloads carry one Asset Id. The cook cannot give this
/// function one: the `known` set of a Bundle holds every Asset Id that the cook
/// has queued, so the cook packs a Member whose id a Root Asset answers nowhere
/// and accumulates one payload per id, and [Plan] refuses a bundle that declares
/// two Root Assets of one Asset Id.
fn layout_error(script: &VfsPath, error: LayoutError) -> CookError {
    match error {
        LayoutError::Name {
            name,
            first,
            second,
        } => CookError::Name {
            script: script.clone(),
            name,
            first,
            second,
        },
        LayoutError::AssetId { id } => {
            unreachable!(
                "the map of payloads holds one payload per asset id, and {id} arrives twice"
            )
        }
        LayoutError::NameText { name } => CookError::NameText {
            script: script.clone(),
            name,
        },
        LayoutError::NameLength { len, limit } => CookError::NameLength {
            script: script.clone(),
            len,
            limit,
        },
    }
}
