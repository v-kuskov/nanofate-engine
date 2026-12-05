use std::{
    fs,
    io::{self, Cursor},
    num::NonZeroUsize,
    ops::Range,
    sync::Arc,
};

use async_pool::Executor;
use bytes::Bytes;
use tempfile::tempdir;
use vfs::{
    Compression, DirSource, MemorySource, Mount, MountPoint, PackOptions, PackWriter,
    PackageSource, PathError, RelPath, Source, Vfs, VfsError, VfsPath,
};

const TRAILER_LEN: usize = 30;
type Mutation = Box<dyn Fn(&mut Vec<u8>)>;

fn span(start: u64, end: u64) -> Range<u64> {
    Range { start, end }
}

fn pack_bytes(entries: &[(&str, Vec<u8>, Compression)], options: PackOptions) -> Vec<u8> {
    let cursor = Cursor::new(Vec::new());
    let mut writer = PackWriter::new(cursor, 7, options).unwrap();
    for (path, data, method) in entries {
        writer
            .add_file(path, data.len() as u64, Cursor::new(data), *method)
            .unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn write_pack(
    entries: &[(&str, Vec<u8>, Compression)],
    options: PackOptions,
) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.pak");
    fs::write(&path, pack_bytes(entries, options)).unwrap();
    (dir, path)
}

#[test]
fn pack_round_trip_reads_exactly() {
    let big: Vec<u8> = (0..200_000).map(|index| (index % 251) as u8).collect();
    let (dir, path) = write_pack(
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
        source
            .read(&vfs::RelPath::new("empty.txt").unwrap())
            .unwrap(),
        Bytes::new()
    );
    assert_eq!(
        source
            .read(&vfs::RelPath::new("small.txt").unwrap())
            .unwrap(),
        Bytes::from_static(b"small")
    );
    assert_eq!(
        source.read(&vfs::RelPath::new("big.bin").unwrap()).unwrap(),
        Bytes::from(big.clone())
    );
    assert_eq!(
        source
            .read_range(&vfs::RelPath::new("big.bin").unwrap(), 100..1000)
            .unwrap(),
        Bytes::from(big[100..1000].to_vec())
    );
    assert!(matches!(
        source.read_range(
            &vfs::RelPath::new("big.bin").unwrap(),
            0..big.len() as u64 + 1
        ),
        Err(vfs::VfsError::OutOfRange)
    ));
    source.verify(true).unwrap();
    drop(dir);
}

#[test]
fn pack_directory_listing_merges_implicit_directories() {
    let (dir, path) = write_pack(
        &[
            ("a.txt", b"a".to_vec(), Compression::Stored),
            ("sub/b.txt", b"b".to_vec(), Compression::Stored),
            ("sub/deep/c.txt", b"c".to_vec(), Compression::Stored),
        ],
        PackOptions::default(),
    );

    let source = PackageSource::open(&path).unwrap();
    let root = source.read_dir(&vfs::RelPath::new("").unwrap()).unwrap();
    assert_eq!(
        root.iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["a.txt", "sub"]
    );
    assert!(root[1].is_dir);
    let sub = source.read_dir(&vfs::RelPath::new("sub").unwrap()).unwrap();
    assert_eq!(
        sub.iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["b.txt", "deep"]
    );
    drop(dir);
}

#[test]
fn mount_priority_and_fallthrough() {
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let low = Arc::new(MemorySource::new());
    low.insert("a.txt", "low").unwrap();
    low.insert("only-low.txt", "low").unwrap();
    let high = Arc::new(MemorySource::new());
    high.insert("a.txt", "high").unwrap();

    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source: low,
            priority: 0,
            writable: false,
        })
        .unwrap();
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source: high,
            priority: 10,
            writable: false,
        })
        .unwrap();
    let vfs = builder.build();

    let executor = Executor::new(NonZeroUsize::new(1).unwrap());
    let a = executor
        .block_on(vfs.load(&VfsPath::new("/res/a.txt").unwrap()))
        .unwrap();
    assert_eq!(&a[..], b"high");
    let only = executor
        .block_on(vfs.load(&VfsPath::new("/res/only-low.txt").unwrap()))
        .unwrap();
    assert_eq!(&only[..], b"low");
    assert!(
        executor
            .block_on(vfs.exists(&VfsPath::new("/res/a.txt").unwrap()))
            .unwrap()
    );
    assert!(
        !executor
            .block_on(vfs.exists(&VfsPath::new("/res/missing").unwrap()))
            .unwrap()
    );
    assert!(
        vfs.mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source: Arc::new(MemorySource::new()),
            priority: 10,
            writable: false,
        })
        .is_err()
    );
}

