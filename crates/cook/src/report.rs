// SPDX-License-Identifier: GPL-3.0-or-later

//! The printing Cook Report: the progress of a cook on the standard error.

use assets_pipeline::cook::{
    BundleFinished, CookReport, MemberFailed, MemberOutcome, MemberSettled,
};
use vfs::VfsPath;

/// The Cook Report that prints the progress of a cook on the standard error.
///
/// Every event is one line. A line of the standard error is written whole, so the
/// events of two Bundles never tear, and the standard output holds no progress at
/// all: it is left for the data of a command.
#[derive(Debug, Clone, Copy)]
pub struct Printer;

impl CookReport for Printer {
    fn cook_started(&self) {
        eprintln!("cook started");
    }

    fn bundle_started(&self, output: &VfsPath) {
        eprintln!("{output} started");
    }

    fn member_settled(&self, member: MemberSettled<'_>) {
        let outcome = match member.outcome {
            MemberOutcome::Packed => "packed",
            MemberOutcome::Current => "current",
        };
        eprintln!("{} {outcome} from {}", member.id, member.source);
    }

    fn member_failed(&self, member: MemberFailed<'_>) {
        eprintln!(
            "warning: {} of {} did not cook from {}: {}",
            member.id, member.bundle, member.source, member.error
        );
    }

    fn bundle_finished(&self, bundle: BundleFinished<'_>) {
        eprintln!(
            "{} finished with {} packed and {} current",
            bundle.output, bundle.packed, bundle.current
        );
    }

    fn cook_finished(&self) {
        eprintln!("cook finished");
    }
}
