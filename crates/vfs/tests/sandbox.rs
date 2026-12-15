// SPDX-License-Identifier: GPL-3.0-or-later

mod common;

use std::{fs, io, path::Path, sync::Arc};

use bytes::Bytes;
use common::{kind, memory_source, mount_at, symlink_dir, symlink_file};
use vfs::{Mount, RelPath, Source, Vfs, VfsPath};

/// A VFS that serves `root` at `/assets`.
fn assets(root: &Path) -> Vfs {
    common::vfs_with(vec![Mount::dir("/assets", root).unwrap()])
}

fn path(value: &str) -> VfsPath {
    VfsPath::new(value).unwrap()
}

#[test]
fn a_file_inside_the_root_loads() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("a.txt"), b"alpha").unwrap();

    let vfs = assets(root.path());

    assert_eq!(
        vfs.load(&path("/assets/a.txt")).unwrap(),
        Bytes::from_static(b"alpha")
    );
}

#[test]
fn a_symlink_that_names_a_file_inside_the_root_loads() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("real")).unwrap();
    fs::write(root.path().join("real/a.txt"), b"inside").unwrap();
    symlink_file(root.path().join("real/a.txt"), root.path().join("link"));
    symlink_dir(root.path().join("real"), root.path().join("linked"));

    let vfs = assets(root.path());

    assert_eq!(
        vfs.load(&path("/assets/link")).unwrap(),
        Bytes::from_static(b"inside")
    );
    assert_eq!(
        vfs.load(&path("/assets/linked/a.txt")).unwrap(),
        Bytes::from_static(b"inside")
    );
}

#[test]
fn an_absolute_symlink_that_leaves_the_root_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), b"secret").unwrap();
    symlink_file(outside.path().join("secret"), root.path().join("link"));
    symlink_dir(outside.path(), root.path().join("linked-dir"));

    let vfs = assets(root.path());

    assert_eq!(
        kind(vfs.load(&path("/assets/link"))),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(vfs.load(&path("/assets/linked-dir/secret"))),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(vfs.save(&path("/assets/link"), b"written")),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(vfs.save(&path("/assets/linked-dir/new"), b"written")),
        io::ErrorKind::PermissionDenied
    );

    assert_eq!(
        fs::read(outside.path().join("secret")).unwrap(),
        b"secret",
        "nothing outside the root is written"
    );
    assert_eq!(
        fs::read_dir(outside.path()).unwrap().count(),
        1,
        "no file appears outside the root"
    );

    let escaping: Vec<_> = vfs
        .read_dir(&path("/assets"))
        .unwrap()
        .into_iter()
        .filter(|entry| entry.name == "link")
        .map(|entry| entry.is_dir)
        .collect();
    assert_eq!(
        escaping,
        [false],
        "a listing still reports an escaping link as a file"
    );
}

#[test]
fn a_relative_symlink_that_climbs_out_of_the_root_is_refused() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("root");
    let outside = parent.path().join("outside");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("secret"), b"secret").unwrap();
    symlink_file(
        Path::new("..").join("outside").join("secret"),
        root.join("climb"),
    );

    let vfs = assets(&root);

    assert_eq!(
        kind(vfs.load(&path("/assets/climb"))),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(vfs.save(&path("/assets/climb"), b"written")),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        fs::read(outside.join("secret")).unwrap(),
        b"secret",
        "nothing outside the root is written"
    );
}

#[test]
fn a_symlink_chain_that_ends_outside_the_root_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), b"secret").unwrap();
    symlink_file(root.path().join("middle"), root.path().join("first"));
    symlink_file(outside.path().join("secret"), root.path().join("middle"));

    let vfs = assets(root.path());

    assert_eq!(
        kind(vfs.load(&path("/assets/first"))),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(vfs.load(&path("/assets/middle"))),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn a_dangling_symlink_is_not_found() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("kept.txt"), b"kept").unwrap();
    symlink_file(root.path().join("missing"), root.path().join("dangling"));

    let vfs = assets(root.path());

    assert_eq!(
        kind(vfs.load(&path("/assets/dangling"))),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        vfs.load(&path("/assets/kept.txt")).unwrap(),
        Bytes::from_static(b"kept"),
        "the dangling link does not stop a load of its neighbour"
    );

    let entries: Vec<_> = vfs
        .read_dir(&path("/assets"))
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    assert_eq!(
        entries,
        [
            ("dangling".to_owned(), false),
            ("kept.txt".to_owned(), false)
        ],
        "a listing reports a dangling link as a file"
    );
}

