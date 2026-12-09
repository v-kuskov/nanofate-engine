mod common;

use std::{fs, io, sync::Arc};

use bytes::Bytes;
use common::{kind, path_error};
use vfs::{DirSource, MemorySource, PathError, RelPath, Source};

#[test]
fn memory_source_reads_files_and_lists_directories() {
    let source = MemorySource::new();
    source.insert("a/b.txt", "abc").unwrap();

    assert_eq!(
        source.read(&RelPath::new("a/b.txt").unwrap()).unwrap(),
        Bytes::from_static(b"abc")
    );

    let entries: Vec<_> = source
        .read_dir(&RelPath::new("").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    assert_eq!(entries, [("a".to_owned(), true)]);
}

#[test]
fn memory_source_reports_missing_and_wrong_kind_paths() {
    let source = MemorySource::new();
    source.insert("a/b.txt", "abc").unwrap();

    assert_eq!(
        kind(source.read(&RelPath::new("a").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(source.read(&RelPath::new("missing").unwrap())),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(source.read_dir(&RelPath::new("a/b.txt").unwrap())),
        io::ErrorKind::NotADirectory
    );
    assert_eq!(
        kind(source.read_dir(&RelPath::new("missing").unwrap())),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(source.write(&RelPath::new("").unwrap(), &[])),
        io::ErrorKind::IsADirectory
    );
}

#[test]
fn memory_source_lists_no_symlink() {
    let source = MemorySource::new();
    source.insert("a/b.txt", "abc").unwrap();

    let entries = source.read_dir(&RelPath::new("").unwrap()).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].is_dir);
    assert!(!entries[0].is_symlink);
}

#[test]
fn memory_source_rejects_invalid_writes() {
    let source = MemorySource::new();
    source.insert("a/b.txt", "abc").unwrap();

    assert_eq!(
        kind(source.insert("a", "file")),
        io::ErrorKind::IsADirectory
    );
    let error = source
        .insert("A", "x")
        .expect_err("an invalid path is rejected");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(path_error(&error), Some(&PathError::InvalidByte));

    let source = MemorySource::new();
    source.insert("a", "old").unwrap();
    assert_eq!(
        kind(source.insert("a/b", "b")),
        io::ErrorKind::NotADirectory
    );
    assert_eq!(
        kind(source.insert("a/b/c", "c")),
        io::ErrorKind::NotADirectory
    );
    source.insert("a", "new").unwrap();
    assert_eq!(
        source.read(&RelPath::new("a").unwrap()).unwrap(),
        Bytes::from_static(b"new")
    );

    let source = MemorySource::new();
    source.insert("a/b", "b").unwrap();
    assert_eq!(
        kind(source.insert("a/b/c", "c")),
        io::ErrorKind::NotADirectory
    );
}

#[test]
fn memory_source_removes_a_file() {
    let source = MemorySource::new();
    source.insert("a/b.txt", "abc").unwrap();
    source.insert("a/c.txt", "c").unwrap();
    source.insert("f", "file").unwrap();

    source.remove(&RelPath::new("a/b.txt").unwrap()).unwrap();
    assert_eq!(
        kind(source.read(&RelPath::new("a/b.txt").unwrap())),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(source.remove(&RelPath::new("a/b.txt").unwrap())),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(source.remove(&RelPath::new("a").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(source.remove(&RelPath::new("").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(source.remove(&RelPath::new("f/child").unwrap())),
        io::ErrorKind::NotADirectory
    );
}

#[test]
fn memory_source_keeps_the_tree_consistent_under_conflicting_writes() {
    let source = Arc::new(MemorySource::new());

    std::thread::scope(|scope| {
        for writer in 0..2 {
            let source = Arc::clone(&source);
            scope.spawn(move || {
                for step in 0..100 {
                    let path = if writer == 0 {
                        "a"
                    } else if step % 2 == 0 {
                        "a/b"
                    } else {
                        "a/b/c"
                    };
                    let _ = source.insert(path, "x");
                    std::thread::yield_now();
                }
            });
        }
    });

    let root = source.read(&RelPath::new("a").unwrap());
    let child = source.read(&RelPath::new("a/b").unwrap());
    assert_eq!(root.is_ok(), child.is_err());
}

#[test]
fn memory_source_survives_concurrent_reads_and_writes() {
    let source = Arc::new(MemorySource::new());
    source.insert("a", "start").unwrap();

    std::thread::scope(|scope| {
        for writer in 0..4 {
            let source = Arc::clone(&source);
            scope.spawn(move || {
                for step in 0..50 {
                    source.insert("a", format!("{writer}-{step}")).unwrap();
                    assert!(!source.read(&RelPath::new("a").unwrap()).unwrap().is_empty());
                }
            });
        }
    });

    assert!(!source.read(&RelPath::new("a").unwrap()).unwrap().is_empty());
}

#[test]
fn dir_source_reads_files_and_directories() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"abcdef").unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub/b.txt"), b"b").unwrap();

    let source = DirSource::writable(dir.path()).unwrap();

    assert_eq!(
        source.read(&RelPath::new("a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"abcdef")
    );
    assert_eq!(
        kind(source.read(&RelPath::new("sub").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(source.read(&RelPath::new("missing").unwrap())),
        io::ErrorKind::NotFound
    );

    let mut names: Vec<_> = source
        .read_dir(&RelPath::new("").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    names.sort();
    assert_eq!(
        names,
        [("a.txt".to_owned(), false), ("sub".to_owned(), true)]
    );
    assert_eq!(
        kind(source.read_dir(&RelPath::new("a.txt").unwrap())),
        io::ErrorKind::NotADirectory
    );
    assert_eq!(
        kind(source.read_dir(&RelPath::new("missing").unwrap())),
        io::ErrorKind::NotFound
    );
}

#[test]
fn dir_source_reads_through_a_file_are_not_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"abcdef").unwrap();

    let source = DirSource::writable(dir.path()).unwrap();
    let path = RelPath::new("a.txt/child").unwrap();
    assert_eq!(kind(source.read(&path)), io::ErrorKind::NotADirectory);
    assert_eq!(kind(source.read_dir(&path)), io::ErrorKind::NotADirectory);
}

#[test]
fn dir_source_loads_a_large_file_and_an_empty_file() {
    let dir = tempfile::tempdir().unwrap();
    let large: Vec<u8> = (0..4 * 1024 * 1024_u32).map(|index| index as u8).collect();
    fs::write(dir.path().join("large.bin"), &large).unwrap();
    fs::write(dir.path().join("empty.bin"), b"").unwrap();

    let source = DirSource::writable(dir.path()).unwrap();

    assert_eq!(
        source.read(&RelPath::new("large.bin").unwrap()).unwrap(),
        Bytes::from(large)
    );
    assert_eq!(
        source.read(&RelPath::new("empty.bin").unwrap()).unwrap(),
        Bytes::new()
    );
}

#[test]
fn dir_source_load_keeps_the_bytes_after_the_file_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    fs::write(&path, b"original").unwrap();
    let source = DirSource::writable(dir.path()).unwrap();

    let loaded = source.read(&RelPath::new("a.txt").unwrap()).unwrap();

    let replacement = dir.path().join("replacement.txt");
    fs::write(&replacement, b"replacement").unwrap();
    fs::rename(&replacement, &path).unwrap();

    assert_eq!(loaded, Bytes::from_static(b"original"));
    assert_eq!(
        source.read(&RelPath::new("a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"replacement")
    );
}

#[cfg(windows)]
const USER_MAPPED_FILE: i32 = 1224;

#[cfg(windows)]
#[test]
fn dir_source_load_locks_the_file_against_a_direct_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    fs::write(&path, b"original").unwrap();
    let source = DirSource::writable(dir.path()).unwrap();

    let loaded = source.read(&RelPath::new("a.txt").unwrap()).unwrap();

    let error = fs::write(&path, b"replacement").expect_err("a live load holds the file");
    assert_eq!(error.raw_os_error(), Some(USER_MAPPED_FILE));
    assert_eq!(loaded, Bytes::from_static(b"original"));
}

#[test]
fn dir_source_writes_files_and_creates_parents() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    let source = DirSource::writable(dir.path()).unwrap();

    source
        .write(&RelPath::new("new/deep/file.txt").unwrap(), b"new")
        .unwrap();
    assert_eq!(
        fs::read(dir.path().join("new/deep/file.txt")).unwrap(),
        b"new"
    );

    source
        .write(&RelPath::new("new/deep/file.txt").unwrap(), b"replaced")
        .unwrap();
    assert_eq!(
        fs::read(dir.path().join("new/deep/file.txt")).unwrap(),
        b"replaced"
    );

    assert_eq!(
        kind(source.write(&RelPath::new("").unwrap(), &[])),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(source.write(&RelPath::new("sub").unwrap(), &[])),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(source.write(&RelPath::new("new/deep/file.txt/child").unwrap(), &[])),
        io::ErrorKind::NotADirectory
    );
}

#[test]
fn dir_source_write_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let source = DirSource::writable(dir.path()).unwrap();

    source.write(&RelPath::new("a.txt").unwrap(), b"a").unwrap();

    let names: Vec<_> = source
        .read_dir(&RelPath::new("").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["a.txt"]);
}

#[test]
fn dir_source_removes_a_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"alpha").unwrap();
    fs::write(dir.path().join("kept.txt"), b"kept").unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    let source = DirSource::writable(dir.path()).unwrap();

    source.remove(&RelPath::new("a.txt").unwrap()).unwrap();

    assert!(!dir.path().join("a.txt").exists());
    assert_eq!(fs::read(dir.path().join("kept.txt")).unwrap(), b"kept");
    assert_eq!(
        kind(source.remove(&RelPath::new("a.txt").unwrap())),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(source.remove(&RelPath::new("sub").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(source.remove(&RelPath::new("").unwrap())),
        io::ErrorKind::IsADirectory
    );
}

#[test]
fn dir_source_requires_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"a").unwrap();

    assert_eq!(
        kind(DirSource::writable(dir.path().join("a.txt"))),
        io::ErrorKind::NotADirectory
    );
    assert_eq!(
        kind(DirSource::writable(dir.path().join("missing"))),
        io::ErrorKind::NotFound
    );
}

#[test]
fn dir_source_rejects_names_that_are_not_virtual_paths() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("UPPER.txt"), b"a").unwrap();
    let source = DirSource::writable(dir.path()).unwrap();

    let error = source
        .read_dir(&RelPath::new("").unwrap())
        .expect_err("an invalid name is rejected");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(path_error(&error), Some(&PathError::InvalidByte));
}

