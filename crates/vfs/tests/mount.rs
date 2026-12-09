mod common;

use std::{io, sync::Arc, thread};

use bytes::Bytes;
use common::{kind, memory_source, mount_at, path_error, write_pack};
use vfs::{Compression, Mount, MountPoint, Vfs, VfsPath};

#[test]
fn a_higher_priority_mount_shadows_a_lower_one() {
    let vfs = common::vfs_with(vec![
        mount_at(
            "/res",
            0,
            memory_source(&[("a.txt", "low"), ("only-low.txt", "low")]),
        ),
        mount_at("/res", 10, memory_source(&[("a.txt", "high")])),
    ]);

    let high = vfs.load(&VfsPath::new("/res/a.txt").unwrap()).unwrap();
    assert_eq!(&high[..], b"high");

    let only_low = vfs
        .load(&VfsPath::new("/res/only-low.txt").unwrap())
        .unwrap();
    assert_eq!(&only_low[..], b"low");
}

#[test]
fn mount_points_match_only_at_component_boundaries() {
    let vfs = common::vfs_with(vec![mount_at("/res", 0, memory_source(&[("a.txt", "a")]))]);

    assert!(
        vfs.load(&VfsPath::new("/res/a.txt").unwrap()).is_ok(),
        "a mount point covers the paths below it"
    );
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/resource/a.txt").unwrap())),
        io::ErrorKind::NotFound
    );
}

#[test]
fn mount_points_appear_in_directory_listings() {
    let vfs = common::vfs_with(vec![mount_at("/res", 0, memory_source(&[("a.txt", "a")]))]);

    let root = vfs.read_dir(&VfsPath::new("/").unwrap()).unwrap();
    assert_eq!(root.len(), 1);
    assert_eq!(root[0].name, "res");
    assert!(root[0].is_dir);
}

#[test]
fn nested_mount_points_appear_in_the_parent_listing() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", 0, memory_source(&[("a.txt", "a")])),
        mount_at("/res/deep", 0, memory_source(&[("b.txt", "b")])),
    ]);

    let names: Vec<_> = vfs
        .read_dir(&VfsPath::new("/res").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    assert_eq!(
        names,
        [("a.txt".to_owned(), false), ("deep".to_owned(), true)]
    );

    let names: Vec<_> = vfs
        .read_dir(&VfsPath::new("/").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["res"]);

    let data = vfs.load(&VfsPath::new("/res/deep/b.txt").unwrap()).unwrap();
    assert_eq!(&data[..], b"b");
}

#[test]
fn a_duplicate_mount_point_and_priority_is_rejected() {
    let mut builder = Vfs::builder();
    builder
        .mount(mount_at("/res", 0, memory_source(&[])))
        .unwrap();
    assert_eq!(
        kind(builder.mount(mount_at("/res", 0, memory_source(&[])))),
        io::ErrorKind::AlreadyExists
    );
    builder
        .mount(mount_at("/res", 1, memory_source(&[])))
        .unwrap();

    let vfs = builder.build();
    assert_eq!(
        kind(vfs.mount(mount_at("/res", 0, memory_source(&[])))),
        io::ErrorKind::AlreadyExists
    );
}

#[test]
fn runtime_unmount_removes_a_mount() {
    let vfs = common::vfs_with(vec![mount_at("/res", 0, memory_source(&[("a.txt", "a")]))]);
    let path = VfsPath::new("/res/a.txt").unwrap();

    assert_eq!(vfs.load(&path).unwrap(), Bytes::from_static(b"a"));

    vfs.unmount(&MountPoint::new("/res").unwrap(), 0).unwrap();
    assert_eq!(kind(vfs.load(&path)), io::ErrorKind::NotFound);
    assert_eq!(
        kind(vfs.unmount(&MountPoint::new("/res").unwrap(), 0)),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(vfs.unmount(&MountPoint::new("/res").unwrap(), 1)),
        io::ErrorKind::NotFound
    );
}

#[test]
fn concurrent_mounts_do_not_lose_updates() {
    let vfs = Arc::new(Vfs::builder().build());
    let first = memory_source(&[("a", "a")]);
    let second = memory_source(&[("b", "b")]);

    thread::scope(|scope| {
        let first_vfs = Arc::clone(&vfs);
        let first_source = Arc::clone(&first);
        scope.spawn(move || {
            first_vfs.mount(mount_at("/a", 0, first_source)).unwrap();
        });
        let second_vfs = Arc::clone(&vfs);
        let second_source = Arc::clone(&second);
        scope.spawn(move || {
            second_vfs.mount(mount_at("/b", 0, second_source)).unwrap();
        });
    });

    assert_eq!(
        vfs.load(&VfsPath::new("/a/a").unwrap()).unwrap(),
        Bytes::from_static(b"a")
    );
    assert_eq!(
        vfs.load(&VfsPath::new("/b/b").unwrap()).unwrap(),
        Bytes::from_static(b"b")
    );
}

#[test]
fn a_root_mount_serves_the_root_path() {
    let vfs = common::vfs_with(vec![mount_at(
        "/",
        0,
        memory_source(&[("root.txt", "root")]),
    )]);

    assert_eq!(
        vfs.load(&VfsPath::new("/root.txt").unwrap()).unwrap(),
        Bytes::from_static(b"root")
    );
    let names: Vec<_> = vfs
        .read_dir(&VfsPath::new("/").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["root.txt"]);
}

#[test]
fn a_writable_mount_requires_a_writable_source() {
    let (_dir, path) = write_pack(&[("a", b"a".to_vec(), Compression::Stored)]);

    let mut builder = Vfs::builder();
    assert_eq!(
        kind(builder.mount(Mount::pack("/pack", &path, 0).unwrap().writable(true))),
        io::ErrorKind::InvalidInput
    );
}

#[test]
fn save_uses_only_the_highest_precedence_mount() {
    let (_pack_dir, pack_path) = write_pack(&[("a.txt", b"pack".to_vec(), Compression::Stored)]);
    let data_dir = tempfile::tempdir().unwrap();
    let vfs = common::vfs_with(vec![
        Mount::pack("/res", &pack_path, 10).unwrap(),
        Mount::dir("/res", data_dir.path(), 0)
            .unwrap()
            .writable(true),
    ]);

    assert_eq!(
        kind(vfs.save(&VfsPath::new("/res/a.txt").unwrap(), b"new")),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn mount_pack_adds_a_pack_at_runtime() {
    let (_dir, path) = write_pack(&[("a.txt", b"runtime".to_vec(), Compression::Stored)]);
    let vfs = Vfs::builder().build();

    vfs.mount_pack("/res", &path, 0).unwrap();

    assert_eq!(
        vfs.load(&VfsPath::new("/res/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"runtime")
    );
}

#[test]
fn mount_helpers_reject_missing_paths_and_invalid_points() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        kind(Mount::pack("/pack", dir.path().join("missing.pak"), 0)),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(Mount::dir("/dir", dir.path().join("missing"), 0)),
        io::ErrorKind::NotFound
    );
    let error = Mount::dir("dir", dir.path(), 0).expect_err("an invalid mount point is rejected");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(path_error(&error), Some(&vfs::PathError::NotAbsolute));
}
