mod common;

use std::io::Cursor;

use bytes::Bytes;
use common::{pack_bytes, span, write_pack};
use vfs::{
    Compression, Metadata, PackOptions, PackWriter, PackageSource, RelPath, Source, VfsError,
    pack::{MAX_ALIGNMENT, MAX_ZSTD_CHUNK, MIN_ZSTD_CHUNK},
};

#[test]
fn pack_round_trip_reads_exactly() {
    let big: Vec<u8> = (0..200_000).map(|index| (index % 251) as u8).collect();
    let (_dir, path) = write_pack(
        &[
            ("empty.txt", Vec::new(), Compression::Stored),
            ("small.txt", b"small".to_vec(), Compression::Stored),
            ("big.bin", big.clone(), Compression::Zstd),
        ],
        PackOptions::default(),
    );

    let source = PackageSource::open(&path).unwrap();
    assert_eq!(source.pack_metadata().pack_version, 7);
    assert_eq!(source.pack_metadata().format_version, 4);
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
    assert_eq!(
        source
            .read_range(&RelPath::new("big.bin").unwrap(), 100..1000)
            .unwrap(),
        Bytes::from(big[100..1000].to_vec())
    );
    assert_eq!(
        source
            .read_range(&RelPath::new("small.txt").unwrap(), 1..3)
            .unwrap(),
        Bytes::from_static(b"ma")
    );
    assert_eq!(
        source
            .read_range(&RelPath::new("small.txt").unwrap(), 2..2)
            .unwrap(),
        Bytes::new()
    );
    assert!(matches!(
        source.read_range(&RelPath::new("big.bin").unwrap(), 0..big.len() as u64 + 1),
        Err(VfsError::OutOfRange)
    ));
    source.verify(true).unwrap();
}

#[test]
fn pack_directory_listing_merges_implicit_directories() {
    let (_dir, path) = write_pack(
        &[
            ("a.txt", b"a".to_vec(), Compression::Stored),
            ("sub/b.txt", b"b".to_vec(), Compression::Stored),
            ("sub/deep/c.txt", b"c".to_vec(), Compression::Stored),
        ],
        PackOptions::default(),
    );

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
    let (_dir, path) = write_pack(&[], PackOptions::default());
    let source = PackageSource::open(&path).unwrap();

    assert!(
        source
            .metadata(&RelPath::new("").unwrap())
            .unwrap()
            .is_dir()
    );
    assert!(
        source
            .read_dir(&RelPath::new("").unwrap())
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        source.read(&RelPath::new("").unwrap()),
        Err(VfsError::IsADirectory)
    ));
}

#[test]
fn pack_zstd_multi_chunk_reads_and_ranges() {
    let data: Vec<u8> = (0..700_000).map(|index| (index % 251) as u8).collect();
    let (_dir, path) = write_pack(
        &[("big.bin", data.clone(), Compression::Zstd)],
        PackOptions {
            chunk_size: 64 * 1024,
            ..PackOptions::default()
        },
    );

    let source = PackageSource::open(&path).unwrap();
    let metadata = source.pack_metadata();
    assert_eq!(metadata.entry_count, 1);
    assert!(metadata.chunk_count > 1);
    assert_eq!(source.entry_paths().collect::<Vec<_>>(), ["big.bin"]);
    assert_eq!(
        source.read(&RelPath::new("big.bin").unwrap()).unwrap(),
        Bytes::from(data.clone())
    );

    for (start, end) in [
        (0, 1),
        (65_535, 65_537),
        (65_536, 131_072),
        (131_071, 131_073),
        (699_999, 700_000),
        (0, 700_000),
    ] {
        assert_eq!(
            source
                .read_range(&RelPath::new("big.bin").unwrap(), start..end)
                .unwrap(),
            Bytes::from(data[start as usize..end as usize].to_vec()),
            "{start}..{end}"
        );
    }

    assert_eq!(
        source
            .read_range(&RelPath::new("big.bin").unwrap(), 10..10)
            .unwrap(),
        Bytes::new()
    );
    assert!(matches!(
        source.read_range(&RelPath::new("big.bin").unwrap(), span(10, 5)),
        Err(VfsError::OutOfRange)
    ));
    assert!(matches!(
        source.read_range(&RelPath::new("big.bin").unwrap(), 0..700_001),
        Err(VfsError::OutOfRange)
    ));
    source.verify(true).unwrap();
}