#[test]
fn memory_save_and_read_dir() {
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/user").unwrap(),
            source: source.clone(),
            priority: 0,
            writable: true,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());

    executor
        .block_on(vfs.save(
            &VfsPath::new("/user/sub/a.txt").unwrap(),
            Bytes::from_static(b"data"),
        ))
        .unwrap();
    assert_eq!(
        executor
            .block_on(vfs.load(&VfsPath::new("/user/sub/a.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"data")
    );
    let entries = executor
        .block_on(vfs.read_dir(&VfsPath::new("/user").unwrap()))
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "sub");
    assert!(entries[0].is_dir);
}

#[test]
fn dir_source_save_and_range() {
    let dir = tempdir().unwrap();
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount::dir("/data", dir.path(), 0).unwrap().writable(true))
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());

    executor
        .block_on(vfs.save(
            &VfsPath::new("/data/sub/a.bin").unwrap(),
            Bytes::from_static(b"abcdef"),
        ))
        .unwrap();
    assert_eq!(fs::read(dir.path().join("sub/a.bin")).unwrap(), b"abcdef");
    assert_eq!(
        executor
            .block_on(vfs.load(&VfsPath::new("/data/sub/a.bin").unwrap()))
            .unwrap(),
        Bytes::from_static(b"abcdef")
    );
    let mut file = executor
        .block_on(vfs.open(&VfsPath::new("/data/sub/a.bin").unwrap()))
        .unwrap();
    assert_eq!(
        executor.block_on(file.read_range(1..4)).unwrap(),
        Bytes::from_static(b"bcd")
    );
    assert_eq!(
        executor.block_on(file.read_chunk()).unwrap().unwrap(),
        Bytes::from_static(b"abcdef")
    );
    assert!(executor.block_on(file.read_chunk()).unwrap().is_none());
}

#[cfg(unix)]
#[test]
fn dir_source_rejects_symlinks() {
    use std::os::unix::fs::symlink;

    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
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
}