#[test]
fn a_save_to_a_dangling_symlink_replaces_the_link_and_spares_the_outside() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("kept"), b"kept").unwrap();
    symlink_file(outside.path().join("missing"), root.path().join("dangling"));

    let vfs = assets(root.path());

    assert_eq!(
        kind(vfs.load(&path("/assets/dangling"))),
        io::ErrorKind::NotFound,
        "a load of a dangling link names nothing"
    );

    vfs.save(&path("/assets/dangling"), b"written").unwrap();

    assert!(
        !fs::symlink_metadata(root.path().join("dangling"))
            .unwrap()
            .is_symlink(),
        "the save replaces the link with a regular file"
    );
    assert_eq!(
        vfs.load(&path("/assets/dangling")).unwrap(),
        Bytes::from_static(b"written"),
        "the replacement is a file inside the root"
    );

    assert!(
        !outside.path().join("missing").exists(),
        "the link target is not created"
    );
    assert_eq!(
        fs::read_dir(outside.path()).unwrap().count(),
        1,
        "no file appears outside the root"
    );
    assert_eq!(
        fs::read(outside.path().join("kept")).unwrap(),
        b"kept",
        "nothing outside the root is written"
    );
}

#[test]
fn a_deferred_source_answers_not_found_before_its_first_write_and_refuses_an_escape_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("saves");
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), b"secret").unwrap();

    let vfs = common::vfs_with(vec![Mount::project_dir("/saves", &root).unwrap()]);

    assert_eq!(
        kind(vfs.load(&path("/saves/a.txt"))),
        io::ErrorKind::NotFound
    );
    assert!(
        !root.exists(),
        "a deferred source creates nothing before its first write"
    );

    vfs.save(&path("/saves/deep/a.txt"), b"a").unwrap();
    assert_eq!(
        vfs.load(&path("/saves/deep/a.txt")).unwrap(),
        Bytes::from_static(b"a")
    );

    symlink_file(outside.path().join("secret"), root.join("link"));
    assert_eq!(
        kind(vfs.load(&path("/saves/link"))),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(vfs.save(&path("/saves/link"), b"written")),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        fs::read(outside.path().join("secret")).unwrap(),
        b"secret",
        "nothing outside the root is written"
    );
}

#[test]
fn a_refused_path_stops_the_read_walk_and_lets_the_write_walk_continue() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), b"secret").unwrap();
    symlink_file(outside.path().join("secret"), root.path().join("a.txt"));
    let behind = memory_source(&[("a.txt", "behind")]);

    let vfs = common::vfs_with(vec![
        Mount::dir("/assets", root.path()).unwrap(),
        mount_at("/assets", Arc::clone(&behind) as Arc<dyn Source>),
    ]);

    assert_eq!(
        kind(vfs.load(&path("/assets/a.txt"))),
        io::ErrorKind::PermissionDenied,
        "a refusal is not a miss, so the read walk stops"
    );
    assert_eq!(
        behind.read(&RelPath::new("a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"behind"),
        "the source behind the refusing one is never asked"
    );

    vfs.save(&path("/assets/a.txt"), b"written").unwrap();
    assert_eq!(
        behind.read(&RelPath::new("a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"written"),
        "a refusal to write is not a refusal to take the change, so the write walk continues"
    );
    assert_eq!(
        fs::read(outside.path().join("secret")).unwrap(),
        b"secret",
        "nothing outside the root is written"
    );
}
