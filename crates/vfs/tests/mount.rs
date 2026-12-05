mod common;

use std::{sync::Arc, thread};

use bytes::Bytes;
use common::{driver, memory_source, mount_at, write_pack};
use vfs::{Compression, Mount, MountPoint, PackOptions, Vfs, VfsError, VfsPath};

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
    let driver = driver();

    let high = driver
        .block_on(vfs.load(&VfsPath::new("/res/a.txt").unwrap()))
        .unwrap();
    assert_eq!(&high[..], b"high");

    let only_low = driver
        .block_on(vfs.load(&VfsPath::new("/res/only-low.txt").unwrap()))
        .unwrap();
    assert_eq!(&only_low[..], b"low");
}

#[test]
fn mount_points_match_only_at_component_boundaries() {
    let vfs = common::vfs_with(vec![mount_at("/res", 0, memory_source(&[("a.txt", "a")]))]);
    let driver = driver();

    assert!(
        driver
            .block_on(vfs.exists(&VfsPath::new("/res/a.txt").unwrap()))
            .unwrap()
    );
    assert!(
        !driver
            .block_on(vfs.exists(&VfsPath::new("/resource/a.txt").unwrap()))
            .unwrap()
    );
}

#[test]
fn mount_points_appear_in_directory_listings() {
    let vfs = common::vfs_with(vec![mount_at("/res", 0, memory_source(&[("a.txt", "a")]))]);
    let driver = driver();

    let root = driver
        .block_on(vfs.read_dir(&VfsPath::new("/").unwrap()))
        .unwrap();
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
    let driver = driver();

    let names: Vec<_> = driver
        .block_on(vfs.read_dir(&VfsPath::new("/res").unwrap()))
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    assert_eq!(
        names,
        [("a.txt".to_owned(), false), ("deep".to_owned(), true)]
    );

    let names: Vec<_> = driver
        .block_on(vfs.read_dir(&VfsPath::new("/").unwrap()))
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["res"]);

    let data = driver
        .block_on(vfs.load(&VfsPath::new("/res/deep/b.txt").unwrap()))
        .unwrap();
    assert_eq!(&data[..], b"b");
}

#[test]
fn a_duplicate_mount_point_and_priority_is_rejected() {
    let mut builder = Vfs::builder(common::executor());
    builder
        .mount(mount_at("/res", 0, memory_source(&[])))
        .unwrap();
    assert!(matches!(
        builder.mount(mount_at("/res", 0, memory_source(&[]))),
        Err(VfsError::AlreadyExists)
    ));
    builder
        .mount(mount_at("/res", 1, memory_source(&[])))
        .unwrap();

    let vfs = builder.build();
    assert!(matches!(
        vfs.mount(mount_at("/res", 0, memory_source(&[]))),
        Err(VfsError::AlreadyExists)
    ));
}

#[test]
fn runtime_unmount_removes_a_mount() {
    let vfs = common::vfs_with(vec![mount_at("/res", 0, memory_source(&[("a.txt", "a")]))]);
    let driver = driver();
    let path = VfsPath::new("/res/a.txt").unwrap();

    assert_eq!(
        driver.block_on(vfs.load(&path)).unwrap(),
        Bytes::from_static(b"a")
    );

    vfs.unmount(&MountPoint::new("/res").unwrap(), 0).unwrap();
    assert!(matches!(
        driver.block_on(vfs.load(&path)),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        vfs.unmount(&MountPoint::new("/res").unwrap(), 0),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        vfs.unmount(&MountPoint::new("/res").unwrap(), 1),
        Err(VfsError::NotFound)
    ));
}

#[test]
fn an_open_file_survives_unmount() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
        0,
        memory_source(&[("a.txt", "data")]),
    )]);
    let driver = driver();

    let mut file = driver
        .block_on(vfs.open(&VfsPath::new("/res/a.txt").unwrap()))
        .unwrap();
    vfs.unmount(&MountPoint::new("/res").unwrap(), 0).unwrap();

    assert_eq!(
        driver.block_on(file.read_chunk()).unwrap().unwrap(),
        Bytes::from_static(b"data")
    );
}

#[test]
fn concurrent_mounts_do_not_lose_updates() {
    let vfs = Arc::new(Vfs::builder(common::executor()).build());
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

    let driver = driver();
    assert_eq!(
        driver
            .block_on(vfs.load(&VfsPath::new("/a/a").unwrap()))
            .unwrap(),
        Bytes::from_static(b"a")
    );
    assert_eq!(
        driver
            .block_on(vfs.load(&VfsPath::new("/b/b").unwrap()))
            .unwrap(),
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
    let driver = driver();

    assert_eq!(
        driver
            .block_on(vfs.load(&VfsPath::new("/root.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"root")
    );
    let names: Vec<_> = driver
        .block_on(vfs.read_dir(&VfsPath::new("/").unwrap()))
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["root.txt"]);
}

#[test]
fn a_writable_mount_requires_a_writable_source() {
    let (_dir, path) = write_pack(
        &[("a", b"a".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );

    let mut builder = Vfs::builder(common::executor());
    assert!(matches!(
        builder.mount(Mount::pack("/pack", &path, 0).unwrap().writable(true)),
        Err(VfsError::Config(_))
    ));
}

#[test]
fn save_uses_only_the_highest_precedence_mount() {
    let (_pack_dir, pack_path) = write_pack(
        &[("a.txt", b"pack".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );
    let data_dir = tempfile::tempdir().unwrap();
    let vfs = common::vfs_with(vec![
        Mount::pack("/res", &pack_path, 10).unwrap(),
        Mount::dir("/res", data_dir.path(), 0)
            .unwrap()
            .writable(true),
    ]);

    assert!(matches!(
        driver().block_on(vfs.save(
            &VfsPath::new("/res/a.txt").unwrap(),
            Bytes::from_static(b"new")
        )),
        Err(VfsError::ReadOnly)
    ));
}

#[test]
fn mount_pack_adds_a_pack_at_runtime() {
    let (_dir, path) = write_pack(
        &[("a.txt", b"runtime".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );
    let vfs = Vfs::builder(common::executor()).build();
    let driver = driver();

    driver.block_on(vfs.mount_pack("/res", &path, 0)).unwrap();

    assert_eq!(
        driver
            .block_on(vfs.load(&VfsPath::new("/res/a.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"runtime")
    );
}

#[test]
fn mount_helpers_reject_missing_paths_and_invalid_points() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        Mount::pack("/pack", dir.path().join("missing.pak"), 0),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        Mount::dir("/dir", dir.path().join("missing"), 0),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        Mount::dir("dir", dir.path(), 0),
        Err(VfsError::InvalidPath(vfs::PathError::NotAbsolute))
    ));
}