#[test]
fn pack_corruption_matrix() {
    let base = pack_bytes(
        &[("a.txt", b"data".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );

    fn trailer_start(bytes: &[u8]) -> usize {
        bytes.len() - TRAILER_LEN
    }
    fn header_len(bytes: &[u8]) -> usize {
        let start = trailer_start(bytes);
        u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap()) as usize
    }
    fn header_start(bytes: &[u8]) -> usize {
        bytes.len() - TRAILER_LEN - header_len(bytes)
    }
    fn index_offset(bytes: &[u8]) -> usize {
        let start = trailer_start(bytes) + 4;
        u64::from_le_bytes(bytes[start..start + 8].try_into().unwrap()) as usize
    }

    let cases: Vec<(&str, Mutation)> = vec![
        (
            "trailer magic",
            Box::new(|bytes| *bytes.last_mut().unwrap() ^= 0xff),
        ),
        (
            "trailer format version",
            Box::new(|bytes| {
                let start = trailer_start(bytes) + 20;
                bytes[start..start + 2].copy_from_slice(&99_u16.to_le_bytes());
            }),
        ),
        (
            "trailer header length",
            Box::new(|bytes| {
                let start = trailer_start(bytes);
                bytes[start..start + 4].copy_from_slice(&0_u32.to_le_bytes());
            }),
        ),
        (
            "trailer index offset",
            Box::new(|bytes| {
                let start = trailer_start(bytes) + 4;
                bytes[start..start + 8].copy_from_slice(&1_u64.to_le_bytes());
            }),
        ),
        (
            "trailer index size",
            Box::new(|bytes| {
                let start = trailer_start(bytes) + 12;
                bytes[start..start + 8].copy_from_slice(&0_u64.to_le_bytes());
            }),
        ),
        (
            "header magic",
            Box::new(|bytes| {
                let index = header_start(bytes);
                bytes[index] ^= 0xff;
            }),
        ),
        (
            "header format version",
            Box::new(|bytes| {
                let start = header_start(bytes) + 8;
                bytes[start..start + 2].copy_from_slice(&99_u16.to_le_bytes());
            }),
        ),
        (
            "header pack version",
            Box::new(|bytes| {
                let start = header_start(bytes) + 14;
                bytes[start..start + 4].copy_from_slice(&0_u32.to_le_bytes());
            }),
        ),
        (
            "header index hash",
            Box::new(|bytes| {
                let index = header_start(bytes) + 42;
                bytes[index] ^= 0xff;
            }),
        ),
        (
            "index bytes",
            Box::new(|bytes| {
                let index = index_offset(bytes);
                bytes[index] ^= 0xff;
            }),
        ),
        (
            "truncated",
            Box::new(|bytes| {
                bytes.pop();
            }),
        ),
        ("trailing byte", Box::new(|bytes| bytes.push(0))),
    ];

    for (name, mutate) in cases {
        let mut bytes = base.clone();
        mutate(&mut bytes);
        let dir = tempdir().unwrap();
        let path = dir.path().join("broken.pak");
        fs::write(&path, bytes).unwrap();
        assert!(
            matches!(
                PackageSource::open(&path),
                Err(VfsError::CorruptPack { .. })
            ),
            "{name}"
        );
    }
}

#[test]
fn corrupt_zstd_data_is_rejected_on_read() {
    let (dir, path) = write_pack(
        &[("a.bin", b"some repeated data".to_vec(), Compression::Zstd)],
        PackOptions::default(),
    );
    let mut bytes = fs::read(&path).unwrap();
    bytes[0] ^= 0xff;
    let broken = dir.path().join("broken.pak");
    fs::write(&broken, bytes).unwrap();

    let source = PackageSource::open(&broken).unwrap();
    assert!(matches!(
        source.read(&RelPath::new("a.bin").unwrap()),
        Err(VfsError::CorruptPack { .. })
    ));
}

#[test]
fn corrupt_stored_data_is_caught_by_full_verify() {
    let (dir, path) = write_pack(
        &[("a.bin", b"stored data".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );
    let mut bytes = fs::read(&path).unwrap();
    bytes[0] ^= 0xff;
    let broken = dir.path().join("broken.pak");
    fs::write(&broken, bytes).unwrap();

    let source = PackageSource::open(&broken).unwrap();
    assert_ne!(
        source.read(&RelPath::new("a.bin").unwrap()).unwrap(),
        Bytes::from_static(b"stored data")
    );
    assert!(matches!(
        source.verify(true),
        Err(VfsError::CorruptPack { .. })
    ));
}

#[test]
fn load_many_preserves_order_and_errors() {
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let source = Arc::new(MemorySource::new());
    source.insert("a", "a").unwrap();
    source.insert("b", "b").unwrap();
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/").unwrap(),
            source,
            priority: 0,
            writable: false,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());

    let paths = [
        VfsPath::new("/a").unwrap(),
        VfsPath::new("/missing").unwrap(),
        VfsPath::new("/b").unwrap(),
    ];
    let results = executor.block_on(vfs.load_many(&paths));
    assert_eq!(results[0].as_ref().unwrap().as_ref(), b"a");
    assert!(matches!(results[1], Err(vfs::VfsError::NotFound)));
    assert_eq!(results[2].as_ref().unwrap().as_ref(), b"b");
}

#[test]
fn virtual_mount_points_appear_in_read_dir() {
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source,
            priority: 0,
            writable: false,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());
    let entries = executor
        .block_on(vfs.read_dir(&VfsPath::new("/").unwrap()))
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "res");
    assert!(entries[0].is_dir);
}

