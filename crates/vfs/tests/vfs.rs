mod common;

use std::{io, sync::Arc, thread};

use bytes::Bytes;
use common::{
    BrokenRemoveSource, BrokenWriteSource, FailingSource, PanickingSource, ThreadRecordingSource,
    kind, memory_source, mount_at, write_pack,
};
use vfs::{DirSource, MemorySource, Mount, MountPoint, VfsPath};

#[test]
fn load_reads_a_file_through_the_mount_table() {
    let vfs = common::vfs_with(vec![mount_at("/res", memory_source(&[("a.txt", "alpha")]))]);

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
    let vfs = common::vfs_with(vec![mount_at("/res", source)]);

    assert_eq!(
        vfs.load(&VfsPath::new("/res/big.bin").unwrap()).unwrap(),
        Bytes::from(data)
    );
}

#[test]
fn load_returns_an_empty_file() {
    let vfs = common::vfs_with(vec![mount_at("/res", memory_source(&[("empty", "")]))]);

    assert_eq!(
        vfs.load(&VfsPath::new("/res/empty").unwrap()).unwrap(),
        Bytes::new()
    );
}

#[test]
fn load_rejects_directories() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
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
fn read_dir_merges_sources_at_the_same_point() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", memory_source(&[("a/b", "b")])),
        mount_at("/res", memory_source(&[("a", "file")])),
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
fn read_dir_rejects_a_directory_that_a_source_shadows_with_a_file() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", memory_source(&[("a", "file")])),
        mount_at("/res", memory_source(&[("a/b", "b")])),
    ]);

    assert_eq!(
        kind(vfs.read_dir(&VfsPath::new("/res/a").unwrap())),
        io::ErrorKind::NotADirectory
    );
}

#[test]
fn read_dir_takes_the_entry_kind_from_the_first_source() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", memory_source(&[("a", "file")])),
        mount_at("/res", memory_source(&[("a/b", "b")])),
    ]);

    let entries = vfs.read_dir(&VfsPath::new("/res").unwrap()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "a");
    assert!(!entries[0].is_dir);
}

#[test]
fn save_writes_through_a_memory_source() {
    let source = Arc::new(MemorySource::new());
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/data").unwrap(),
        sources: vec![source.clone()],
    }]);

    vfs.save(&VfsPath::new("/data/sub/a.txt").unwrap(), b"data")
        .unwrap();

    assert_eq!(
        vfs.load(&VfsPath::new("/data/sub/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"data")
    );
    let entries = vfs.read_dir(&VfsPath::new("/data").unwrap()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "sub");
    assert!(entries[0].is_dir);
}

#[test]
fn save_overwrites_and_rejects_invalid_targets() {
    let source = Arc::new(MemorySource::new());
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/data").unwrap(),
        sources: vec![source.clone()],
    }]);
    let path = VfsPath::new("/data/a.txt").unwrap();

    vfs.save(&path, b"one").unwrap();
    vfs.save(&path, b"two").unwrap();
    assert_eq!(vfs.load(&path).unwrap(), Bytes::from_static(b"two"));

    source.insert("parent", "p").unwrap();
    assert_eq!(
        kind(vfs.save(&VfsPath::new("/data/parent/child").unwrap(), b"x")),
        io::ErrorKind::NotADirectory
    );
    assert_eq!(
        kind(vfs.save(&VfsPath::new("/data").unwrap(), b"x")),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(vfs.save(&VfsPath::new("/missing/a").unwrap(), b"x")),
        io::ErrorKind::NotFound
    );
}

#[test]
fn remove_deletes_a_file() {
    let source = Arc::new(MemorySource::new());
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/data").unwrap(),
        sources: vec![source.clone()],
    }]);
    let path = VfsPath::new("/data/sub/a.txt").unwrap();
    vfs.save(&path, b"data").unwrap();

    vfs.remove(&path).unwrap();

    assert_eq!(kind(vfs.load(&path)), io::ErrorKind::NotFound);
}

