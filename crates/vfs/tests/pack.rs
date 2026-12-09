mod common;

use std::io::{self, Cursor};

use bytes::Bytes;
use common::{kind, path_error, write_pack};
use vfs::{PackWriter, PackageSource, PathError, RelPath, Source, pack::FORMAT_VERSION};

#[test]
fn pack_round_trip_reads_exactly() {
    let big: Vec<u8> = (0..200_000).map(|index| (index % 251) as u8).collect();
    let (_dir, path) = write_pack(&[
        ("empty.txt", Vec::new()),
        ("small.txt", b"small".to_vec()),
        ("big.bin", big.clone()),
    ]);

    let source = PackageSource::open(&path).unwrap();
    assert_eq!(source.pack_metadata().pack_version, 7);
    assert_eq!(source.pack_metadata().format_version, FORMAT_VERSION);
    assert_eq!(
        source.read(&RelPath::new("empty.txt").unwrap()).unwrap(),
        Bytes::new()
    );
    assert_eq!(
        source.read(&RelPath::new("small.txt").unwrap()).unwrap(),
        Bytes::from_static(b"small")
    );
    assert_eq!(
        source.read(&RelPath::new("big.bin").unwrap()).unwrap(),
        Bytes::from(big.clone())
    );
}

#[test]
fn pack_directory_listing_merges_implicit_directories() {
    let (_dir, path) = write_pack(&[
        ("a.txt", b"a".to_vec()),
        ("sub/b.txt", b"b".to_vec()),
        ("sub/deep/c.txt", b"c".to_vec()),
    ]);

    let source = PackageSource::open(&path).unwrap();
    let root = source.read_dir(&RelPath::new("").unwrap()).unwrap();
    assert_eq!(
        root.iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["a.txt", "sub"]
    );
    assert!(root[1].is_dir);
    let sub = source.read_dir(&RelPath::new("sub").unwrap()).unwrap();
    assert_eq!(
        sub.iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["b.txt", "deep"]
    );
}

#[test]
fn empty_pack_has_a_root_directory() {
    let (_dir, path) = write_pack(&[]);
    let source = PackageSource::open(&path).unwrap();

    assert!(
        source
            .read_dir(&RelPath::new("").unwrap())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        kind(source.read(&RelPath::new("").unwrap())),
        io::ErrorKind::IsADirectory
    );
}

#[test]
fn package_source_reports_missing_and_wrong_kind_paths() {
    let (_dir, path) = write_pack(&[("a.txt", b"abc".to_vec()), ("dir/b.txt", b"b".to_vec())]);
    let source = PackageSource::open(&path).unwrap();

    assert_eq!(
        kind(source.read(&RelPath::new("dir").unwrap())),
        io::ErrorKind::IsADirectory
    );
    assert_eq!(
        kind(source.read(&RelPath::new("missing").unwrap())),
        io::ErrorKind::NotFound
    );

    let names: Vec<_> = source
        .read_dir(&RelPath::new("").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    assert_eq!(
        names,
        [("a.txt".to_owned(), false), ("dir".to_owned(), true)]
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
fn package_source_lists_no_symlink() {
    let (_dir, path) = write_pack(&[("a.txt", b"a".to_vec()), ("sub/b.txt", b"b".to_vec())]);
    let source = PackageSource::open(&path).unwrap();

    let entries = source.read_dir(&RelPath::new("").unwrap()).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().all(|entry| !entry.is_symlink));
}

#[test]
fn package_source_refuses_a_removal() {
    let (_dir, path) = write_pack(&[("a.txt", b"a".to_vec())]);
    let source = PackageSource::open(&path).unwrap();

    assert_eq!(
        kind(source.remove(&RelPath::new("a.txt").unwrap())),
        io::ErrorKind::PermissionDenied
    );
    assert_eq!(
        source.read(&RelPath::new("a.txt").unwrap()).unwrap(),
        Bytes::from_static(b"a")
    );
}

#[test]
fn package_source_rejects_a_missing_pack() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        kind(PackageSource::open(dir.path().join("missing.pak"))),
        io::ErrorKind::NotFound
    );
}

#[test]
fn pack_rejects_file_and_directory_at_the_same_path() {
    let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1).unwrap();
    writer.add_file("a", 1, Cursor::new(b"a")).unwrap();
    assert_eq!(
        kind(writer.add_file("a/b", 1, Cursor::new(b"b"))),
        io::ErrorKind::InvalidInput
    );
    assert_eq!(
        kind(writer.add_file("a", 1, Cursor::new(b"a"))),
        io::ErrorKind::AlreadyExists
    );

    let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1).unwrap();
    writer.add_file("a/b", 1, Cursor::new(b"b")).unwrap();
    assert_eq!(
        kind(writer.add_file("a", 1, Cursor::new(b"a"))),
        io::ErrorKind::InvalidInput
    );
}

#[test]
fn pack_writer_rejects_invalid_inputs() {
    assert_eq!(
        kind(PackWriter::new(Cursor::new(Vec::new()), 0)),
        io::ErrorKind::InvalidInput
    );

    let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1).unwrap();
    let error = writer
        .add_file("", 0, Cursor::new(Vec::new()))
        .expect_err("an empty path is rejected");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(path_error(&error), Some(&PathError::EmptyComponent));

    let error = writer
        .add_file("A", 1, Cursor::new(b"a"))
        .expect_err("an invalid path is rejected");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    assert_eq!(path_error(&error), Some(&PathError::InvalidByte));
}

#[test]
fn pack_writer_rejects_a_short_input() {
    let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1).unwrap();
    assert_eq!(
        kind(writer.add_file("a", 2, Cursor::new(b"x"))),
        io::ErrorKind::UnexpectedEof
    );
}

#[test]
fn pack_writer_ignores_bytes_beyond_len() {
    let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1).unwrap();
    writer.add_file("a", 3, Cursor::new(b"abcdef")).unwrap();
    let bytes = writer.finish().unwrap().into_inner();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("game.pak");
    std::fs::write(&path, bytes).unwrap();
    let source = PackageSource::open(&path).unwrap();

    assert_eq!(
        source.read(&RelPath::new("a").unwrap()).unwrap(),
        Bytes::from_static(b"abc")
    );
}