#[test]
fn empty_pack_has_a_root_directory() {
    let (dir, path) = write_pack(&[], PackOptions::default());
    let source = PackageSource::open(&path).unwrap();
    assert!(
        source
            .metadata(&vfs::RelPath::new("").unwrap())
            .unwrap()
            .is_dir
    );
    assert!(
        source
            .read_dir(&vfs::RelPath::new("").unwrap())
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        source.read(&vfs::RelPath::new("").unwrap()),
        Err(vfs::VfsError::IsADirectory)
    ));
    drop(dir);
}

#[test]
fn pack_rejects_file_and_directory_at_the_same_path() {
    let cursor = Cursor::new(Vec::new());
    let mut writer = PackWriter::new(cursor, 1, PackOptions::default()).unwrap();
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

    let cursor = Cursor::new(Vec::new());
    let mut writer = PackWriter::new(cursor, 1, PackOptions::default()).unwrap();
    writer
        .add_file("a/b", 1, Cursor::new(b"b"), Compression::Stored)
        .unwrap();
    assert!(matches!(
        writer.add_file("a", 1, Cursor::new(b"a"), Compression::Stored),
        Err(VfsError::Config(_))
    ));
}

#[test]
fn save_refuses_a_read_only_pack_above_a_writable_directory() {
    let (pack_dir, pack_path) = write_pack(
        &[("a.txt", b"pack".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );
    let data_dir = tempdir().unwrap();
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount::pack("/res", &pack_path, 10).unwrap())
        .unwrap();
    builder
        .mount(
            Mount::dir("/res", data_dir.path(), 0)
                .unwrap()
                .writable(true),
        )
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());
    assert!(matches!(
        executor.block_on(vfs.save(
            &VfsPath::new("/res/a.txt").unwrap(),
            Bytes::from_static(b"new")
        )),
        Err(vfs::VfsError::ReadOnly)
    ));
    drop(pack_dir);
}

#[test]
fn a_file_survives_unmount() {
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let source = Arc::new(MemorySource::new());
    source.insert("a.txt", "data").unwrap();
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source,
            priority: 0,
            writable: false,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());
    let mut file = executor
        .block_on(vfs.open(&VfsPath::new("/res/a.txt").unwrap()))
        .unwrap();
    vfs.unmount(&MountPoint::new("/res").unwrap(), 0).unwrap();
    assert_eq!(
        executor.block_on(file.read_chunk()).unwrap().unwrap(),
        Bytes::from_static(b"data")
    );
}

#[test]
fn concurrent_mounts_do_not_lose_updates() {
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let vfs = Arc::new(Vfs::builder(io).build());
    let first = Arc::new(MemorySource::new());
    first.insert("a", "a").unwrap();
    let second = Arc::new(MemorySource::new());
    second.insert("b", "b").unwrap();

    std::thread::scope(|scope| {
        let first_vfs = Arc::clone(&vfs);
        let first = Arc::clone(&first);
        scope.spawn(move || {
            first_vfs
                .mount(Mount {
                    point: MountPoint::new("/a").unwrap(),
                    source: first,
                    priority: 0,
                    writable: false,
                })
                .unwrap();
        });
        let second_vfs = Arc::clone(&vfs);
        let second = Arc::clone(&second);
        scope.spawn(move || {
            second_vfs
                .mount(Mount {
                    point: MountPoint::new("/b").unwrap(),
                    source: second,
                    priority: 0,
                    writable: false,
                })
                .unwrap();
        });
    });

    let executor = Executor::new(NonZeroUsize::new(1).unwrap());
    assert_eq!(
        executor
            .block_on(vfs.load(&VfsPath::new("/a/a").unwrap()))
            .unwrap(),
        Bytes::from_static(b"a")
    );
    assert_eq!(
        executor
            .block_on(vfs.load(&VfsPath::new("/b/b").unwrap()))
            .unwrap(),
        Bytes::from_static(b"b")
    );
}

