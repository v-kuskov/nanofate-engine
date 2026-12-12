// SPDX-License-Identifier: GPL-3.0-or-later

//! The report that a cook gives as it works: the one interface through which a
//! command line program, an editor and a test collect the same facts, without
//! the Cooker knowing any of them.

use assets::AssetId;
use vfs::VfsPath;

use super::CookError;

/// What a cook settled one Member as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberOutcome {
    /// The cook packed the Member, so the form that it writes holds its bytes.
    Packed,
    /// The cook left the Member as the last cook of its Cook Mode left it,
    /// because its Bundle Record holds it as current.
    Current,
}

/// One Member that a cook settled, as the report gives it.
#[derive(Debug, Clone, Copy)]
pub struct MemberSettled<'a> {
    /// The Asset Id of the Member.
    pub id: AssetId,
    /// The source file that the Member was packed from.
    pub source: &'a VfsPath,
    /// Whether the cook packed the Member or found it current.
    pub outcome: MemberOutcome,
}

/// One Member that failed to pack, as the report gives it.
///
/// A Debug cook keeps the file and the row of a Member that fails, so the Bundle
/// of that Member still finishes and still commits.
#[derive(Debug, Clone, Copy)]
pub struct MemberFailed<'a> {
    /// The Asset Id of the Member.
    pub id: AssetId,
    /// The source file that the Member was to be packed from.
    pub source: &'a VfsPath,
    /// The Bundle, or Debug Bundle, that holds the Member.
    pub bundle: &'a VfsPath,
    /// The reason the Member did not pack.
    pub error: &'a CookError,
}

/// One Bundle that a cook finished, as the report gives it.
#[derive(Debug, Clone, Copy)]
pub struct BundleFinished<'a> {
    /// The Bundle, or Debug Bundle, that the cook wrote.
    pub output: &'a VfsPath,
    /// The number of Members that the cook packed.
    pub packed: usize,
    /// The number of Members that the cook left as the last cook of its Cook
    /// Mode left them, because its Bundle Record holds them as current.
    pub current: usize,
}

/// The value that a cook reports to as it works.
///
/// Every method does nothing by default, so an implementation states the events
/// that it collects and no others. A cook that names no report holds
/// [NoReport], so a cook never meets an absent report.
///
/// The cook calls the report from the Tasks of its Bundles, so an
/// implementation must accept calls from several threads at once, and the order
/// of the events of two Bundles follows the order that their Tasks finish in.
pub trait CookReport: Send + Sync {
    /// Reports that a cook started.
    fn cook_started(&self) {}

    /// Reports that the cook started the Bundle that `output` names.
    fn bundle_started(&self, _output: &VfsPath) {}

    /// Reports that a Member settled, with the Asset Id, the source and the
    /// outcome that it settled with.
    fn member_settled(&self, _member: MemberSettled<'_>) {}

    /// Reports that a Member failed to pack, with its Asset Id, its source, the
    /// Bundle that holds it and the reason.
    ///
    /// A Member that fails carries no [MemberSettled] event, so the Members of a
    /// Bundle are the ones that settled and the ones that failed.
    fn member_failed(&self, _member: MemberFailed<'_>) {}

    /// Reports that the cook finished the Bundle that `bundle` names, with the
    /// counts that it finished with.
    fn bundle_finished(&self, _bundle: BundleFinished<'_>) {}

    /// Reports that a cook finished, whether or not every Bundle cooked.
    fn cook_finished(&self) {}
}

/// The [CookReport] that reports nothing, which a cook that names no report
/// holds.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoReport;

impl CookReport for NoReport {}
