mod common;

use std::io;

use bytes::Bytes;
use common::{kind, memory_source, mount_at, path_error, write_pack};
use vfs::{Mount, Vfs, VfsPath};

#[test]
fn a_first_registered_source_shadows_a_later_one() {
    let vfs = common::vfs_with(vec![
        mount_at(
            "/res",
            memory_source(&[("a.txt", "first"), ("only-first.txt", "first")]),
        ),
        mount_at("/res", memory_source(&[("a.txt", "second")])),
    ]);

    let first = vfs.load(&VfsPath::new("/res/a.txt").unwrap()).unwrap();
    assert_eq!(&first[..], b"first");

    let only_first = vfs
        .load(&VfsPath::new("/res/only-first.txt").unwrap())
        .unwrap();
    assert_eq!(&only_first[..], b"first");
}

#[test]
fn a_read_falls_through_to_the_next_source_at_the_point() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", memory_source(&[("a.txt", "first")])),
        mount_at(
            "/res",
            memory_source(&[("a.txt", "second"), ("b.txt", "second")]),
        ),
    ]);

    let shadowed = vfs.load(&VfsPath::new("/res/a.txt").unwrap()).unwrap();
    assert_eq!(&shadowed[..], b"first");

    let fallen = vfs.load(&VfsPath::new("/res/b.txt").unwrap()).unwrap();
    assert_eq!(&fallen[..], b"second");
}

#[test]
fn a_second_source_at_the_same_point_is_appended() {
    let mut builder = Vfs::builder("vfs-tests", "vfs-tests").unwrap();
    builder.mount(mount_at("/res", memory_source(&[("a.txt", "a")])));
    builder.mount(mount_at("/res", memory_source(&[("b.txt", "b")])));
    let vfs = builder.build();

    assert_eq!(
        vfs.load(&VfsPath::new("/res/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"a")
    );
    assert_eq!(
        vfs.load(&VfsPath::new("/res/b.txt").unwrap()).unwrap(),
        Bytes::from_static(b"b")
    );
}

#[test]
fn a_save_passes_through_a_pack_into_the_directory_behind_it() {
    let (_pack_dir, pack) = write_pack(&[("a.txt", b"pack".to_vec())]);
    let directory = tempfile::tempdir().unwrap();
    let vfs = common::vfs_with(vec![
        Mount::pack("/res", &pack).unwrap(),
        Mount::dir("/res", directory.path()).unwrap(),
    ]);
    let path = VfsPath::new("/res/a.txt").unwrap();

    vfs.save(&path, b"saved").unwrap();

    assert_eq!(
        std::fs::read(directory.path().join("a.txt")).unwrap(),
        b"saved"
    );
    assert_eq!(vfs.load(&path).unwrap(), Bytes::from_static(b"pack"));
}

#[test]
fn mount_points_match_only_at_component_boundaries() {
    let vfs = common::vfs_with(vec![mount_at("/res", memory_source(&[("a.txt", "a")]))]);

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
    let vfs = common::vfs_with(vec![mount_at("/res", memory_source(&[("a.txt", "a")]))]);

    let root = vfs.read_dir(&VfsPath::new("/").unwrap()).unwrap();
    let names: Vec<_> = root.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(
        names,
        ["cache", "res", "user"],
        "the default endpoints and the mounted point all appear"
    );
    assert!(root.iter().all(|entry| entry.is_dir));
    assert!(root.iter().all(|entry| !entry.is_symlink));
}

#[test]
fn nested_mount_points_appear_in_the_parent_listing() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", memory_source(&[("a.txt", "a")])),
        mount_at("/res/deep", memory_source(&[("b.txt", "b")])),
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
    assert_eq!(names, ["cache", "res", "user"]);

    let data = vfs.load(&VfsPath::new("/res/deep/b.txt").unwrap()).unwrap();
    assert_eq!(&data[..], b"b");
}

#[test]
fn a_listing_merges_the_entries_of_every_source_at_the_point() {
    let vfs = common::vfs_with(vec![
        mount_at(
            "/res",
            memory_source(&[("a.txt", "a"), ("dir/child.txt", "child")]),
        ),
        mount_at("/res", memory_source(&[("b.txt", "b"), ("dir", "file")])),
    ]);

    let entries: Vec<_> = vfs
        .read_dir(&VfsPath::new("/res").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    assert_eq!(
        entries,
        [
            ("a.txt".to_owned(), false),
            ("b.txt".to_owned(), false),
            ("dir".to_owned(), true),
        ],
        "every source contributes, and the first source that has an entry gives its kind"
    );
}

#[test]
fn a_root_mount_serves_the_root_path() {
    let vfs = common::vfs_with(vec![mount_at("/", memory_source(&[("root.txt", "root")]))]);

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
    assert_eq!(names, ["cache", "root.txt", "user"]);
}

#[test]
fn mount_helpers_reject_missing_paths_and_invalid_points() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        kind(Mount::pack("/pack", dir.path().join("missing.pak"))),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(Mount::dir("/dir", dir.path().join("missing"))),
        io::ErrorKind::NotFound
    );
    let error = Mount::dir("dir", dir.path()).expect_err("an invalid mount point is rejected");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(path_error(&error), Some(&vfs::PathError::NotAbsolute));
}