#[test]
fn mount_pack_loads_a_runtime_pack() {
    let (dir, path) = write_pack(
        &[("a.txt", b"runtime".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let vfs = Vfs::builder(io).build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());
    executor.block_on(vfs.mount_pack("/res", &path, 0)).unwrap();
    assert_eq!(
        executor
            .block_on(vfs.load(&VfsPath::new("/res/a.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"runtime")
    );
    drop(dir);
}

#[test]
fn directory_over_file_keeps_the_directory() {
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let high = Arc::new(MemorySource::new());
    high.insert("a/b", "b").unwrap();
    let low = Arc::new(MemorySource::new());
    low.insert("a", "file").unwrap();
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source: high,
            priority: 10,
            writable: false,
        })
        .unwrap();
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source: low,
            priority: 0,
            writable: false,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());
    let entries = executor
        .block_on(vfs.read_dir(&VfsPath::new("/res/a").unwrap()))
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "b");
}

#[test]
fn file_over_directory_is_not_a_directory() {
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let high = Arc::new(MemorySource::new());
    high.insert("a", "file").unwrap();
    let low = Arc::new(MemorySource::new());
    low.insert("a/b", "b").unwrap();
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source: high,
            priority: 10,
            writable: false,
        })
        .unwrap();
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source: low,
            priority: 0,
            writable: false,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());
    assert!(matches!(
        executor.block_on(vfs.read_dir(&VfsPath::new("/res/a").unwrap())),
        Err(vfs::VfsError::NotADirectory)
    ));
}

#[test]
fn pack_zstd_multi_chunk_reads_and_ranges() {
    let data: Vec<u8> = (0..700_000).map(|index| (index % 251) as u8).collect();
    let (dir, path) = write_pack(
        &[("big.bin", data.clone(), Compression::Zstd)],
        PackOptions {
            chunk_size: 64 * 1024,
            ..PackOptions::default()
        },
    );

    let source = PackageSource::open(&path).unwrap();
    let metadata = source.pack_metadata();
    assert_eq!(metadata.entry_count, 1);
    assert_eq!(metadata.chunk_count, 11);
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
    drop(dir);
}

#[test]
fn package_source_metadata_and_directory_errors() {
    let (dir, path) = write_pack(
        &[
            ("a.txt", b"abc".to_vec(), Compression::Stored),
            ("dir/b.txt", b"b".to_vec(), Compression::Stored),
        ],
        PackOptions::default(),
    );
    let source = PackageSource::open(&path).unwrap();

    let file = source.metadata(&RelPath::new("a.txt").unwrap()).unwrap();
    assert_eq!(file.len, 3);
    assert!(file.is_file);
    assert!(!file.is_dir);

    let directory = source.metadata(&RelPath::new("dir").unwrap()).unwrap();
    assert_eq!(directory.len, 0);
    assert!(directory.is_dir);
    assert!(!directory.is_file);

    let root = source.metadata(&RelPath::new("").unwrap()).unwrap();
    assert!(root.is_dir);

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
    assert_eq!(names, [("a.txt".into(), false), ("dir".into(), true)]);
    assert!(matches!(
        source.read_dir(&RelPath::new("a.txt").unwrap()),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        source.read_dir(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));
    source.verify(false).unwrap();
    drop(dir);
}

#[test]
fn file_chunks_ranges_and_errors() {
    let data: Vec<u8> = (0..600_000).map(|index| (index % 253) as u8).collect();
    let source = Arc::new(MemorySource::new());
    source.insert("big.bin", data.clone()).unwrap();
    source.insert("dir/child.txt", "child").unwrap();

    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source,
            priority: 0,
            writable: false,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());

    let mut file = executor
        .block_on(vfs.open(&VfsPath::new("/res/big.bin").unwrap()))
        .unwrap();
    assert_eq!(file.len(), 600_000);
    assert!(!file.is_empty());

    let mut chunks = Vec::new();
    while let Some(chunk) = executor.block_on(file.read_chunk()).unwrap() {
        chunks.push(chunk.len());
    }
    assert_eq!(chunks, [262_144, 262_144, 75_712]);
    assert!(executor.block_on(file.read_chunk()).unwrap().is_none());
    assert_eq!(
        executor.block_on(file.read_range(0..3)).unwrap(),
        Bytes::copy_from_slice(&data[0..3])
    );
    assert_eq!(
        executor.block_on(file.read_range(10..10)).unwrap(),
        Bytes::new()
    );
    assert!(matches!(
        executor.block_on(file.read_range(span(10, 5))),
        Err(VfsError::OutOfRange)
    ));
    assert!(matches!(
        executor.block_on(file.read_range(0..600_001)),
        Err(VfsError::OutOfRange)
    ));
    assert!(matches!(
        executor.block_on(vfs.open(&VfsPath::new("/res").unwrap())),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        executor.block_on(vfs.open(&VfsPath::new("/res/dir").unwrap())),
        Err(VfsError::IsADirectory)
    ));
}

