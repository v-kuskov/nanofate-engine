// SPDX-License-Identifier: GPL-3.0-or-later

//! The physical directory that a directory source backs, and the directory that a
//! writer creates through the VFS.

use std::{fs, io, sync::Arc};

use vfs::{DirSource, MemorySource, Mount, MountPoint, Vfs, VfsPath};

/// A VFS whose root is the physical directory `root`.
fn vfs_over(root: &std::path::Path) -> Vfs {
    let source = DirSource::writable(root).expect("the directory opens");
    let mut builder = Vfs::builder("vfs-tests", "vfs-tests").expect("the builder holds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the mount point holds"),
        sources: vec![Arc::new(source)],
    });
    builder.build()
}

/// A VFS whose root is an in-memory source.
fn memory_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("vfs-tests", "vfs-tests").expect("the builder holds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the mount point holds"),
        sources: vec![source],
    });
    builder.build()
}

/// Returns the kind of the error that `result` carries.
fn kind<T>(result: io::Result<T>) -> io::ErrorKind {
    match result {
        Ok(_) => panic!("the operation was expected to fail"),
        Err(error) => error.kind(),
    }
}

#[test]
fn a_directory_source_names_the_directory_that_backs_a_path() {
    let root = tempfile::tempdir().expect("the directory holds");
    let root = fs::canonicalize(root.path()).expect("the directory resolves");
    let vfs = vfs_over(&root);

    assert_eq!(
        vfs.directory(&VfsPath::new("/").expect("the path holds")),
        Some(root.clone()),
        "the root of the source backs the root of the VFS"
    );
    assert_eq!(
        vfs.directory(&VfsPath::new("/assets/level1/sky").expect("the path holds")),
        Some(root.join("assets/level1/sky")),
        "a path below the source names its directory, whether or not it exists"
    );
}

#[test]
fn a_writer_creates_a_directory_through_the_vfs() {
    let root = tempfile::tempdir().expect("the directory holds");
    let vfs = vfs_over(root.path());

    vfs.create_dir(&VfsPath::new("/assets/level1/sky").expect("the path holds"))
        .expect("the directory creates");

    assert!(
        root.path().join("assets/level1/sky").is_dir(),
        "the VFS creates the directory and every directory above it"
    );
}

#[test]
fn a_memory_source_holds_no_directory_and_creates_none() {
    let vfs = memory_vfs();

    assert_eq!(
        vfs.directory(&VfsPath::new("/assets/sky").expect("the path holds")),
        None,
        "an in-memory source holds no physical directory"
    );
    assert_eq!(
        kind(vfs.create_dir(&VfsPath::new("/assets/sky").expect("the path holds"))),
        io::ErrorKind::PermissionDenied,
        "an in-memory source creates no directory"
    );
}
