mod common;

use std::{fs, thread};

use bytes::Bytes;
use common::{ThreadRecordingSource, driver, memory_source, mount_at, vfs_with, write_pack};
use tempfile::tempdir;
use vfs::{Compression, Mount, MountPoint, VfsError, VfsPath};

#[test]
fn load_sync_reads_a_file_through_the_mount_table() {
    let vfs = vfs_with(vec![mount_at(
        "/res",
        0,
        memory_source(&[("a.txt", "alpha")]),
    )]);

    assert_eq!(
        vfs.load_sync(&VfsPath::new("/res/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"alpha")
    );
    assert!(matches!(
        vfs.load_sync(&VfsPath::new("/res/missing").unwrap()),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        vfs.load_sync(&VfsPath::new("/res").unwrap()),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        vfs.load_sync(&VfsPath::new("/other/a.txt").unwrap()),
        Err(VfsError::NotFound)
    ));
}

#[test]
fn load_sync_falls_through_to_the_next_covering_mount() {
    let vfs = vfs_with(vec![
        mount_at("/res", 0, memory_source(&[("a.txt", "low")])),
        mount_at("/res", 1, memory_source(&[("b.txt", "high")])),
    ]);

    assert_eq!(
        vfs.load_sync(&VfsPath::new("/res/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"low")
    );
    assert_eq!(
        vfs.load_sync(&VfsPath::new("/res/b.txt").unwrap()).unwrap(),
        Bytes::from_static(b"high")
    );
}

#[test]
fn load_sync_matches_load_for_a_directory_source() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"alpha").unwrap();
    let vfs = vfs_with(vec![Mount::dir("/res", dir.path(), 0).unwrap()]);
    let path = VfsPath::new("/res/a.txt").unwrap();

    assert_eq!(
        vfs.load_sync(&path).unwrap(),
        driver().block_on(vfs.load(&path)).unwrap()
    );
}

#[test]
fn load_sync_matches_load_for_a_pack_source() {
    let (_dir, pack) = write_pack(&[("a.txt", b"alpha".to_vec(), Compression::Stored)]);
    let vfs = vfs_with(vec![Mount::pack("/res", &pack, 0).unwrap()]);
    let path = VfsPath::new("/res/a.txt").unwrap();

    assert_eq!(vfs.load_sync(&path).unwrap(), Bytes::from_static(b"alpha"));
    assert_eq!(
        vfs.load_sync(&path).unwrap(),
        driver().block_on(vfs.load(&path)).unwrap()
    );
}

#[test]
fn load_sync_runs_on_the_calling_thread() {
    let source = ThreadRecordingSource::new();
    let vfs = vfs_with(vec![mount_at("/res", 0, source.clone())]);

    vfs.load_sync(&VfsPath::new("/res/a.txt").unwrap()).unwrap();

    assert_eq!(source.threads(), [thread::current().id()]);
}

#[test]
fn save_sync_writes_through_the_writable_mount() {
    let vfs = vfs_with(vec![Mount {
        point: MountPoint::new("/user").unwrap(),
        source: memory_source(&[]),
        priority: 0,
        writable: true,
    }]);
    let path = VfsPath::new("/user/a.txt").unwrap();

    vfs.save_sync(&path, Bytes::from_static(b"alpha")).unwrap();

    assert_eq!(vfs.load_sync(&path).unwrap(), Bytes::from_static(b"alpha"));
}

#[test]
fn save_sync_writes_to_a_directory_source() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("sub");
    let vfs = vfs_with(vec![
        Mount::project_dir("/user", &root, 0)
            .unwrap()
            .writable(true),
    ]);
    let path = VfsPath::new("/user/deep/a.txt").unwrap();

    vfs.save_sync(&path, Bytes::from_static(b"alpha")).unwrap();

    assert_eq!(fs::read(root.join("deep/a.txt")).unwrap(), b"alpha");
}

#[test]
fn save_sync_reports_a_read_only_mount_and_a_missing_mount() {
    let vfs = vfs_with(vec![mount_at("/ro", 0, memory_source(&[]))]);

    assert!(matches!(
        vfs.save_sync(&VfsPath::new("/ro/a").unwrap(), Bytes::from_static(b"x")),
        Err(VfsError::ReadOnly)
    ));
    assert!(matches!(
        vfs.save_sync(&VfsPath::new("/none/a").unwrap(), Bytes::from_static(b"x")),
        Err(VfsError::NotFound)
    ));
}

#[test]
fn save_sync_runs_on_the_calling_thread() {
    let source = ThreadRecordingSource::new();
    let vfs = vfs_with(vec![mount_at("/user", 0, source.clone()).writable(true)]);

    vfs.save_sync(
        &VfsPath::new("/user/a.txt").unwrap(),
        Bytes::from_static(b"x"),
    )
    .unwrap();

    assert_eq!(source.threads(), [thread::current().id()]);
}
