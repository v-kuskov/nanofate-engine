// SPDX-License-Identifier: GPL-3.0-or-later

//! The form of the output of a command: the text that a person reads, and the
//! machine-readable document that a machine reads.
//!
//! The tool derives the machine-readable form from its own report types alone. A
//! payload type of `assets` belongs to the format and not to the tool, so a
//! schema for one asset type is hand-written per type, and the report of a Member
//! reads its payload through the view of that type.

use serde::Serialize;

/// The form of the output of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// The human report, which is the default.
    Human,
    /// The machine-readable form, which the standard output holds alone.
    Machine,
}

/// A report that a command prints: the document that a machine reads, and the
/// text that a person reads.
///
/// One report serves both forms, so the two forms cannot disagree about what a
/// command found.
pub trait Report: Serialize {
    /// Returns the human form of the report.
    fn text(&self) -> String;
}

/// Prints `report` in the form that the command line asks for.
pub fn print<R: Report>(form: Form, report: &R) {
    match form {
        Form::Human => print!("{}", report.text()),
        Form::Machine => write(report),
    }
}

/// Writes `value` as one line of the standard output.
///
/// A line is written whole, so the lines that two Tasks write never tear and a
/// reader of a pipe reads one object per line.
pub fn write<T: Serialize>(value: &T) {
    println!(
        "{}",
        serde_json::to_string(value).expect("the report of the tool serializes as JSON")
    );
}
