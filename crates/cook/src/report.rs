// SPDX-License-Identifier: GPL-3.0-or-later

//! The printing Cook Report: the progress of a cook, in the form that the command
//! asks for.

use std::time::Duration;

use assets_pipeline::cook::{
    BundleFinished, CookReport, MemberFailed, MemberOutcome, MemberSettled,
};
use parking_lot::Mutex;
use serde::Serialize;
use vfs::VfsPath;

use crate::json;

/// The command that a document names.
const COMMAND: &str = "cook";

/// The form that the printer writes.
#[derive(Debug, Clone, Copy)]
enum Shape {
    /// One line per event, on the standard error.
    Human,
    /// One JSON object per event, on the standard output.
    Lines,
    /// Nothing per event, and one JSON document when the cook ends.
    Document,
}

/// The progress of a cook, in the form that the command asks for.
///
/// A human report writes one line per event on the standard error, so the
/// standard output of a cook holds the answer alone. A machine-readable report
/// writes the standard output alone, so a pipe holds the answer and no progress.
#[derive(Debug)]
pub struct Printer {
    /// The form that the printer writes.
    shape: Shape,
    /// What the events of a cook hold for the one document of the cook.
    cooked: Mutex<Cooked>,
}

/// What the events of a cook hold for the one document of the cook.
#[derive(Debug, Default)]
struct Cooked {
    /// The Bundles that finished, in the order that they finished.
    bundles: Vec<Finished>,
    /// The Members that did not cook.
    failures: Vec<Failed>,
    /// How long the cook took, once it finished.
    duration: Duration,
}

/// One Bundle that a cook finished.
#[derive(Debug, Clone, Serialize)]
struct Finished {
    /// The path of the form that the cook wrote.
    output: String,
    /// The Members that the cook packed.
    packed: usize,
    /// The Members that the cook left in place.
    current: usize,
    /// The Members that the Bundle holds.
    members: usize,
    /// How long the Bundle took, in milliseconds.
    duration_ms: u64,
}

/// One Member that a cook did not pack.
#[derive(Debug, Clone, Serialize)]
struct Failed {
    /// The Asset Id of the Member, in 32 hex characters.
    id: String,
    /// The source that the Member reads.
    source: String,
    /// The Bundle that the Member belongs to.
    bundle: String,
    /// The reason that the Member did not cook.
    error: String,
    /// The moment of the failure, in milliseconds since the cook started.
    at_ms: u64,
}

/// The one document that a cook writes in the machine-readable form.
#[derive(Debug, Serialize)]
struct Document {
    /// The command that wrote the document.
    command: &'static str,
    /// The Cook Mode that the cook wrote.
    mode: &'static str,
    /// The Members that the cook packed.
    packed: usize,
    /// The Members that the cook left in place.
    current: usize,
    /// How long the cook took, in milliseconds.
    duration_ms: u64,
    /// The Bundles that finished.
    bundles: Vec<Finished>,
    /// The Members that did not cook.
    failures: Vec<Failed>,
    /// Every failure of the cook, as the cook reported it.
    errors: Vec<String>,
}

/// One event of a watch in the machine-readable form.
#[derive(Debug, Serialize)]
#[serde(tag = "event")]
enum Event {
    /// A cook started.
    #[serde(rename = "cook started")]
    CookStarted {
        /// The moment that the cook started, in milliseconds since the start.
        at_ms: u64,
    },
    /// A Bundle finished, with the counts of its Members.
    #[serde(rename = "bundle finished")]
    BundleFinished {
        /// The path of the form that the cook wrote.
        output: String,
        /// The Members that the cook packed.
        packed: usize,
        /// The Members that the cook left in place.
        current: usize,
        /// The Members that the Bundle holds.
        members: usize,
        /// The moment that the Bundle finished, in milliseconds since the start.
        at_ms: u64,
        /// How long the Bundle took, in milliseconds.
        duration_ms: u64,
    },
    /// A Member did not cook.
    #[serde(rename = "member failed")]
    MemberFailed {
        /// The Asset Id of the Member, in 32 hex characters.
        id: String,
        /// The source that the Member reads.
        source: String,
        /// The Bundle that the Member belongs to.
        bundle: String,
        /// The reason that the Member did not cook.
        error: String,
        /// The moment of the failure, in milliseconds since the start.
        at_ms: u64,
    },
    /// A cook finished.
    #[serde(rename = "cook finished")]
    CookFinished {
        /// The moment that the cook finished, in milliseconds since the start.
        at_ms: u64,
        /// How long the cook took, in milliseconds.
        duration_ms: u64,
    },
}

