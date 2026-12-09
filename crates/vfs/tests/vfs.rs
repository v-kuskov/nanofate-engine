mod common;

use std::{io, sync::Arc, thread};

use bytes::Bytes;
use common::{
    BrokenWriteSource, FailingSource, PanickingSource, ThreadRecordingSource, kind, memory_source,
    mount_at,
};
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

#[test]
fn load_reads_a_file_through_the_mount_table() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
        0,
        memory_source(&[("a.txt", "alpha")]),
    )]);

    assert_eq!(
        vfs.load(&VfsPath::new("/res/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"alpha")
    );
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/res/missing").unwrap())),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/res").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/other/a.txt").unwrap())),
        io::ErrorKind::NotFound
    );
}

#[test]
fn load_returns_a_large_file() {
    let data: Vec<u8> = (0..600_000).map(|index| (index % 253) as u8).collect();
    let source = memory_source(&[("dir/child.txt", "child")]);
    source.insert("big.bin", data.clone()).unwrap();
    let vfs = common::vfs_with(vec![mount_at("/res", 0, source)]);

    assert_eq!(
        vfs.load(&VfsPath::new("/res/big.bin").unwrap()).unwrap(),
        Bytes::from(data)
    );
}

#[test]
fn load_returns_an_empty_file() {
    let vfs = common::vfs_with(vec![mount_at("/res", 0, memory_source(&[("empty", "")]))]);

    assert_eq!(
        vfs.load(&VfsPath::new("/res/empty").unwrap()).unwrap(),
        Bytes::new()
    );
}

#[test]
fn load_rejects_directories() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
        0,
        memory_source(&[("dir/child.txt", "child")]),
    )]);

    assert_eq!(
        kind(vfs.load(&VfsPath::new("/res").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/res/dir").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/res/missing").unwrap())),
        io::ErrorKind::NotFound
    );
}

#[test]
fn read_dir_lists_a_directory_and_rejects_files() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
        0,
        memory_source(&[("file.txt", "abc"), ("dir/child.txt", "child")]),
    )]);

    let names: Vec<_> = vfs
        .read_dir(&VfsPath::new("/res").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    assert_eq!(
        names,
        [("dir".to_owned(), true), ("file.txt".to_owned(), false)]
    );

    assert_eq!(
        kind(vfs.read_dir(&VfsPath::new("/res/file.txt").unwrap())),
        io::ErrorKind::NotADirectory
    );
    assert_eq!(
        kind(vfs.read_dir(&VfsPath::new("/res/missing").unwrap())),
        io::ErrorKind::NotFound
    );
}

#[test]
fn read_dir_merges_mounts_at_the_same_point() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", 10, memory_source(&[("a/b", "b")])),
        mount_at("/res", 0, memory_source(&[("a", "file")])),
    ]);

    let names: Vec<_> = vfs
        .read_dir(&VfsPath::new("/res/a").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["b"]);
}

#[test]
fn read_dir_rejects_a_directory_that_a_mount_shadows_with_a_file() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", 10, memory_source(&[("a", "file")])),
        mount_at("/res", 0, memory_source(&[("a/b", "b")])),
    ]);

    assert_eq!(
        kind(vfs.read_dir(&VfsPath::new("/res/a").unwrap())),
        io::ErrorKind::NotADirectory
    );
}

#[test]
fn read_dir_takes_the_entry_kind_from_the_highest_mount() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", 10, memory_source(&[("a", "file")])),
        mount_at("/res", 0, memory_source(&[("a/b", "b")])),
    ]);

    let entries = vfs.read_dir(&VfsPath::new("/res").unwrap()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "a");
    assert!(!entries[0].is_dir);
}

#[test]
fn save_writes_through_a_writable_mount() {
    let source = Arc::new(MemorySource::new());
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/user").unwrap(),
        source: source.clone(),
        priority: 0,
        writable: true,
    }]);

    vfs.save(&VfsPath::new("/user/sub/a.txt").unwrap(), b"data")
        .unwrap();

    assert_eq!(
        vfs.load(&VfsPath::new("/user/sub/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"data")
    );
    let entries = vfs.read_dir(&VfsPath::new("/user").unwrap()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "sub");
    assert!(entries[0].is_dir);
}

#[test]
fn save_overwrites_and_rejects_invalid_targets() {
    let source = Arc::new(MemorySource::new());
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/user").unwrap(),
        source: source.clone(),
        priority: 0,
        writable: true,
    }]);
    let path = VfsPath::new("/user/a.txt").unwrap();

    vfs.save(&path, b"one").unwrap();
    vfs.save(&path, b"two").unwrap();
    assert_eq!(vfs.load(&path).unwrap(), Bytes::from_static(b"two"));

    source.insert("parent", "p").unwrap();
    assert_eq!(
        kind(vfs.save(&VfsPath::new("/user/parent/child").unwrap(), b"x")),
        io::ErrorKind::NotADirectory
    );
    assert_eq!(
        kind(vfs.save(&VfsPath::new("/user").unwrap(), b"x")),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(vfs.save(&VfsPath::new("/missing/a").unwrap(), b"x")),
        io::ErrorKind::NotFound
    );
}