#[test]
fn package_source_metadata_and_directory_errors() {
    let (_dir, path) = write_pack(
        &[
            ("a.txt", b"abc".to_vec(), Compression::Stored),
            ("dir/b.txt", b"b".to_vec(), Compression::Stored),
        ],
        PackOptions::default(),
    );
    let source = PackageSource::open(&path).unwrap();

    let file = source.metadata(&RelPath::new("a.txt").unwrap()).unwrap();
    assert_eq!(file, Metadata::File { len: 3 });

    let directory = source.metadata(&RelPath::new("dir").unwrap()).unwrap();
    assert_eq!(directory, Metadata::Directory);

    assert!(
        source
            .metadata(&RelPath::new("").unwrap())
            .unwrap()
            .is_dir()
    );
    assert!(matches!(
        source.metadata(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        source.read(&RelPath::new("dir").unwrap()),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        source.read(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        source.read_range(&RelPath::new("dir").unwrap(), 0..1),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        source.read_range(&RelPath::new("missing").unwrap(), 0..1),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        source.read_range(&RelPath::new("a.txt").unwrap(), span(3, 2)),
        Err(VfsError::OutOfRange)
    ));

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
fn package_source_rejects_a_missing_pack() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        PackageSource::open(dir.path().join("missing.pak")),
        Err(VfsError::Io(_))
    ));
}

#[test]
fn pack_rejects_file_and_directory_at_the_same_path() {
    let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1, PackOptions::default()).unwrap();
    writer
        .add_file("a", 1, Cursor::new(b"a"), Compression::Stored)
        .unwrap();
    assert!(matches!(
        writer.add_file("a/b", 1, Cursor::new(b"b"), Compression::Stored),
        Err(VfsError::Config(_))
    ));
    assert!(matches!(
        writer.add_file("a", 1, Cursor::new(b"a"), Compression::Stored),
        Err(VfsError::AlreadyExists)
    ));

    let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1, PackOptions::default()).unwrap();
    writer
        .add_file("a/b", 1, Cursor::new(b"b"), Compression::Stored)
        .unwrap();
    assert!(matches!(
        writer.add_file("a", 1, Cursor::new(b"a"), Compression::Stored),
        Err(VfsError::Config(_))
    ));
}

#[test]
fn pack_writer_rejects_invalid_inputs() {
    let options = PackOptions::default();
    assert!(matches!(
        PackWriter::new(Cursor::new(Vec::new()), 0, options),
        Err(VfsError::Config(_))
    ));
    for chunk_size in [0, MIN_ZSTD_CHUNK - 1, MAX_ZSTD_CHUNK + 1] {
        assert!(matches!(
            PackWriter::new(
                Cursor::new(Vec::new()),
                1,
                PackOptions {
                    chunk_size,
                    ..options
                }
            ),
            Err(VfsError::Config(_))
        ));
    }
    for alignment in [0, 3, MAX_ALIGNMENT * 2] {
        assert!(matches!(
            PackWriter::new(
                Cursor::new(Vec::new()),
                1,
                PackOptions {
                    alignment,
                    ..options
                }
            ),
            Err(VfsError::Config(_))
        ));
    }

    let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1, options).unwrap();
    assert!(matches!(
        writer.add_file("", 0, Cursor::new(Vec::new()), Compression::Stored),
        Err(VfsError::InvalidPath(vfs::PathError::EmptyComponent))
    ));
    assert!(matches!(
        writer.add_file("A", 1, Cursor::new(b"a"), Compression::Stored),
        Err(VfsError::InvalidPath(vfs::PathError::InvalidByte))
    ));
    assert!(matches!(
        writer.add_file(
            "a",
            u32::MAX as u64 + 1,
            Cursor::new(Vec::new()),
            Compression::Stored
        ),
        Err(VfsError::Config(_))
    ));
    assert!(matches!(
        writer.add_file("a", 0, Cursor::new(Vec::new()), Compression::Zstd),
        Err(VfsError::Config(_))
    ));
    assert!(matches!(
        writer.add_file("a", 2, Cursor::new(b"x"), Compression::Stored),
        Err(VfsError::Io(_))
    ));
}