/// Returns `duration` in whole milliseconds, for the machine-readable form.
fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

impl Printer {
    /// Returns the printer of a human cook, which writes one line per event on
    /// the standard error.
    pub fn human() -> Self {
        Self::new(Shape::Human)
    }

    /// Returns the printer of a watch in the machine-readable form, which writes
    /// one JSON object per event on the standard output.
    pub fn lines() -> Self {
        Self::new(Shape::Lines)
    }

    /// Returns the printer of a cook in the machine-readable form, which writes
    /// one JSON document when the cook ends.
    pub fn document() -> Self {
        Self::new(Shape::Document)
    }

    /// Returns the printer of the shape `shape`.
    fn new(shape: Shape) -> Self {
        Self {
            shape,
            cooked: Mutex::new(Cooked::default()),
        }
    }

    /// Writes the one document of a cook that has ended.
    ///
    /// `mode` names the Cook Mode, and `errors` holds every failure of the cook.
    /// A cook that the caller did not ask the machine-readable form of writes
    /// nothing.
    pub fn ended(&self, mode: &'static str, errors: &[String]) {
        if !matches!(self.shape, Shape::Document) {
            return;
        }

        let cooked = self.cooked.lock();
        json::write(&Document {
            command: COMMAND,
            mode,
            packed: cooked.bundles.iter().map(|bundle| bundle.packed).sum(),
            current: cooked.bundles.iter().map(|bundle| bundle.current).sum(),
            duration_ms: millis(cooked.duration),
            bundles: cooked.bundles.clone(),
            failures: cooked.failures.clone(),
            errors: errors.to_vec(),
        });
    }
}

impl CookReport for Printer {
    fn cook_started(&self, at: Duration) {
        match self.shape {
            Shape::Human => eprintln!("cook started"),
            Shape::Lines => json::write(&Event::CookStarted { at_ms: millis(at) }),
            Shape::Document => {}
        }
    }

    fn bundle_started(&self, output: &VfsPath, _at: Duration) {
        if matches!(self.shape, Shape::Human) {
            eprintln!("{output} started");
        }
    }

    fn member_settled(&self, member: MemberSettled<'_>) {
        if !matches!(self.shape, Shape::Human) {
            return;
        }

        let outcome = match member.outcome {
            MemberOutcome::Packed => "packed",
            MemberOutcome::Current => "current",
        };
        eprintln!(
            "{} {outcome} from {} in {:?}",
            member.id, member.source, member.took
        );
    }

    fn member_failed(&self, member: MemberFailed<'_>) {
        let failed = Failed {
            id: member.id.to_string(),
            source: member.source.to_string(),
            bundle: member.bundle.to_string(),
            error: member.error.to_string(),
            at_ms: millis(member.at),
        };
        match self.shape {
            Shape::Human => eprintln!(
                "warning: {} of {} did not cook from {}: {}",
                failed.id, failed.bundle, failed.source, failed.error
            ),
            Shape::Lines => json::write(&Event::MemberFailed {
                id: failed.id.clone(),
                source: failed.source.clone(),
                bundle: failed.bundle.clone(),
                error: failed.error.clone(),
                at_ms: failed.at_ms,
            }),
            Shape::Document => {}
        }
        self.cooked.lock().failures.push(failed);
    }

    fn bundle_finished(&self, bundle: BundleFinished<'_>) {
        let finished = Finished {
            output: bundle.output.to_string(),
            packed: bundle.packed,
            current: bundle.current,
            members: bundle.members,
            duration_ms: millis(bundle.took),
        };
        match self.shape {
            Shape::Human => eprintln!(
                "{} finished with {} packed and {} current of {} Members in {:?}",
                finished.output, finished.packed, finished.current, finished.members, bundle.took
            ),
            Shape::Lines => json::write(&Event::BundleFinished {
                output: finished.output,
                packed: finished.packed,
                current: finished.current,
                members: finished.members,
                at_ms: millis(bundle.at),
                duration_ms: finished.duration_ms,
            }),
            Shape::Document => self.cooked.lock().bundles.push(finished),
        }
    }

    fn cook_finished(&self, at: Duration) {
        if matches!(self.shape, Shape::Document) {
            self.cooked.lock().duration = at;
            return;
        }
        match self.shape {
            Shape::Human => eprintln!("cook finished in {at:?}"),
            Shape::Lines => json::write(&Event::CookFinished {
                at_ms: millis(at),
                duration_ms: millis(at),
            }),
            Shape::Document => {}
        }
    }
}
