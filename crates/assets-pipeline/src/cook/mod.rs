// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Cooker: the plan that the Asset Script declares, and the form that
//! each Bundle becomes under the Cook Mode.

use std::{
    collections::BTreeSet,
    fmt,
    num::NonZeroUsize,
    sync::Arc,
    thread::available_parallelism,
    time::{Duration, Instant},
};

use async_pool::Executor;
use parking_lot::Mutex;
use vfs::{Vfs, VfsPath};

use crate::{
    processor::ProcessorRegistry,
    script::{self, PreparedScript, ScriptError},
};

mod build;
mod error;
mod mode;
mod outcome;
mod path;
mod plan;
mod record;
mod report;
mod selection;
mod sweep;
mod task;

use build::{Build, Built};
use plan::Plan;
use sweep::Sweep;

pub(crate) use record::{Header, Record};
pub(crate) use task::{HeldTask, SourceTask};

pub use error::{CookError, CookFailuresError};
pub use mode::CookMode;
pub use outcome::{CookOutcome, CookedBundle, FailedMember};
pub use path::{bundle_path, debug_location, extension_of};
pub use plan::{Mirror, OutputTree};
pub use report::{
    BundleFinished, CookReport, MemberFailed, MemberOutcome, MemberSettled, NoReport,
};
pub use selection::CookSelection;
pub use task::{Baked, CookTask, Describe, TaskContext};

/// Reads the plan that an Asset Script declares and writes the form that its
/// Cook Mode selects for every Bundle.
///
/// The cook executes the Asset Script before it builds. It runs the script once
/// in a fresh Lua state, resolves every Root Declaration against the Processor
/// Registry, and checks that no Root Asset name repeats across the project and
/// that no Bundle holds two roots of one Asset Id, into one plan. The build
/// phase packs the Root Assets of one Bundle with one request map and writes the
/// payload table and the name table of its file, or the Debug Mode Assets and
/// the Name Index of its Debug Bundle. It writes through [Vfs::save], which
/// writes a temporary file and renames it, so an interrupted cook leaves no
/// partial file.
///
/// Each Bundle is one Task on the cooker's Executor, and each Member that a
/// Bundle requests is one Task that its Bundle spawns, so the cook uses every
/// Worker of the Thread Pool. The cook takes every request of a wave once its
/// Tasks have settled, and it opens the wave that the requests name, so one slow
/// Task never holds the work that follows it. No Task waits for another Task, so
/// a Bundle finishes even when its Members run on one Worker.
///
/// A Bundle that fails to cook keeps the file that the last cook wrote for it,
/// so one broken source does not stop the game from running. A Debug cook keeps
/// a Member that fails the same way, and finishes its Bundle with every other
/// Member, so one broken source does not stop the Bundle that holds it either.
/// The cook reports every failure, in the order of the paths that they concern,
/// and it sweeps every file that no Bundle of the plan names out of the Output
/// Tree.
pub struct AssetCooker {
    vfs: Arc<Vfs>,
    script: VfsPath,
    output_root: VfsPath,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
    prepared: Mutex<Option<Result<PreparedScript, ScriptError>>>,
    mode: CookMode,
    selection: CookSelection,
    report: Arc<dyn CookReport>,
}

impl fmt::Debug for AssetCooker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AssetCooker")
            .field("script", &self.script)
            .field("output_root", &self.output_root)
            .field("registry", &self.registry)
            .field("mode", &self.mode)
            .finish_non_exhaustive()
    }
}

impl AssetCooker {
    /// Creates a cooker whose Thread Pool holds one Worker per available core.
    ///
    /// One VFS instance serves the project and its Asset Script.
    ///
    /// # Errors
    ///
    /// Returns a [CookError::Start] when the Thread Pool does not start.
    pub fn new(
        vfs: Arc<Vfs>,
        script: VfsPath,
        output_root: VfsPath,
        registry: Arc<ProcessorRegistry>,
    ) -> Result<Self, CookError> {
        Self::with_workers(vfs, script, output_root, registry, available_workers())
    }