#[test]
fn pack_writer_accepts_boundary_options() {
    for (options, data, method) in [
        (
            PackOptions {
                alignment: 1,
                ..PackOptions::default()
            },
            b"a".to_vec(),
            Compression::Stored,
        ),
        (
            PackOptions {
                alignment: MAX_ALIGNMENT,
                ..PackOptions::default()
            },
            b"a".to_vec(),
            Compression::Stored,
        ),
        (
            PackOptions {
                chunk_size: MIN_ZSTD_CHUNK,
                ..PackOptions::default()
            },
            vec![7_u8; 100_000],
            Compression::Zstd,
        ),
        (
            PackOptions {
                chunk_size: MAX_ZSTD_CHUNK,
                ..PackOptions::default()
            },
            b"small".to_vec(),
            Compression::Zstd,
        ),
    ] {
        let (_dir, path) = write_pack(&[("a", data.clone(), method)], options);
        let source = PackageSource::open(&path).unwrap();
        assert_eq!(
            source.read(&RelPath::new("a").unwrap()).unwrap(),
            Bytes::from(data)
        );
        source.verify(true).unwrap();
    }
}

#[test]
fn pack_writer_ignores_bytes_beyond_len() {
    let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1, PackOptions::default()).unwrap();
    writer
        .add_file("a", 3, Cursor::new(b"abcdef"), Compression::Stored)
        .unwrap();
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

#[test]
fn pack_writer_can_disable_content_hashes() {
    let bytes = pack_bytes(
        &[("a", b"data".to_vec(), Compression::Stored)],
        PackOptions {
            content_hash: false,
            ..PackOptions::default()
        },
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("game.pak");
    std::fs::write(&path, bytes).unwrap();

    let source = PackageSource::open(&path).unwrap();
    assert_eq!(
        source.read(&RelPath::new("a").unwrap()).unwrap(),
        Bytes::from_static(b"data")
    );
    source.verify(true).unwrap();
}

#[test]
fn corrupt_zstd_chunk_is_rejected_on_read() {
    let (_dir, path) = write_pack(
        &[("a.bin", b"some repeated data".to_vec(), Compression::Zstd)],
        PackOptions::default(),
    );
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[0] ^= 0xff;
    std::fs::write(&path, bytes).unwrap();

    let source = PackageSource::open(&path).unwrap();
    assert!(matches!(
        source.read(&RelPath::new("a.bin").unwrap()),
        Err(VfsError::CorruptPack { .. })
    ));
    assert!(matches!(
        source.verify(true),
        Err(VfsError::CorruptPack { .. })
    ));
}

#[test]
fn corrupt_stored_data_is_caught_by_full_verify() {
    let (_dir, path) = write_pack(
        &[("a.bin", b"stored data".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[0] ^= 0xff;
    std::fs::write(&path, bytes).unwrap();

    let source = PackageSource::open(&path).unwrap();
    assert_ne!(
        source.read(&RelPath::new("a.bin").unwrap()).unwrap(),
        Bytes::from_static(b"stored data")
    );
    assert!(matches!(
        source.verify(true),
        Err(VfsError::CorruptPack { .. })
    ));
}
