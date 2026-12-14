// SPDX-License-Identifier: GPL-3.0-or-later

//! The watch that a caller reaches through the VFS: the changes that the
//! operating system reports below one physical directory, each as the virtual
//! path that serves it.

use std::{fs, path::Path, sync::Arc, time::Duration};

use vfs::{DirSource, Mount, MountPoint, Vfs, VfsPath, Watch};

/// How long a test waits for the operating system to report a change.
const DEADLINE: Duration = Duration::from_secs(10);

/// The window in which a test expects no change at all.
const QUIET: Duration = Duration::from_millis(500);

/// A VFS whose root is the physical directory `root`.
fn vfs_over(root: &Path) -> Vfs {
    let source = DirSource::writable(root).expect("the directory opens");
    let mut builder = Vfs::builder("vfs-tests", "vfs-tests").expect("the builder holds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the mount point holds"),
        sources: vec![Arc::new(source)],
    });
    builder.build()
}

/// A watch on the root of `vfs`.
fn watch(vfs: &Vfs) -> Watch {
    vfs.watch(&VfsPath::new("/").expect("the root holds"))
        .expect("the root is watched")
}

/// Returns the change that the watch reports within the deadline.
fn next(watch: &Watch) -> VfsPath {
    watch
        .next_within(DEADLINE)
        .expect("the operating system reports the change")
}

#[test]
fn a_created_file_is_a_change() {
    let root = tempfile::tempdir().expect("the directory holds");
    let vfs = vfs_over(root.path());
    let watch = watch(&vfs);

    fs::write(root.path().join("created.txt"), b"one").expect("the file is written");

    assert_eq!(
        next(&watch).as_str(),
        "/created.txt",
        "the watch reports the virtual path of the file that the project gained"
    );
}

#[test]
fn a_modified_file_is_a_change() {
    let root = tempfile::tempdir().expect("the directory holds");
    let path = root.path().join("modified.txt");
    fs::write(&path, b"one").expect("the file is written");
    let vfs = vfs_over(root.path());
    let watch = watch(&vfs);

    fs::write(&path, b"two").expect("the file is written");

    assert_eq!(
        next(&watch).as_str(),
        "/modified.txt",
        "the watch reports the virtual path of the file that the project changed"
    );
}

#[test]
fn a_deleted_file_is_a_change() {
    let root = tempfile::tempdir().expect("the directory holds");
    let path = root.path().join("deleted.txt");
    fs::write(&path, b"one").expect("the file is written");
    let vfs = vfs_over(root.path());
    let watch = watch(&vfs);

    fs::remove_file(&path).expect("the file is removed");

    assert_eq!(
        next(&watch).as_str(),
        "/deleted.txt",
        "the watch reports the virtual path of the file that the project lost"
    );
}

#[test]
fn a_change_under_the_ignored_directory_is_no_change() {
    let root = tempfile::tempdir().expect("the directory holds");
    fs::create_dir(root.path().join("output")).expect("the directory is created");
    let vfs = vfs_over(root.path());
    let watch = watch(&vfs).ignoring(&VfsPath::new("/output").expect("the path holds"));

    fs::write(root.path().join("output/ignored.txt"), b"one").expect("the file is written");
    assert_eq!(
        watch.next_within(QUIET),
        None,
        "a change below the ignored directory is no change of the project"
    );

    fs::write(root.path().join("beside.txt"), b"two").expect("the file is written");
    assert_eq!(
        next(&watch).as_str(),
        "/beside.txt",
        "the watch reports a change beside the ignored directory"
    );
}

#[test]
fn a_path_that_no_virtual_path_serves_is_no_change() {
    let root = tempfile::tempdir().expect("the directory holds");
    let vfs = vfs_over(root.path());
    let watch = watch(&vfs);

    // The name holds a space, which a virtual path does not.
    fs::write(root.path().join("a b.txt"), b"one").expect("the file is written");
    assert_eq!(
        watch.next_within(QUIET),
        None,
        "a change that no virtual path serves is no change of the project"
    );

    fs::write(root.path().join("c.txt"), b"two").expect("the file is written");
    assert_eq!(
        next(&watch).as_str(),
        "/c.txt",
        "the watch waits for the next change that a virtual path serves"
    );
}