#[test]
fn remove_reports_a_path_that_no_source_holds() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
        memory_source(&[("dir/child.txt", "child"), ("kept/child.txt", "child")]),
    )]);
    let path = VfsPath::new("/res/dir/child.txt").unwrap();

    vfs.remove(&path).unwrap();

    assert_eq!(kind(vfs.remove(&path)), io::ErrorKind::NotFound);
    assert_eq!(
        kind(vfs.remove(&VfsPath::new("/other/a.txt").unwrap())),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(vfs.remove(&VfsPath::new("/res/kept").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(vfs.remove(&VfsPath::new("/res").unwrap())),
        io::ErrorKind::IsADirectory
    );
}

#[test]
fn remove_through_a_pack_is_refused() {
    let (_dir, pack) = write_pack(&[("a", b"a".to_vec())]);
    let vfs = common::vfs_with(vec![Mount::pack("/pack", &pack).unwrap()]);

    assert_eq!(
        kind(vfs.remove(&VfsPath::new("/pack/a").unwrap())),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn a_remove_skips_a_refusing_source_and_reaches_the_next_one() {
    let dir = tempfile::tempdir().unwrap();
    let memory = Arc::new(MemorySource::new());
    memory.insert("a.txt", "kept").unwrap();
    let vfs = common::vfs_with(vec![
        mount_at(
            "/assets",
            Arc::new(DirSource::read_only(dir.path()).unwrap()),
        ),
        Mount {
            point: MountPoint::new("/assets").unwrap(),
            sources: vec![memory],
        },
    ]);
    let path = VfsPath::new("/assets/a.txt").unwrap();

    vfs.remove(&path).unwrap();

    assert_eq!(kind(vfs.load(&path)), io::ErrorKind::NotFound);
}

#[test]
fn remove_errors_propagate_from_the_source() {
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/fail").unwrap(),
        sources: vec![Arc::new(BrokenRemoveSource)],
    }]);

    assert_eq!(
        kind(vfs.remove(&VfsPath::new("/fail/a").unwrap())),
        io::ErrorKind::BrokenPipe
    );
}

#[test]
fn a_remove_error_other_than_permission_denied_stops_the_walk() {
    let memory = Arc::new(MemorySource::new());
    memory.insert("a", "kept").unwrap();
    let vfs = common::vfs_with(vec![
        Mount {
            point: MountPoint::new("/fail").unwrap(),
            sources: vec![Arc::new(BrokenRemoveSource)],
        },
        Mount {
            point: MountPoint::new("/fail").unwrap(),
            sources: vec![memory],
        },
    ]);

    assert_eq!(
        kind(vfs.remove(&VfsPath::new("/fail/a").unwrap())),
        io::ErrorKind::BrokenPipe
    );
    assert_eq!(
        vfs.load(&VfsPath::new("/fail/a").unwrap()).unwrap(),
        Bytes::from_static(b"kept"),
        "the walk stopped before the source behind the failing one"
    );
}

#[test]
fn save_through_a_pack_is_refused() {
    let (_dir, pack) = write_pack(&[("a", b"a".to_vec())]);
    let vfs = common::vfs_with(vec![Mount::pack("/pack", &pack).unwrap()]);

    assert_eq!(
        kind(vfs.save(&VfsPath::new("/pack/b").unwrap(), b"x")),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn a_directory_stops_the_fallthrough() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", memory_source(&[("x/y", "y")])),
        mount_at("/res", memory_source(&[("x", "file")])),
    ]);
    let path = VfsPath::new("/res/x").unwrap();

    assert_eq!(kind(vfs.load(&path)), io::ErrorKind::IsADirectory);
    let names: Vec<_> = vfs
        .read_dir(&path)
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["y"], "the first source hides the later file");
}

#[test]
fn source_errors_propagate_through_the_vfs() {
    let vfs = common::vfs_with(vec![mount_at("/fail", Arc::new(FailingSource))]);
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
fn a_read_error_other_than_not_found_stops_the_walk() {
    let vfs = common::vfs_with(vec![
        mount_at("/fail", Arc::new(FailingSource)),
        mount_at("/fail", memory_source(&[("a", "a")])),
    ]);

    assert_eq!(
        kind(vfs.load(&VfsPath::new("/fail/a").unwrap())),
        io::ErrorKind::BrokenPipe
    );
    assert_eq!(
        kind(vfs.read_dir(&VfsPath::new("/fail").unwrap())),
        io::ErrorKind::BrokenPipe
    );
}

#[test]
fn save_errors_propagate_from_the_source() {
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/fail").unwrap(),
        sources: vec![Arc::new(BrokenWriteSource)],
    }]);

    assert_eq!(
        kind(vfs.save(&VfsPath::new("/fail/a").unwrap(), b"x")),
        io::ErrorKind::BrokenPipe
    );
}

