// SPDX-License-Identifier: GPL-3.0-or-later

//! The log of the tool: the diagnostic messages of the content pipeline, written
//! to the standard error so that the standard output stays clean for the data of
//! a command.

use log::{LevelFilter, Log, Metadata, Record};

/// The logger that writes every message to the standard error.
struct Stderr;

impl Log for Stderr {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        log::max_level()
            .to_level()
            .is_some_and(|level| metadata.level() <= level)
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            eprintln!("{}: {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

/// The one logger of the tool.
static LOGGER: Stderr = Stderr;

/// Installs the logger of the tool at the level `level`.
///
/// The tool installs it once at start, before it does any work, so every
/// diagnostic that the content pipeline logs reaches the standard error.
pub fn init(level: LevelFilter) {
    log::set_logger(&LOGGER).expect("the logger is installed once");
    log::set_max_level(level);
}
