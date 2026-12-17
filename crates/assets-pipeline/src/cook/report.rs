// SPDX-License-Identifier: GPL-3.0-or-later

//! The report that a cook gives as it works: the one interface through which a
//! command line program, an editor and a test collect the same facts, without
//! the Cooker knowing any of them.
//!
//! Every event carries the moment it happened as an offset from the start of the
//! cook, and the events that span work carry the duration of that work. Both are
//! [std::time::Duration] values, so a caller reads them without a clock or a
//! date-time dependency.

use std::time::Duration;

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
    /// The moment that the cook settled the Member, as an offset from the start
    /// of the cook.
    pub at: Duration,
    /// How long the Member took to bake.
    pub took: Duration,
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
    /// The moment that the cook reported the failure, as an offset from the
    /// start of the cook.
    pub at: Duration,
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
    /// The number of Members that the Bundle holds, including the ones that
    /// failed, so a caller can show progress as a fraction of the Bundle.
    pub members: usize,
    /// The moment that the cook finished the Bundle, as an offset from the start
    /// of the cook.
    pub at: Duration,
    /// How long the Bundle took to cook.
    pub took: Duration,
}

/// The value that a cook reports to as it works.
///
/// Every method does nothing by default, so an implementation states the events
/// that it collects and no others. A cook that names no report holds
/// [NoReport], so a cook never meets an absent report.
///
/// The cook calls the report from the tasks of its Bundles on the global rayon
/// pool, so an implementation must accept calls from several threads at once.
/// The apply of one Bundle runs on the thread that cooks it, and one Member of a
/// wave settles after the wave scope returns, so the events of one Bundle follow
/// the order that the cook settled its Members in.
pub trait CookReport: Send + Sync {
    /// Reports that a cook started, with the moment that it happened as an
    /// offset from the start of the cook, which is zero.
    fn cook_started(&self, _at: Duration) {}

    /// Reports that the cook started the Bundle that `output` names at the
    /// moment `at`.
    fn bundle_started(&self, _output: &VfsPath, _at: Duration) {}

    /// Reports that a Member settled, with the Asset Id, the source, the
    /// outcome, the moment and the duration that it settled with.
    fn member_settled(&self, _member: MemberSettled<'_>) {}

    /// Reports that a Member failed to pack, with its Asset Id, its source, the
    /// Bundle that holds it, the reason and the moment.
    ///
    /// A Member that fails carries no [MemberSettled] event, so the Members of a
    /// Bundle are the ones that settled and the ones that failed.
    fn member_failed(&self, _member: MemberFailed<'_>) {}

    /// Reports that the cook finished the Bundle that `bundle` names, with the
    /// counts that it finished with, the moment and the duration.
    fn bundle_finished(&self, _bundle: BundleFinished<'_>) {}

    /// Reports that a cook finished, whether or not every Bundle cooked, at the
    /// moment `at` after the start of the cook, which is the duration of the
    /// whole cook.
    fn cook_finished(&self, _at: Duration) {}
}

/// The [CookReport] that reports nothing, which a cook that names no report
/// holds.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoReport;

impl CookReport for NoReport {}