    /// Creates a cooker whose Thread Pool holds `workers` Workers.
    ///
    /// One VFS instance serves the project and its Asset Script.
    ///
    /// # Errors
    ///
    /// Returns a [CookError::Start] when the Thread Pool does not start.
    pub fn with_workers(
        vfs: Arc<Vfs>,
        script: VfsPath,
        output_root: VfsPath,
        registry: Arc<ProcessorRegistry>,
        workers: NonZeroUsize,
    ) -> Result<Self, CookError> {
        Ok(Self {
            vfs,
            script,
            output_root,
            registry,
            executor: Arc::new(Executor::new(workers)?),
            prepared: Mutex::new(None),
            mode: CookMode::default(),
            selection: CookSelection::default(),
            report: Arc::new(NoReport),
        })
    }

    /// Cooks every Bundle in `mode`, which selects the form that the cook
    /// writes and sets the `DEBUG` global of the Asset Script.
    ///
    /// A Release cook writes the Bundle of every Bundle Name and sets `DEBUG`
    /// to false, and a Debug cook writes its Debug Bundle and sets `DEBUG` to
    /// true. One Member carries one Asset Id under both modes.
    #[must_use]
    pub fn with_mode(mut self, mode: CookMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets the Bundles that the cook builds.
    ///
    /// The plan still holds every Bundle that the Asset Script declares, so the
    /// sweep keeps the file of every one of them. Only the build phase takes the
    /// selection, so a cook that names one Bundle leaves the file of every other
    /// Bundle as the last cook left it.
    ///
    /// A cook that names no selection builds every Bundle of the project.
    #[must_use]
    pub fn with_selection(mut self, selection: CookSelection) -> Self {
        self.selection = selection;
        self
    }

    /// Sets the value that the cook reports to.
    ///
    /// A cook that names no report holds [NoReport], which reports nothing.
    #[must_use]
    pub fn with_report(mut self, report: Arc<dyn CookReport>) -> Self {
        self.report = report;
        self
    }

    /// Uses the Asset Script execution that `outcome` holds in place of
    /// executing the script again.
    ///
    /// The caller executes the Asset Script once with the Cook Mode that the
    /// cook runs in, and hands the result here. A failure of the script still
    /// reaches the cook report and the [CookFailuresError] of the cook.
    #[must_use]
    pub fn with_prepared_script(mut self, outcome: Result<PreparedScript, ScriptError>) -> Self {
        *self.prepared.get_mut() = Some(outcome);
        self
    }

    /// Cooks the Bundles that the Cook Selection holds, and reports every failure.
    ///
    /// The cook executes the Asset Script before it builds and turns the
    /// declarations into one plan, and the build phase cooks the Bundles of that
    /// plan that [AssetCooker::with_selection] holds. A script that does not
    /// execute or a declaration that does not resolve returns at once, before any
    /// write and before the sweep, so the old Output Tree remains as it was.
    ///
    /// The build phase leaves the Bundle of every Bundle Name that it cooked,
    /// the Kept Bundle of every Bundle that did not cook, and the Bundle of every
    /// Bundle Name that the Cook Selection does not hold, and the sweep then
    /// removes every other file of the Output Tree, together with the Debug Mode
    /// Asset of every Member that the Bundle Record of its Debug Bundle no longer
    /// holds. A cook therefore loses the Bundle of a Bundle Name that the script
    /// no longer declares, and a cook of one Bundle never loses the Bundle of
    /// another.
    ///
    /// The cook reports each event to the [CookReport] that
    /// [AssetCooker::with_report] names: that it started, that one Bundle
    /// started, that one Member settled with its Asset Id, its source, its
    /// outcome and its duration, that one Member failed with its source, its
    /// Bundle and the reason, that one Bundle finished with its counts, its
    /// Member count and its duration, and that it finished with the duration of
    /// the whole cook. Every event carries the moment it happened as an offset
    /// from the start of the cook. A cook that names no report reports nothing.
    ///
    /// # Errors
    ///
    /// Returns a [CookFailuresError] when the Asset Script does not execute,
    /// when a declaration does not resolve, when a Root Asset name repeats,
    /// when a Bundle declares two roots of one Asset Id, when a source does not
    /// resolve through the Mounts, when the Cook Selection names a Bundle that
    /// the plan does not declare, when a source does not import or does not
    /// process, when a processor requests a dependency that does not hold, when
    /// a Bundle holds two parts of one name, when a file does not write, or when
    /// the sweep does not remove a file of the Output Tree.
    ///
    /// The report holds every failure of the cook, in the order of the paths that
    /// the failures concern, which is the path of the Bundle file for a Bundle
    /// that did not cook. A Debug cook reports a Member that fails to its
    /// [CookReport] and to the [CookOutcome] that it answers, and not here,
    /// because the Bundle that holds it still cooks.
    ///
    /// A cook that answers `Ok` leaves the Bundle of every Bundle Name that the
    /// Asset Script declares and no other file, and the [CookOutcome] names every
    /// Bundle that it wrote and every Member that failed. A Debug cook answers
    /// `Ok` with the failures of the Members that it kept, because its Bundle
    /// still commits; a Release cook answers such a failure as a
    /// [CookFailuresError] of the Bundle. A cook that answers `Err` leaves the
    /// file of every Bundle that failed as an earlier cook left it.
    ///
    /// # Panics
    ///
    /// Panics when the calling thread is a Worker of an Executor. The cooker
    /// waits for the Tasks of the cook on the calling thread. Panics also when a
    /// Task panicked, and when two parts answer one Asset Id. Both are defects of
    /// the cook and not failures of a Bundle.
    pub fn cook(&self) -> Result<CookOutcome, CookFailuresError> {
        let start = Instant::now();
        self.report.cook_started(Duration::ZERO);
        let outcome = self.run(start);
        self.report.cook_finished(start.elapsed());
        outcome
    }

    /// Runs the script, build and sweep phases of one cook that started at
    /// `start`.
    fn run(&self, start: Instant) -> Result<CookOutcome, CookFailuresError> {
        let failed = |error: ScriptError| CookFailuresError::one(CookError::Script(error));
        let declared = match self.prepared.lock().take() {
            Some(Ok(declared)) => declared,
            Some(Err(error)) => return Err(failed(error)),
            None => script::execute(
                Arc::clone(&self.vfs),
                &self.script,
                &self.registry,
                self.mode,
            )
            .map_err(failed)?,
        };
        let (declarations, vfs) = declared.into_parts();
        let plan = Plan::from_script(
            &vfs,
            &self.script,
            &self.output_root,
            declarations.into_bundles(),
        )
        .map_err(CookFailuresError::one)?;

        if let CookSelection::Named(names) = &self.selection {
            for name in names {
                if !plan
                    .bundles
                    .iter()
                    .any(|bundle| bundle.mirror.name().as_str() == name)
                {
                    return Err(CookFailuresError::one(CookError::UnknownBundle {
                        name: name.clone(),
                        plan: self.script.clone(),
                    }));
                }
            }
        }

        let kept: BTreeSet<VfsPath> = plan
            .bundles
            .iter()
            .flat_map(|bundle| {
                [
                    bundle.mirror.output().clone(),
                    bundle.mirror.debug().clone(),
                ]
            })
            .collect();

        let Built {
            rows,
            mut failures,
            bundles,
            failed_members,
        } = Build {
            vfs: Arc::clone(&vfs),
            executor: Arc::clone(&self.executor),
            mode: self.mode,
            report: Arc::clone(&self.report),
            start,
            script: self.script.clone(),
        }
        .cook(plan, &self.selection);

        failures.extend(
            Sweep {
                vfs: vfs.as_ref(),
                output_root: &self.output_root,
            }
            .sweep(&kept, &rows),
        );

        CookFailuresError::report(failures).map(|()| CookOutcome::new(bundles, failed_members))
    }
}

/// Returns the number of Workers that a cook uses when the caller names none.
fn available_workers() -> NonZeroUsize {
    available_parallelism().unwrap_or(NonZeroUsize::MIN)
}