#[cfg(unix)]
#[test]
fn dir_source_reports_a_symlink_and_refuses_to_read_through_it() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), b"secret").unwrap();
    fs::write(outside.path().join("x.txt"), b"x").unwrap();
    symlink(outside.path().join("secret"), dir.path().join("link")).unwrap();
    symlink(outside.path(), dir.path().join("linked-dir")).unwrap();
    fs::create_dir(dir.path().join("real-dir")).unwrap();
    fs::write(dir.path().join("real-dir/inside.txt"), b"inside").unwrap();
    symlink(
        outside.path().join("secret"),
        dir.path().join("real-dir/link"),
    )
    .unwrap();

    let source = DirSource::writable(dir.path()).unwrap();

    let mut entries: Vec<_> = source
        .read_dir(&RelPath::new("").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir, entry.is_symlink))
        .collect();
    entries.sort();
    assert_eq!(
        entries,
        [
            ("link".to_owned(), false, true),
            ("linked-dir".to_owned(), false, true),
            ("real-dir".to_owned(), true, false),
        ]
    );

    assert_eq!(
        kind(source.read(&RelPath::new("link").unwrap())),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(source.read(&RelPath::new("linked-dir/x.txt").unwrap())),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(source.read(&RelPath::new("real-dir/link").unwrap())),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(source.read_dir(&RelPath::new("linked-dir").unwrap())),
        io::ErrorKind::PermissionDenied
    );

    assert_eq!(
        source
            .read(&RelPath::new("real-dir/inside.txt").unwrap())
            .unwrap(),
        Bytes::from_static(b"inside")
    );
    let inside: Vec<_> = source
        .read_dir(&RelPath::new("real-dir").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir, entry.is_symlink))
        .collect();
    assert_eq!(
        inside,
        [
            ("inside.txt".to_owned(), false, false),
            ("link".to_owned(), false, true),
        ]
    );
}