#[test]
fn vfs_metadata_exists_and_empty_batch() {
    let source = Arc::new(MemorySource::new());
    source.insert("file.txt", "abc").unwrap();
    source.insert("dir/child.txt", "child").unwrap();

    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source,
            priority: 0,
            writable: false,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());

    let file = executor
        .block_on(vfs.metadata(&VfsPath::new("/res/file.txt").unwrap()))
        .unwrap();
    assert_eq!(file.len, 3);
    assert!(file.is_file);
    assert!(!file.is_dir);

    let directory = executor
        .block_on(vfs.metadata(&VfsPath::new("/res/dir").unwrap()))
        .unwrap();
    assert!(directory.is_dir);
    assert!(!directory.is_file);

    assert!(matches!(
        executor.block_on(vfs.metadata(&VfsPath::new("/res/missing").unwrap())),
        Err(VfsError::NotFound)
    ));
    assert!(
        executor
            .block_on(vfs.exists(&VfsPath::new("/res/file.txt").unwrap()))
            .unwrap()
    );
    assert!(
        executor
            .block_on(vfs.exists(&VfsPath::new("/res/dir").unwrap()))
            .unwrap()
    );
    assert!(
        !executor
            .block_on(vfs.exists(&VfsPath::new("/res/missing").unwrap()))
            .unwrap()
    );

    let empty = executor.block_on(vfs.load_many(&[]));
    assert!(empty.is_empty());

    let names: Vec<_> = executor
        .block_on(vfs.read_dir(&VfsPath::new("/res").unwrap()))
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["dir", "file.txt"]);
    assert!(matches!(
        executor.block_on(vfs.read_dir(&VfsPath::new("/res/file.txt").unwrap())),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        executor.block_on(vfs.read_dir(&VfsPath::new("/res/missing").unwrap())),
        Err(VfsError::NotFound)
    ));
}

#[test]
fn source_errors_propagate_through_the_vfs() {
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/fail").unwrap(),
            source: Arc::new(FailingSource),
            priority: 0,
            writable: false,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());

    assert!(matches!(
        executor.block_on(vfs.load(&VfsPath::new("/fail/x").unwrap())),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        executor.block_on(vfs.metadata(&VfsPath::new("/fail/x").unwrap())),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        executor.block_on(vfs.exists(&VfsPath::new("/fail/x").unwrap())),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        executor.block_on(vfs.read_dir(&VfsPath::new("/fail").unwrap())),
        Err(VfsError::Io(_))
    ));
    let many = executor.block_on(vfs.load_many(&[VfsPath::new("/fail/x").unwrap()]));
    assert!(matches!(many[0], Err(VfsError::Io(_))));
}

