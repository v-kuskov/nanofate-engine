// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Cooker: the walk over the Bundle Configs, the plan that they
//! declare, and the form that each config becomes under the Cook Mode.

use std::{
    collections::BTreeSet,
    fmt,
    num::NonZeroUsize,
    sync::Arc,
    thread::available_parallelism,
    time::{Duration, Instant},
};

use async_pool::Executor;
use vfs::{Vfs, VfsPath};

use crate::{processor::ProcessorRegistry, script};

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
pub use path::{AssetPathError, debug_bundle_path, debug_location, extension_of, mirrored_path};
pub use plan::{Collect, Mirror, OutputTree};
pub use report::{
    BundleFinished, CookReport, MemberFailed, MemberOutcome, MemberSettled, NoReport,
};
pub use selection::CookSelection;
pub use task::{Baked, CookTask, Describe, TaskContext};

/// Reads the Bundle Configs and writes the form that its Cook Mode selects for
/// every config.
///
/// The cooker collects before it builds. The collect phase walks the directory
/// of Bundle Configs, resolves every Root Asset of every config against the
/// Processor Registry, and checks that no root name repeats across the project
/// and that no bundle holds two roots of one Asset Id, into one plan. The build
/// phase packs the Root Assets of one bundle with one request map and writes the
/// payload table and the name table of its file, or the Debug Mode Assets and
/// the Name Index of its Debug Bundle. It writes through [Vfs::save], which
/// writes a temporary file and renames it, so an interrupted cook leaves no
/// partial file.
///
/// Each bundle is one Task on the cooker's Executor, and each Member that a
/// bundle requests is one Task that its bundle spawns, so the cook uses every
/// Worker of the Thread Pool. The cook takes every request of a wave once its
/// Tasks have settled, and it opens the wave that the requests name, so one slow
/// Task never holds the work that follows it. No Task waits for another Task, so
/// a bundle finishes even when its Members run on one Worker.
///
/// A bundle that fails to cook keeps the file that the last cook wrote for it,
/// so one broken source does not stop the game from running. A Debug cook keeps
/// a Member that fails the same way, and finishes its bundle with every other
/// Member, so one broken source does not stop the bundle that holds it either.
/// The cook reports every failure, in the order of the paths that they concern,
/// and it sweeps every file that no bundle of the plan names out of the Output
/// Tree.
pub struct AssetCooker {
    vfs: Arc<Vfs>,
    config_root: VfsPath,
    script: Option<VfsPath>,
    output_root: VfsPath,
    registry: Arc<ProcessorRegistry>,
    executor: Arc<Executor>,
    mode: CookMode,
    selection: CookSelection,
    report: Arc<dyn CookReport>,
}

impl fmt::Debug for AssetCooker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AssetCooker")
            .field("config_root", &self.config_root)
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
            script: None,
            output_root,
            registry,
            executor: Arc::new(Executor::new(workers)),
            mode: CookMode::default(),
            selection: CookSelection::default(),
            report: Arc::new(NoReport),
        }
    }

    /// Reads the plan from the Asset Script at `script` in place of the Bundle
    /// Config tree that starts at the config root.
    ///
    /// A cook executes the script for every cook, so a Watch that cooks again
    /// after a change of the script reads the declarations that the script now
    /// gives.
    #[must_use]
    pub fn with_script(mut self, script: VfsPath) -> Self {
        self.script = Some(script);
        self
    }

    /// Cooks every bundle in `mode`, which selects the form that the cook writes
    /// and the payload variants that its processors produce.
    ///
    /// A Release cook writes the Bundle of every config, and a Debug cook writes
    /// its Debug Bundle. One Member carries one Asset Id under both modes.
    #[must_use]
    pub fn with_mode(mut self, mode: CookMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets the Bundles that the cook builds.
    ///
    /// The collect phase still walks every config of the project, so the plan
    /// holds every Bundle and the sweep keeps the file of every one of them. Only
    /// the build phase takes the selection, so a cook that names one Bundle
    /// leaves the file of every other Bundle as the last cook left it.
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

    /// Cooks the Bundles that the Cook Selection holds, and reports every failure.
    ///
    /// The cook collects before it builds. The collect phase resolves every
    /// config of the tree into one plan, and the build phase cooks the bundles
    /// of that plan that [AssetCooker::with_selection] holds. A collect that
    /// stops before it holds a plan returns at once, so a cook that cannot
    /// resolve the config tree writes nothing. The collect
    /// reports every config that does not resolve, and it stops at once only when
    /// the tree itself does not read.
    ///
    /// The build phase leaves the bundle of every config that it cooked, the kept
    /// bundle of every config that did not cook, and the bundle of every config
    /// that the Cook Selection does not hold, and the sweep then removes every
    /// other file of the Output Tree, together with the Debug Mode Asset of every
    /// Member that the Bundle Record of its Debug Bundle no longer holds. A cook
    /// therefore loses the bundle of a config that the project no longer holds,
    /// and a cook of one Bundle never loses the Bundle of another.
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
    /// Returns a [CookFailuresError] when the config tree does not list, when a config
    /// does not read or does not resolve, when two configs declare one root name,
    /// when one bundle declares two roots of one Asset Id, when a source does not
    /// import or does not process, when a processor requests a dependency that
    /// does not hold, when a bundle holds two parts of one name, when a file does
    /// not write, or when the sweep does not remove a file of the Output Tree.
    ///
    /// The report holds every failure of the cook, in the order of the paths that
    /// the failures concern, which is the path of the bundle file for a bundle
    /// that did not cook. The order therefore depends neither on the order that
    /// the Tasks finish in nor on the order that the walk lists the configs in.
    /// A Debug cook reports a Member that fails to its [CookReport] and to the
    /// [CookOutcome] that it answers, and not here, because the bundle that holds
    /// it still cooks.
    ///
    /// A cook that answers `Ok` leaves the bundle of every config of the project
    /// and no other file, and the [CookOutcome] names every Bundle that it wrote
    /// and every Member that failed. A Debug cook answers `Ok` with the failures
    /// of the Members that it kept, because its Bundle still commits; a Release
    /// cook answers such a failure as a [CookFailuresError] of the Bundle. A cook
    /// that answers `Err` leaves the file of every bundle that failed as an
    /// earlier cook left it.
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

    /// Runs the collect, build and sweep phases of one cook that started at
    /// `start`.
    fn run(&self, start: Instant) -> Result<CookOutcome, CookFailuresError> {
        let (vfs, plan) = match &self.script {
            Some(script) => {
                let debug = self.mode == CookMode::Debug;
                let declared = script::execute(&self.vfs, script, &self.registry, debug)
                    .map_err(|error| CookFailuresError::one(CookError::Script(Box::new(error))))?;
                let vfs = Arc::new(self.vfs.with_mounts(declared.mounts().iter().cloned()));
                let plan =
                    Plan::from_script(&vfs, script, &self.output_root, declared.into_bundles())
                        .map_err(CookFailuresError::one)?;
                (vfs, plan)
            }
            None => (
                Arc::clone(&self.vfs),
                Collect::new(&self.vfs, &self.config_root, &self.output_root)
                    .plan(&self.registry)?,
            ),
        };
        if let CookSelection::Named(names) = &self.selection {
            for name in names {
                if !plan
                    .bundles
                    .iter()
                    .any(|bundle| bundle.mirror.name() == name)
                {
                    let plan = self
                        .script
                        .clone()
                        .unwrap_or_else(|| self.config_root.clone());
                    return Err(CookFailuresError::one(CookError::UnknownBundle {
                        name: name.clone(),
                        plan,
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
