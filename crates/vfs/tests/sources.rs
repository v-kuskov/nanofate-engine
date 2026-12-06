mod common;

use std::{fs, sync::Arc};

use bytes::Bytes;
use common::span;
use vfs::{DirSource, MemorySource, Metadata, PathError, RelPath, Source, VfsError};

#[test]
fn memory_source_reads_files_and_directories() {
    let source = MemorySource::new();
    assert!(source.is_writable());
    source.insert("a/b.txt", "abc").unwrap();

    let directory = source.metadata(&RelPath::new("a").unwrap()).unwrap();
    assert_eq!(directory, Metadata::Directory);

    let file = source.metadata(&RelPath::new("a/b.txt").unwrap()).unwrap();
    assert_eq!(file, Metadata::File { len: 3 });

    assert_eq!(
        source.read(&RelPath::new("a/b.txt").unwrap()).unwrap(),
        Bytes::from_static(b"abc")
    );
    assert_eq!(
        source
            .read_range(&RelPath::new("a/b.txt").unwrap(), 1..2)
            .unwrap(),
        Bytes::from_static(b"b")
    );
    assert_eq!(
        source
            .read_range(&RelPath::new("a/b.txt").unwrap(), 1..1)
            .unwrap(),
        Bytes::new()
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

    assert!(matches!(
        source.metadata(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        source.read(&RelPath::new("a").unwrap()),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        source.read(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        source.read_range(&RelPath::new("a/b.txt").unwrap(), span(2, 1)),
        Err(VfsError::OutOfRange)
    ));
    assert!(matches!(
        source.read_range(&RelPath::new("a/b.txt").unwrap(), 0..4),
        Err(VfsError::OutOfRange)
    ));
    assert!(matches!(
        source.read_dir(&RelPath::new("a/b.txt").unwrap()),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        source.read_dir(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        source.write(&RelPath::new("").unwrap(), Bytes::new()),
        Err(VfsError::IsADirectory)
    ));
}

#[test]
fn memory_source_rejects_invalid_writes() {
    let source = MemorySource::new();
    source.insert("a/b.txt", "abc").unwrap();

    assert!(matches!(
        source.insert("a", "file"),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        source.insert("A", "x"),
        Err(VfsError::InvalidPath(PathError::InvalidByte))
    ));

    let source = MemorySource::new();
    source.insert("a", "old").unwrap();
    assert!(matches!(
        source.insert("a/b", "b"),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        source.insert("a/b/c", "c"),
        Err(VfsError::NotADirectory)
    ));
    source.insert("a", "new").unwrap();
    assert_eq!(
        source.read(&RelPath::new("a").unwrap()).unwrap(),
        Bytes::from_static(b"new")
    );

    let source = MemorySource::new();
    source.insert("a/b", "b").unwrap();
    assert!(matches!(
        source.insert("a/b/c", "c"),
        Err(VfsError::NotADirectory)
    ));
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

    let root = source.metadata(&RelPath::new("a").unwrap()).unwrap();
    let child = source.metadata(&RelPath::new("a/b").unwrap());
    assert_eq!(root.is_file(), child.is_err());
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

    let source = DirSource::new(dir.path()).unwrap();
    assert!(source.is_writable());
    assert!(
        source
            .metadata(&RelPath::new("").unwrap())
            .unwrap()
            .is_dir()
    );
    assert_eq!(
        source.metadata(&RelPath::new("a.txt").unwrap()).unwrap(),
        Metadata::File { len: 6 }
    );
    assert!(
        source
            .metadata(&RelPath::new("sub").unwrap())
            .unwrap()
            .is_dir()
    );
    assert!(matches!(
        source.metadata(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));

    assert_eq!(
        source.read(&RelPath::new("a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"abcdef")
    );
    assert!(matches!(
        source.read(&RelPath::new("sub").unwrap()),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        source.read(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));

    assert_eq!(
        source
            .read_range(&RelPath::new("a.txt").unwrap(), 1..4)
            .unwrap(),
        Bytes::from_static(b"bcd")
    );
    assert_eq!(
        source
            .read_range(&RelPath::new("a.txt").unwrap(), 0..0)
            .unwrap(),
        Bytes::new()
    );
    assert!(matches!(
        source.read_range(&RelPath::new("a.txt").unwrap(), span(4, 1)),
        Err(VfsError::OutOfRange)
    ));
    assert!(matches!(
        source.read_range(&RelPath::new("a.txt").unwrap(), 0..7),
        Err(VfsError::OutOfRange)
    ));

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
    assert!(matches!(
        source.read_dir(&RelPath::new("a.txt").unwrap()),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        source.read_dir(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));
}

#[test]
fn dir_source_reads_through_a_file_are_not_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"abcdef").unwrap();

    let source = DirSource::new(dir.path()).unwrap();
    let path = RelPath::new("a.txt/child").unwrap();
    assert!(matches!(
        source.metadata(&path),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(source.read(&path), Err(VfsError::NotADirectory)));
    assert!(matches!(
        source.read_dir(&path),
        Err(VfsError::NotADirectory)
    ));
}

#[test]
fn dir_source_writes_files_and_creates_parents() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    let source = DirSource::new(dir.path()).unwrap();

    source
        .write(
            &RelPath::new("new/deep/file.txt").unwrap(),
            Bytes::from_static(b"new"),
        )
        .unwrap();
    assert_eq!(
        fs::read(dir.path().join("new/deep/file.txt")).unwrap(),
        b"new"
    );

    source
        .write(
            &RelPath::new("new/deep/file.txt").unwrap(),
            Bytes::from_static(b"replaced"),
        )
        .unwrap();
    assert_eq!(
        fs::read(dir.path().join("new/deep/file.txt")).unwrap(),
        b"replaced"
    );

    assert!(matches!(
        source.write(&RelPath::new("").unwrap(), Bytes::new()),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        source.write(&RelPath::new("sub").unwrap(), Bytes::new()),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        source.write(
            &RelPath::new("new/deep/file.txt/child").unwrap(),
            Bytes::new()
        ),
        Err(VfsError::NotADirectory)
    ));
}

#[test]
fn dir_source_write_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let source = DirSource::new(dir.path()).unwrap();

    source
        .write(&RelPath::new("a.txt").unwrap(), Bytes::from_static(b"a"))
        .unwrap();

    let names: Vec<_> = source
        .read_dir(&RelPath::new("").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["a.txt"]);
}

#[test]
fn dir_source_requires_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"a").unwrap();

    assert!(matches!(
        DirSource::new(dir.path().join("a.txt")),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        DirSource::new(dir.path().join("missing")),
        Err(VfsError::Io(_))
    ));
}

#[test]
fn dir_source_rejects_names_that_are_not_virtual_paths() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("UPPER.txt"), b"a").unwrap();
    let source = DirSource::new(dir.path()).unwrap();

    assert!(matches!(
        source.read_dir(&RelPath::new("").unwrap()),
        Err(VfsError::InvalidPath(PathError::InvalidByte))
    ));
}

#[cfg(unix)]
#[test]
fn dir_source_rejects_symlinks() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret"), b"secret").unwrap();
    symlink(outside.path().join("secret"), dir.path().join("link")).unwrap();
    symlink(outside.path(), dir.path().join("linked-dir")).unwrap();
    fs::create_dir(dir.path().join("real-dir")).unwrap();
    symlink(
        outside.path().join("secret"),
        dir.path().join("real-dir/link"),
    )
    .unwrap();

    let source = DirSource::new(dir.path()).unwrap();
    assert!(matches!(
        source.read(&RelPath::new("link").unwrap()),
        Err(VfsError::InvalidPath(PathError::Symlink))
    ));
    assert!(matches!(
        source.read(&RelPath::new("linked-dir/secret").unwrap()),
        Err(VfsError::InvalidPath(PathError::Symlink))
    ));
    assert!(matches!(
        source.read(&RelPath::new("real-dir/link").unwrap()),
        Err(VfsError::InvalidPath(PathError::Symlink))
    ));
    assert!(matches!(
        source.read_dir(&RelPath::new("").unwrap()),
        Err(VfsError::InvalidPath(PathError::Symlink))
    ));
    assert!(matches!(
        source.write(&RelPath::new("link").unwrap(), Bytes::from_static(b"x")),
        Err(VfsError::InvalidPath(PathError::Symlink))
    ));
}

#[cfg(unix)]
#[test]
fn dir_source_rejects_non_utf8_names() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(OsString::from_vec(vec![0xff])), b"x").unwrap();
    let source = DirSource::new(dir.path()).unwrap();

    assert!(matches!(
        source.read_dir(&RelPath::new("").unwrap()),
        Err(VfsError::InvalidPath(PathError::InvalidByte))
    ));
}

#[test]
fn dir_source_creates_its_root_on_the_first_write() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("saves");
    let source = DirSource::deferred(&root);

    assert!(matches!(
        source.metadata(&RelPath::new("").unwrap()),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        source.read(&RelPath::new("a.txt").unwrap()),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        source.read_dir(&RelPath::new("").unwrap()),
        Err(VfsError::NotFound)
    ));
    assert!(!root.exists());

    source
        .write(
            &RelPath::new("deep/a.txt").unwrap(),
            Bytes::from_static(b"a"),
        )
        .unwrap();

    assert_eq!(
        source.read(&RelPath::new("deep/a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"a")
    );
}