#[cfg(unix)]
#[test]
fn dir_source_rejects_non_utf8_names() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(OsString::from_vec(vec![0xff])), b"x").unwrap();
    let source = DirSource::writable(dir.path()).unwrap();

    let error = source
        .read_dir(&RelPath::new("").unwrap())
        .expect_err("a non-UTF-8 name is rejected");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(path_error(&error), Some(&PathError::InvalidByte));
}

#[test]
fn dir_source_creates_its_root_on_the_first_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("saves");
    let source = DirSource::deferred(&root);

    assert_eq!(
        kind(source.read(&RelPath::new("a.txt").unwrap())),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        kind(source.read_dir(&RelPath::new("").unwrap())),
        io::ErrorKind::NotFound
    );
    assert!(!root.exists());

    source
        .write(&RelPath::new("deep/a.txt").unwrap(), b"a")
        .unwrap();

    assert_eq!(
        source.read(&RelPath::new("deep/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"a")
    );
}

#[cfg(unix)]
#[test]
fn dir_source_replaces_a_symlink_on_write() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("target"), b"old").unwrap();
    symlink(outside.path().join("target"), dir.path().join("link")).unwrap();

    let source = DirSource::writable(dir.path()).unwrap();
    source
        .write(&RelPath::new("link").unwrap(), b"new")
        .unwrap();

    assert!(
        !fs::symlink_metadata(dir.path().join("link"))
            .unwrap()
            .is_symlink()
    );
    assert_eq!(fs::read(dir.path().join("link")).unwrap(), b"new");
    assert_eq!(fs::read(outside.path().join("target")).unwrap(), b"old");
}

#[test]
fn dir_source_refuses_writes_when_it_is_read_only() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"alpha").unwrap();
    let source = DirSource::read_only(dir.path()).unwrap();

    assert_eq!(
        source.read(&RelPath::new("a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"alpha")
    );
    assert_eq!(
        kind(source.write(&RelPath::new("a.txt").unwrap(), b"beta")),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        kind(source.write(&RelPath::new("deep/b.txt").unwrap(), b"beta")),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(fs::read(dir.path().join("a.txt")).unwrap(), b"alpha");
    assert!(!dir.path().join("deep").exists());
}

#[test]
fn dir_source_refuses_removals_when_it_is_read_only() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"alpha").unwrap();
    let source = DirSource::read_only(dir.path()).unwrap();

    assert_eq!(
        kind(source.remove(&RelPath::new("a.txt").unwrap())),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(fs::read(dir.path().join("a.txt")).unwrap(), b"alpha");
}
