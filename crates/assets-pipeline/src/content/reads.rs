// SPDX-License-Identifier: GPL-3.0-or-later

//! The files that one import read.

use std::collections::BTreeSet;

use parking_lot::Mutex;
use vfs::VfsPath;

/// The files that one import read.
///
/// A cook keys a Member by every file that its import read, so a changed
/// include, a changed buffer, or a changed image packs the Member again. A file
/// enters the set once, so an import that reads one file twice records it once.
#[derive(Debug, Default)]
pub struct Reads {
    paths: Mutex<BTreeSet<VfsPath>>,
}

impl Reads {
    /// Creates a set that holds no file.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records that the import read `path`.
    pub fn record(&self, path: &VfsPath) {
        self.paths.lock().insert(path.clone());
    }

    /// Records every file of `other` into this set.
    pub(crate) fn extend(&self, other: &Self) {
        for path in other.paths() {
            self.record(&path);
        }
    }

    /// Returns every file that the import read, ascending by path.
    pub(crate) fn paths(&self) -> Vec<VfsPath> {
        self.paths.lock().iter().cloned().collect()
    }
}
