// SPDX-License-Identifier: GPL-3.0-or-later

//! The build phase: the Bundles of a plan, run in one scope, and the payloads
//! that each Bundle packs wave by wave.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Instant,
};

use assets::AssetId;
use vfs::{Vfs, VfsPath};

use super::{
    CookError, CookMode, CookSelection,
    bundle::{BundleCook, BundleOutcome},
    outcome::{CookedBundle, FailedMember},
    plan::Plan,
    report::CookReport,
    scope::in_scope,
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
    /// pool and returns what the run built: the path of every Bundle and Debug
    /// Bundle that the plan names, the Members that each Debug Bundle still
    /// holds a row for, every bundle that failed with the path of the Bundle
    /// Artifact that it keeps, the Bundles that the cook wrote, and the Members
    /// that failed.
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
        let file = BundleCook::new(
            Arc::clone(&self.vfs),
            Arc::clone(&self.report),
            self.start,
            self.script.clone(),
        );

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

        let (paths, bundles): (Vec<VfsPath>, Vec<_>) = plan
            .bundles
            .into_iter()
            .filter(|bundle| selection.holds(bundle.mirror.name().as_str()))
            .map(|bundle| (bundle.form(self.mode).clone(), bundle))
            .unzip();
        let mode = self.mode;
        let outcomes: Vec<BundleOutcome> =
            in_scope(bundles, |bundle| file.clone().cook(bundle, mode));

        let mut built = Built {
            kept,
            ..Built::default()
        };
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

/// What the build phase leaves to the sweep and to the answer of the cook: the
/// paths that the sweep keeps, the Members that each Debug Bundle still holds a
/// row for, the bundles that failed, the Bundles that the cook wrote, and the
/// Members that failed.
#[derive(Default)]
pub(super) struct Built {
    /// The path of every Bundle and of every Debug Bundle that the plan names,
    /// including a Bundle that the Cook Selection does not hold.
    pub(super) kept: BTreeSet<VfsPath>,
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