#[test]
fn save_overwrites_and_rejects_invalid_targets() {
    let source = Arc::new(MemorySource::new());
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/user").unwrap(),
            source: source.clone(),
            priority: 0,
            writable: true,
        })
        .unwrap();
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());

    executor
        .block_on(vfs.save(
            &VfsPath::new("/user/a.txt").unwrap(),
            Bytes::from_static(b"one"),
        ))
        .unwrap();
    executor
        .block_on(vfs.save(
            &VfsPath::new("/user/a.txt").unwrap(),
            Bytes::from_static(b"two"),
        ))
        .unwrap();
    assert_eq!(
        executor
            .block_on(vfs.load(&VfsPath::new("/user/a.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"two")
    );

    source.insert("parent", "p").unwrap();
    assert!(matches!(
        executor.block_on(vfs.save(
            &VfsPath::new("/user/parent/child").unwrap(),
            Bytes::from_static(b"x")
        )),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        executor.block_on(vfs.save(&VfsPath::new("/user").unwrap(), Bytes::from_static(b"x"))),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        executor.block_on(vfs.save(
            &VfsPath::new("/missing/a").unwrap(),
            Bytes::from_static(b"x")
        )),
        Err(VfsError::NotFound)
    ));

    let read_only_dir = tempdir().unwrap();
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount::dir("/ro", read_only_dir.path(), 0).unwrap())
        .unwrap();
    let vfs = builder.build();
    assert!(matches!(
        executor.block_on(vfs.save(&VfsPath::new("/ro/a").unwrap(), Bytes::from_static(b"x"))),
        Err(VfsError::ReadOnly)
    ));
}

#[test]
fn mount_boundaries_root_and_runtime_unmount() {
    let source = Arc::new(MemorySource::new());
    source.insert("a.txt", "a").unwrap();
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source: source.clone(),
            priority: 0,
            writable: false,
        })
        .unwrap();
    assert!(matches!(
        builder.mount(Mount {
            point: MountPoint::new("/res").unwrap(),
            source: Arc::new(MemorySource::new()),
            priority: 0,
            writable: false,
        }),
        Err(VfsError::AlreadyExists)
    ));
    let vfs = builder.build();
    let executor = Executor::new(NonZeroUsize::new(1).unwrap());

    assert_eq!(
        executor
            .block_on(vfs.load(&VfsPath::new("/res/a.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"a")
    );
    assert!(matches!(
        executor.block_on(vfs.load(&VfsPath::new("/resource/a.txt").unwrap())),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        executor.block_on(vfs.load(&VfsPath::new("/res").unwrap())),
        Err(VfsError::IsADirectory)
    ));

    vfs.unmount(&MountPoint::new("/res").unwrap(), 0).unwrap();
    assert!(matches!(
        executor.block_on(vfs.load(&VfsPath::new("/res/a.txt").unwrap())),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        vfs.unmount(&MountPoint::new("/res").unwrap(), 0),
        Err(VfsError::NotFound)
    ));

    let root_source = Arc::new(MemorySource::new());
    root_source.insert("root.txt", "root").unwrap();
    let io = Executor::new(NonZeroUsize::new(2).unwrap());
    let mut builder = Vfs::builder(io);
    builder
        .mount(Mount {
            point: MountPoint::new("/").unwrap(),
            source: root_source,
            priority: 0,
            writable: false,
        })
        .unwrap();
    let root = builder.build();
    assert_eq!(
        executor
            .block_on(root.load(&VfsPath::new("/root.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"root")
    );
    assert_eq!(
        executor
            .block_on(root.read_dir(&VfsPath::new("/").unwrap()))
            .unwrap()
            .into_iter()
            .map(|entry| entry.name)
            .collect::<Vec<_>>(),
        ["root.txt"]
    );

    let (pack_dir, pack_path) = write_pack(
        &[("a", b"a".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );
    let mut builder = Vfs::builder(Executor::new(NonZeroUsize::new(2).unwrap()));
    assert!(matches!(
        builder.mount(Mount::pack("/pack", &pack_path, 0).unwrap().writable(true)),
        Err(VfsError::Config(_))
    ));
    drop(pack_dir);
}

#[test]
fn memory_source_contract() {
    let source = MemorySource::new();
    assert!(source.is_writable());
    source.insert("a/b.txt", "abc").unwrap();
    assert!(matches!(
        source.insert("a", "file"),
        Err(VfsError::IsADirectory)
    ));

    let a = source.metadata(&RelPath::new("a").unwrap()).unwrap();
    assert!(a.is_dir);
    assert!(!a.is_file);
    assert_eq!(
        source
            .metadata(&RelPath::new("a/b.txt").unwrap())
            .unwrap()
            .len,
        3
    );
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
    assert_eq!(
        source
            .read_dir(&RelPath::new("").unwrap())
            .unwrap()
            .into_iter()
            .map(|entry| entry.name)
            .collect::<Vec<_>>(),
        ["a"]
    );
    assert!(matches!(
        source.write(&RelPath::new("").unwrap(), Bytes::new()),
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
    source.insert("a", "new").unwrap();
    assert_eq!(
        source.read(&RelPath::new("a").unwrap()).unwrap(),
        Bytes::from_static(b"new")
    );
}

#[test]
fn dir_source_contract() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), b"abcdef").unwrap();
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join("sub/b.txt"), b"b").unwrap();

    let source = DirSource::new(dir.path()).unwrap();
    assert!(source.is_writable());
    assert!(source.metadata(&RelPath::new("").unwrap()).unwrap().is_dir);
    assert_eq!(
        source
            .metadata(&RelPath::new("a.txt").unwrap())
            .unwrap()
            .len,
        6
    );
    assert!(
        source
            .metadata(&RelPath::new("sub").unwrap())
            .unwrap()
            .is_dir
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
    assert!(matches!(
        source.read_dir(&RelPath::new("a.txt").unwrap()),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        source.read_dir(&RelPath::new("missing").unwrap()),
        Err(VfsError::NotFound)
    ));
    let mut names: Vec<_> = source
        .read_dir(&RelPath::new("").unwrap())
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    names.sort();
    assert_eq!(names, [("a.txt".into(), false), ("sub".into(), true)]);

    assert!(matches!(
        DirSource::new(dir.path().join("a.txt")),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        DirSource::new(dir.path().join("missing")),
        Err(VfsError::Io(_))
    ));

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
        source.write(&RelPath::new("a.txt/b").unwrap(), Bytes::new()),
        Err(VfsError::NotADirectory)
    ));
}

#[cfg(unix)]
#[test]
fn dir_source_rejects_non_utf8_names_and_symlink_writes() {
    use std::{
        ffi::OsString,
        os::unix::{ffi::OsStringExt, fs::symlink},
    };

    let dir = tempdir().unwrap();
    fs::write(dir.path().join(OsString::from_vec(vec![0xff])), b"x").unwrap();
    let source = DirSource::new(dir.path()).unwrap();
    assert!(matches!(
        source.read_dir(&RelPath::new("").unwrap()),
        Err(VfsError::InvalidPath(PathError::InvalidByte))
    ));

    let dir = tempdir().unwrap();
    symlink(dir.path().join("target"), dir.path().join("link")).unwrap();
    fs::write(dir.path().join("target"), b"target").unwrap();
    let source = DirSource::new(dir.path()).unwrap();
    assert!(matches!(
        source.write(&RelPath::new("link").unwrap(), Bytes::from_static(b"x")),
        Err(VfsError::InvalidPath(PathError::Symlink))
    ));
}

#[test]
fn pack_writer_rejects_invalid_inputs() {
    let options = PackOptions::default();
    assert!(matches!(
        PackWriter::new(Cursor::new(Vec::new()), 0, options),
        Err(VfsError::Config(_))
    ));
    for chunk_size in [0, u32::MAX] {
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
    for alignment in [0, 3] {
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
        Err(VfsError::InvalidPath(PathError::EmptyComponent))
    ));
    assert!(matches!(
        writer.add_file("A", 1, Cursor::new(b"a"), Compression::Stored),
        Err(VfsError::InvalidPath(PathError::InvalidByte))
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
fn pack_writer_can_disable_content_hashes() {
    let bytes = pack_bytes(
        &[("a", b"data".to_vec(), Compression::Stored)],
        PackOptions {
            content_hash: false,
            ..PackOptions::default()
        },
    );
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.pak");
    fs::write(&path, bytes).unwrap();

    let source = PackageSource::open(&path).unwrap();
    assert_eq!(
        source.read(&RelPath::new("a").unwrap()).unwrap(),
        Bytes::from_static(b"data")
    );
    source.verify(true).unwrap();
}

struct FailingSource;

fn failing() -> VfsError {
    VfsError::Io(io::Error::other("boom"))
}

impl Source for FailingSource {
    fn metadata(&self, _: &RelPath<'_>) -> Result<vfs::Metadata, VfsError> {
        Err(failing())
    }

    fn read(&self, _: &RelPath<'_>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_range(&self, _: &RelPath<'_>, _: Range<u64>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_dir(&self, _: &RelPath<'_>) -> Result<Vec<vfs::DirEntry>, VfsError> {
        Err(failing())
    }
}