#[test]
fn a_write_error_other_than_permission_denied_stops_the_walk() {
    let vfs = common::vfs_with(vec![
        Mount {
            point: MountPoint::new("/fail").unwrap(),
            sources: vec![Arc::new(BrokenWriteSource)],
        },
        mount_at("/fail", memory_source(&[("a", "kept")])),
    ]);

    assert_eq!(
        kind(vfs.save(&VfsPath::new("/fail/a").unwrap(), b"x")),
        io::ErrorKind::BrokenPipe
    );
    assert_eq!(
        vfs.load(&VfsPath::new("/fail/a").unwrap()).unwrap(),
        Bytes::from_static(b"kept"),
        "the walk stopped before the source behind the failing one"
    );
}

#[test]
fn a_panicking_source_reaches_the_caller() {
    let vfs = common::vfs_with(vec![
        mount_at("/boom", Arc::new(PanickingSource)),
        mount_at("/ok", memory_source(&[("a.txt", "a")])),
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
    let vfs = common::vfs_with(vec![mount_at("/rec", source.clone())]);
    let caller = thread::current().id();

    let file = VfsPath::new("/rec/a.txt").unwrap();
    let _ = vfs.load(&file);
    let _ = vfs.read_dir(&VfsPath::new("/rec").unwrap());
    let _ = vfs.save(&file, b"a");

    let threads = source.threads();
    assert_eq!(threads.len(), 3);
    assert!(threads.iter().all(|thread| thread == &caller));
}

#[cfg(unix)]
#[test]
fn read_dir_reports_a_symlink_and_load_refuses_it() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), b"secret").unwrap();
    symlink(outside.path().join("secret"), dir.path().join("link")).unwrap();

    let vfs = common::vfs_with(vec![
        mount_at(
            "/assets",
            Arc::new(DirSource::read_only(dir.path()).unwrap()),
        ),
        mount_at("/assets", memory_source(&[("link", "inside")])),
    ]);
    let path = VfsPath::new("/assets/link").unwrap();

    let entries = vfs.read_dir(&VfsPath::new("/assets").unwrap()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "link");
    assert!(
        entries[0].is_symlink,
        "the first source reports the symlink"
    );
    assert!(!entries[0].is_dir);
    assert_eq!(
        kind(vfs.load(&path)),
        io::ErrorKind::PermissionDenied,
        "the refusal stops the walk, so no source behind it answers"
    );
}

#[test]
fn a_read_only_directory_source_refuses_a_save() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), b"alpha").unwrap();
    let source = Arc::new(DirSource::read_only(dir.path()).unwrap());
    let vfs = common::vfs_with(vec![mount_at("/assets", source)]);

    assert_eq!(
        vfs.load(&VfsPath::new("/assets/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"alpha")
    );
    assert_eq!(
        kind(vfs.save(&VfsPath::new("/assets/b.txt").unwrap(), b"beta")),
        io::ErrorKind::PermissionDenied
    );
    assert!(!dir.path().join("b.txt").exists());
}

#[test]
fn a_save_skips_a_refusing_source_and_reaches_the_next_one() {
    let dir = tempfile::tempdir().unwrap();
    let memory = Arc::new(MemorySource::new());
    let vfs = common::vfs_with(vec![
        mount_at(
            "/assets",
            Arc::new(DirSource::read_only(dir.path()).unwrap()),
        ),
        Mount {
            point: MountPoint::new("/assets").unwrap(),
            sources: vec![memory],
        },
    ]);
    let path = VfsPath::new("/assets/a.txt").unwrap();

    vfs.save(&path, b"saved").unwrap();

    assert_eq!(vfs.load(&path).unwrap(), Bytes::from_static(b"saved"));
    assert!(
        !dir.path().join("a.txt").exists(),
        "the refusing source wrote nothing"
    );
}
