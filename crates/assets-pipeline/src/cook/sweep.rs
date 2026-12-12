// SPDX-License-Identifier: GPL-3.0-or-later

//! The sweep of the Output Tree: the removal of every file that no form of a
//! Bundle of the plan names.

use std::{collections::BTreeSet, io};

use vfs::{Vfs, VfsPath};

use super::{CookError, path::child};

pub(super) struct Sweep<'a> {
    pub(super) vfs: &'a Vfs,
    pub(super) output_root: &'a VfsPath,
}

impl Sweep<'_> {
    /// Removes every file of the Output Tree whose path is not in `kept`.
    ///
    /// The file of every bundle of the plan is in `kept`, so a bundle that failed
    /// to cook keeps its file, and a config that left the project has no bundle in
    /// the plan, so its file goes. A kept path keeps every file below it too,
    /// because the Debug Bundle of a config is a directory that the plan names.
    ///
    /// The sweep removes files and leaves the directory that held a removed file
    /// in place.
    pub(super) fn sweep(&self, kept: &BTreeSet<VfsPath>) -> Vec<(VfsPath, CookError)> {
        let mut failures = Vec::new();
        self.directory(self.output_root, kept, &mut failures);
        failures
    }

    /// Removes every file below `directory` whose path is not in `kept`.
    fn directory(
        &self,
        directory: &VfsPath,
        kept: &BTreeSet<VfsPath>,
        failures: &mut Vec<(VfsPath, CookError)>,
    ) {
        if kept_below(directory, kept) {
            return;
        }

        let entries = match self.vfs.read_dir(directory) {
            Ok(entries) => entries,
            // A cook that wrote no file left no Output Tree to sweep.
            Err(error) if error.kind() == io::ErrorKind::NotFound => return,
            Err(error) => {
                failures.push((
                    directory.clone(),
                    CookError::List {
                        path: directory.clone(),
                        source: error,
                    },
                ));
                return;
            }
        };

        for entry in entries {
            let path = match child(directory, &entry.name) {
                Ok(path) => path,
                Err(error) => {
                    failures.push((directory.clone(), error));
                    continue;
                }
            };

            if entry.is_dir {
                self.directory(&path, kept, failures);
            } else if !kept.contains(&path)
                && let Err(error) = self.vfs.remove(&path)
            {
                failures.push((path.clone(), CookError::Remove { path, error }));
            }
        }
    }
}

/// Returns whether `path` is a path of `kept` or lies below one.
fn kept_below(path: &VfsPath, kept: &BTreeSet<VfsPath>) -> bool {
    kept.iter().any(|kept| {
        path.as_str()
            .strip_prefix(kept.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

#[cfg(test)]
mod tests {
    // ast-grep-ignore: no-raw-filesystem
    use std::{collections::BTreeSet, fs, sync::Arc};

    use vfs::{DirSource, Mount, MountPoint, Vfs, VfsPath};

    use super::Sweep;

    /// A VFS whose root is the physical directory `root`.
    ///
    /// A physical directory keeps a directory that holds no file, so a test over
    /// it observes a directory that the sweep left behind.
    fn vfs_over(root: &std::path::Path) -> Vfs {
        let source = DirSource::writable(root).expect("the directory opens");
        let mut builder =
            Vfs::builder("assets-pipeline-tests", "assets-pipeline").expect("the builder holds");
        builder.mount(Mount {
            point: MountPoint::new("/").expect("the mount point holds"),
            sources: vec![Arc::new(source)],
        });
        builder.build()
    }

    /// A file that no Bundle of the plan names goes, and the directory that held
    /// it stays, so a cook never removes a directory of the Output Tree.
    #[test]
    fn the_sweep_leaves_the_directory_that_held_a_removed_file() {
        let root = tempfile::tempdir().expect("the directory holds");
        fs::create_dir_all(root.path().join("assets/level1")).expect("the directory creates");
        fs::write(root.path().join("assets/level1/atlas.asset"), b"gone").expect("the file writes");
        fs::write(root.path().join("assets/kept.asset"), b"kept").expect("the file writes");
        let vfs = vfs_over(root.path());

        let output_root = VfsPath::new("/assets").expect("the path holds");
        let kept: BTreeSet<VfsPath> = [VfsPath::new("/assets/kept.asset").expect("the path holds")]
            .into_iter()
            .collect();

        let failures = Sweep {
            vfs: &vfs,
            output_root: &output_root,
        }
        .sweep(&kept);

        assert!(
            failures.is_empty(),
            "the sweep reports no failure: {failures:?}"
        );
        assert!(
            vfs.load(&VfsPath::new("/assets/kept.asset").expect("the path holds"))
                .is_ok(),
            "a file that the plan names stays"
        );
        assert!(
            vfs.load(&VfsPath::new("/assets/level1/atlas.asset").expect("the path holds"))
                .is_err(),
            "a file that no bundle of the plan names goes"
        );
        assert!(
            vfs.read_dir(&VfsPath::new("/assets/level1").expect("the path holds"))
                .expect("the directory that held the removed file stays")
                .is_empty(),
            "the sweep leaves the directory that held a removed file"
        );
    }
}
