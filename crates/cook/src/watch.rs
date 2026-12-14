// SPDX-License-Identifier: GPL-3.0-or-later

//! The `watch` command: cooks the whole project in Debug Cook Mode after every
//! change that the operating system reports, and writes no Bundle file.

use std::{process::ExitCode, time::Duration};

use assets_pipeline::cook::AssetCooker;
use vfs::Watch;

use crate::ToolError;
use crate::project::Project;

/// Watches the project that `project` mounts, and cooks it after every change.
///
/// The watcher decides when to cook and never what: the Bundle Record of every
/// Debug Bundle decides that, by hashing the Read Set of every Member, so a
/// Member that did not change costs a hash and no write. The run reads no
/// timestamp and compares no modification time.
///
/// The run cooks once before it waits, so the Output Tree is current when the
/// watch starts and a caller that makes a change next knows that the watch saw it.
/// It writes no Bundle file, so it never disturbs what a game loads, and it ends
/// only when the caller stops the program.
///
/// # Errors
///
/// Returns a [ToolError] when the operating system cannot watch the project.
pub fn run(
    project: &Project,
    debounce: Duration,
    cooker: &AssetCooker,
) -> Result<ExitCode, ToolError> {
    let watch = project.watch()?;

    loop {
        if let Err(failures) = cooker.cook() {
            // A failed cook is no reason to stop watching: the next change cooks
            // the project again, and the Output Tree keeps what the last cook
            // wrote for the Bundle that failed.
            for failure in failures.iter() {
                eprintln!("cook: {failure}");
            }
        }
        changed(&watch, debounce);
    }
}

/// Waits for a change of the project, and then for the project to lie quiet for
/// `debounce`.
///
/// The watch drops every change below the Output Tree, so a cook never sees its
/// own writes. A change that arrives while a cook runs waits in the watch, so
/// the cook that the loop starts next covers it: exactly one cook follows a
/// cook, whatever the number of changes that arrived during it.
fn changed(watch: &Watch, debounce: Duration) {
    watch.next();

    while watch.next_within(debounce).is_some() {
        // Every change restarts the window, so a save of many files costs one
        // cook and a burst of edits cannot start a queue of cooks.
    }
}