#[test]
fn save_through_a_read_only_mount_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let vfs = common::vfs_with(vec![Mount::dir("/ro", dir.path(), 0).unwrap()]);

    assert_eq!(
        kind(vfs.save(&VfsPath::new("/ro/a").unwrap(), b"x")),
        io::ErrorKind::PermissionDenied
    );
    assert!(!dir.path().join("a").exists());
}

#[test]
fn a_directory_stops_the_fallthrough() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", 10, memory_source(&[("x/y", "y")])),
        mount_at("/res", 0, memory_source(&[("x", "file")])),
    ]);
    let path = VfsPath::new("/res/x").unwrap();

    assert_eq!(kind(vfs.load(&path)), io::ErrorKind::IsADirectory);
    let names: Vec<_> = vfs
        .read_dir(&path)
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["y"], "the higher mount hides the lower file");
}

#[test]
fn source_errors_propagate_through_the_vfs() {
    let vfs = common::vfs_with(vec![mount_at("/fail", 0, Arc::new(FailingSource))]);
    let path = VfsPath::new("/fail/x").unwrap();

    assert_eq!(kind(vfs.load(&path)), io::ErrorKind::BrokenPipe);
    assert_eq!(
        kind(vfs.read_dir(&VfsPath::new("/fail").unwrap())),
        io::ErrorKind::BrokenPipe
    );
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/fail/a").unwrap())),
        io::ErrorKind::BrokenPipe
    );
}

#[test]
fn save_errors_propagate_from_the_source() {
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/fail").unwrap(),
        source: Arc::new(BrokenWriteSource),
        priority: 0,
        writable: true,
    }]);

    assert_eq!(
        kind(vfs.save(&VfsPath::new("/fail/a").unwrap(), b"x")),
        io::ErrorKind::BrokenPipe
    );
}

#[cfg(feature = "config")]
#[test]
fn a_vfs_built_from_configuration_serves_files() {
    let dir = tempfile::tempdir().unwrap();
    let assets = dir.path().join("assets");
    std::fs::create_dir(&assets).unwrap();
    std::fs::write(assets.join("hello.txt"), b"hello").unwrap();

    let config = vfs::config::VfsConfig::from_toml_str(
        "[[mount]]\npoint = \"/res\"\nsource = { dir = \"assets\" }\n",
        dir.path(),
    )
    .unwrap();

    let mut builder = Vfs::builder();
    builder.config(&config).unwrap();
    let vfs = builder.build();

    assert_eq!(
        vfs.load(&VfsPath::new("/res/hello.txt").unwrap()).unwrap(),
        Bytes::from_static(b"hello")
    );
}

#[test]
fn a_panicking_source_reaches_the_caller() {
    let vfs = common::vfs_with(vec![
        mount_at("/boom", 0, Arc::new(PanickingSource)),
        mount_at("/ok", 0, memory_source(&[("a.txt", "a")])),
    ]);

    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = vfs.load(&VfsPath::new("/boom/a.txt").unwrap());
    }));
    assert!(panicked.is_err());
    assert_eq!(
        vfs.load(&VfsPath::new("/ok/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"a")
    );
}

#[test]
fn every_read_reaches_its_source_on_the_calling_thread() {
    let source = ThreadRecordingSource::new();
    let vfs = common::vfs_with(vec![mount_at("/rec", 0, source.clone()).writable(true)]);
    let caller = thread::current().id();

    let file = VfsPath::new("/rec/a.txt").unwrap();
    let _ = vfs.load(&file);
    let _ = vfs.read_dir(&VfsPath::new("/rec").unwrap());
    let _ = vfs.save(&file, b"a");

    let threads = source.threads();
    assert_eq!(threads.len(), 3);
    assert!(threads.iter().all(|thread| thread == &caller));
}

#[test]
fn a_configuration_that_fails_leaves_no_mounts_behind() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("assets")).unwrap();
    let config = vfs::config::VfsConfig::from_toml_str(
        "[[mount]]\npoint = \"/a\"\nsource = { dir = \"assets\" }\n\n[[mount]]\npoint = \"/a\"\nsource = { dir = \"assets\" }\n",
        dir.path(),
    )
    .unwrap();

    let mut builder = Vfs::builder();
    assert_eq!(kind(builder.config(&config)), io::ErrorKind::AlreadyExists);

    let vfs = builder.build();
    assert_eq!(
        kind(vfs.load(&VfsPath::new("/a").unwrap())),
        io::ErrorKind::NotFound
    );
}
