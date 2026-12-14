// SPDX-License-Identifier: GPL-3.0-or-later

//! What a cook answers: every Bundle that it wrote and every Member that failed.

use assets::AssetId;
use vfs::VfsPath;

use super::CookError;

/// What a cook answers: the Bundles that it wrote and the Members that failed.
///
/// A Debug cook keeps the file and the row of a Member that fails and still
/// commits its Bundle, so the Bundle stands in [CookOutcome::bundles] and the
/// failure in [CookOutcome::failed_members]. A Release cook fails its Bundle
/// instead, so the cook answers the failure as a [CookFailuresError].
#[derive(Debug)]
pub struct CookOutcome {
    bundles: Vec<CookedBundle>,
    failed_members: Vec<FailedMember>,
}

impl CookOutcome {
    /// Returns what a cook wrote and what failed.
    pub(super) fn new(bundles: Vec<CookedBundle>, failed_members: Vec<FailedMember>) -> Self {
        Self {
            bundles,
            failed_members,
        }
    }

    /// Returns the Bundles that the cook wrote, in plan order.
    #[must_use]
    pub fn bundles(&self) -> &[CookedBundle] {
        &self.bundles
    }

    /// Returns the Members that failed, in Bundle plan order, and within each
    /// Bundle in the order that the cook settled them.
    #[must_use]
    pub fn failed_members(&self) -> &[FailedMember] {
        &self.failed_members
    }
}

/// One Bundle that a cook wrote, with the counts of its Members.
#[derive(Debug)]
pub struct CookedBundle {
    output: VfsPath,
    packed: usize,
    current: usize,
}

impl CookedBundle {
    /// Returns the Bundle Artifact that the cook wrote.
    pub(super) fn new(output: VfsPath, packed: usize, current: usize) -> Self {
        Self {
            output,
            packed,
            current,
        }
    }

    /// Returns the path of the Bundle Artifact that the cook wrote.
    #[must_use]
    pub fn output(&self) -> &VfsPath {
        &self.output
    }

    /// Returns the number of Members that the cook packed.
    #[must_use]
    pub fn packed(&self) -> usize {
        self.packed
    }

    /// Returns the number of Members that the cook left current.
    #[must_use]
    pub fn current(&self) -> usize {
        self.current
    }
}

/// One Member that a cook left in place because it did not pack.
#[derive(Debug)]
pub struct FailedMember {
    id: AssetId,
    source: VfsPath,
    bundle: VfsPath,
    error: CookError,
}

impl FailedMember {
    /// Returns the Member that failed, with its source, its Bundle and the reason.
    pub(super) fn new(id: AssetId, source: VfsPath, bundle: VfsPath, error: CookError) -> Self {
        Self {
            id,
            source,
            bundle,
            error,
        }
    }

    /// Returns the Asset Id of the Member.
    #[must_use]
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// Returns the source file that the Member was to be packed from.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        &self.source
    }

    /// Returns the Bundle, or Debug Bundle, that holds the Member.
    #[must_use]
    pub fn bundle(&self) -> &VfsPath {
        &self.bundle
    }

    /// Returns the reason that the Member did not pack.
    #[must_use]
    pub fn error(&self) -> &CookError {
        &self.error
    }
}
