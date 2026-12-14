// SPDX-License-Identifier: GPL-3.0-or-later

//! The changes that the operating system reports below one directory of a
//! source, so that a caller reaches them through the VFS and not through the
//! disk.

use std::{
    fmt, fs, io,
    path::{Component, Path, PathBuf},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::{Duration, Instant},
};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher as _};

use crate::VfsPath;

/// The longest window that one wait covers, so that a wait never adds a duration
/// to an instant that overflows.
const WINDOW: Duration = Duration::from_secs(3600);

/// A watch on one directory of a source, and the changes that the operating
/// system reports below it.
///
/// The watch covers the directory and every directory below it, and it reports
/// the virtual path of every change except a change below a directory that the
/// caller names as its own, so a caller works in virtual paths alone. Dropping
/// the value ends the watch.
pub struct Watch {
    /// The watcher of the operating system, which reports no change once it is
    /// dropped.
    #[expect(
        dead_code,
        reason = "the field is held for its drop alone, which ends the watch"
    )]
    watcher: RecommendedWatcher,
    /// Keeps the channel open when the watcher stops, so that a reader waits for
    /// the next change instead of spinning on a closed channel.
    #[expect(
        dead_code,
        reason = "the field is held for its drop alone, which keeps the channel open"
    )]
    sender: Sender<PathBuf>,
    /// The physical directory that the watch covers.
    directory: PathBuf,
    /// The virtual path that `directory` serves.
    path: VfsPath,
    /// The virtual path of the directory whose changes the watch drops.
    ignored: Option<VfsPath>,
    /// The physical paths that the operating system reported.
    changes: Receiver<PathBuf>,
}

impl Watch {
    /// Watches the physical `directory` that serves the virtual `path`.
    ///
    /// # Errors
    ///
    /// Returns the error of the operating system when `directory` does not read
    /// as a directory, and when the operating system cannot watch it.
    pub(crate) fn new(path: VfsPath, directory: &Path) -> io::Result<Self> {
        let directory = fs::canonicalize(directory)?;
        let (sender, changes) = channel();
        let report = sender.clone();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                let Ok(event) = event else {
                    return;
                };
                if matches!(event.kind, EventKind::Access(_)) {
                    // A read changes nothing, so it is no change of the project.
                    return;
                }
                for change in event.paths {
                    let _ = report.send(change);
                }
            })
            .map_err(io::Error::other)?;
        watcher
            .watch(&directory, RecursiveMode::Recursive)
            .map_err(io::Error::other)?;

        Ok(Self {
            watcher,
            sender,
            directory,
            path,
            ignored: None,
            changes,
        })
    }

    /// Drops every change below the virtual `directory`.
    ///
    /// The caller names the directory that its own writes reach, so a change
    /// that the caller made is no change of the project.
    #[must_use]
    pub fn ignoring(mut self, directory: &VfsPath) -> Self {
        self.ignored = Some(directory.clone());
        self
    }

    /// Blocks until a change arrives below the watched directory, and returns
    /// the virtual path of the change.
    ///
    /// A path that no virtual path serves is no change of the project, and a
    /// path below the ignored directory is no change of the project either, so
    /// the call skips it and waits for the next change. It therefore answers a
    /// change and never nothing.
    pub fn next(&self) -> VfsPath {
        loop {
            if let Some(path) = self.next_within(WINDOW) {
                return path;
            }
        }
    }

    /// Waits `timeout` for a change below the watched directory, and returns the
    /// virtual path of the first change that no wait covered.
    ///
    /// A path that no virtual path serves and a path below the ignored directory
    /// are not changes, so the call skips them and keeps waiting within the same
    /// window. `None` means only that the window expired with no change.
    pub fn next_within(&self, timeout: Duration) -> Option<VfsPath> {
        let deadline = Instant::now().checked_add(timeout)?;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.changes.recv_timeout(left) {
                Ok(change) => {
                    if let Some(path) = self.virtual_path(&change) {
                        return Some(path);
                    }
                }
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// Returns the virtual path that `change` names, or `None` when it lies
    /// outside the watched directory or spells a component that a virtual path
    /// does not hold.
    fn virtual_path(&self, change: &Path) -> Option<VfsPath> {
        let physical = physical(change)?;
        let relative = physical.strip_prefix(&self.directory).ok()?;
        let mut text = self.path.as_str().to_owned();
        for component in relative.components() {
            let Component::Normal(name) = component else {
                return None;
            };
            if !text.ends_with('/') {
                text.push('/');
            }
            text.push_str(name.to_str()?);
        }
        let path = VfsPath::new(text).ok()?;
        if self
            .ignored
            .as_ref()
            .is_some_and(|ignored| under(ignored, &path))
        {
            return None;
        }
        Some(path)
    }
}

/// Returns whether `path` lies at or below `root`.
fn under(root: &VfsPath, path: &VfsPath) -> bool {
    let Some(rest) = path.as_str().strip_prefix(root.as_str()) else {
        return false;
    };
    rest.is_empty() || rest.starts_with('/')
}

impl fmt::Debug for Watch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Watch")
            .field("path", &self.path)
            .finish()
    }
}

/// Returns the physical path that the source names for `change`, which is the
/// canonical path of the file, or of its directory when the file no longer lies
/// there.
fn physical(change: &Path) -> Option<PathBuf> {
    if let Ok(path) = fs::canonicalize(change) {
        return Some(path);
    }
    let name = change.file_name()?;
    let directory = fs::canonicalize(change.parent()?).ok()?;
    Some(directory.join(name))
}
