mod common;

use std::{fs, io, thread};

use bytes::Bytes;
use common::{ThreadRecordingSource, kind, memory_source, mount_at, vfs_with, write_pack};
use tempfile::tempdir;
use vfs::{Compression, Mount, MountPoint, VfsPath};

#[test]
fn load_reads_a_file_through_the_mount_table() {
    let vfs = vfs_with(vec![mount_at("/res", memory_source(&[("a.txt", "alpha")]))]);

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
fn load_falls_through_to_the_next_source_at_the_point() {
    let vfs = vfs_with(vec![
        mount_at("/res", memory_source(&[("a.txt", "first")])),
        mount_at("/res", memory_source(&[("b.txt", "second")])),
    ]);

    assert_eq!(
        vfs.load(&VfsPath::new("/res/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"first")
    );
    assert_eq!(
        vfs.load(&VfsPath::new("/res/b.txt").unwrap()).unwrap(),
        Bytes::from_static(b"second")
    );
}

#[test]
fn load_reads_a_directory_source() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"alpha").unwrap();
    let vfs = vfs_with(vec![Mount::dir("/res", dir.path()).unwrap()]);
    let path = VfsPath::new("/res/a.txt").unwrap();

    assert_eq!(vfs.load(&path).unwrap(), Bytes::from_static(b"alpha"));
}

#[test]
fn load_reads_a_pack_source() {
    let (_dir, pack) = write_pack(&[("a.txt", b"alpha".to_vec(), Compression::Stored)]);
    let vfs = vfs_with(vec![Mount::pack("/res", &pack).unwrap()]);
    let path = VfsPath::new("/res/a.txt").unwrap();

    assert_eq!(vfs.load(&path).unwrap(), Bytes::from_static(b"alpha"));
}

#[test]
fn load_runs_on_the_calling_thread() {
    let source = ThreadRecordingSource::new();
    let vfs = vfs_with(vec![mount_at("/res", source.clone())]);

    vfs.load(&VfsPath::new("/res/a.txt").unwrap()).unwrap();

    assert_eq!(source.threads(), [thread::current().id()]);
}

#[test]
fn save_writes_through_a_memory_source() {
    let vfs = vfs_with(vec![Mount {
        point: MountPoint::new("/user").unwrap(),
        sources: vec![memory_source(&[])],
    }]);
    let path = VfsPath::new("/user/a.txt").unwrap();

    vfs.save(&path, b"alpha").unwrap();

    assert_eq!(vfs.load(&path).unwrap(), Bytes::from_static(b"alpha"));
}

#[test]
fn save_writes_to_a_directory_source() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("sub");
    let vfs = vfs_with(vec![Mount::project_dir("/user", &root).unwrap()]);
    let path = VfsPath::new("/user/deep/a.txt").unwrap();

    vfs.save(&path, b"alpha").unwrap();

    assert_eq!(fs::read(root.join("deep/a.txt")).unwrap(), b"alpha");
}

#[test]
fn save_reports_a_refused_mount_and_a_missing_mount() {
    let (_dir, pack) = write_pack(&[("a", b"a".to_vec(), Compression::Stored)]);
    let vfs = vfs_with(vec![Mount::pack("/pack", &pack).unwrap()]);

    assert_eq!(
        kind(vfs.save(&VfsPath::new("/pack/a").unwrap(), b"x")),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(vfs.save(&VfsPath::new("/none/a").unwrap(), b"x")),
        io::ErrorKind::NotFound
    );
}

#[test]
fn save_runs_on_the_calling_thread() {
    let source = ThreadRecordingSource::new();
    let vfs = vfs_with(vec![mount_at("/user", source.clone())]);

    vfs.save(&VfsPath::new("/user/a.txt").unwrap(), b"x")
        .unwrap();

    assert_eq!(source.threads(), [thread::current().id()]);
}
