use std::{fs, io::Cursor, num::NonZeroUsize, sync::Arc};

use async_pool::Executor;
use bytes::Bytes;
use tempfile::tempdir;
use vfs::{
    Compression, DirSource, MemorySource, Mount, MountPoint, PackOptions, PackWriter,
    PackageSource, Source, Vfs, VfsPath,
};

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

#[test]
fn dir_source_rejects_symlinks() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    fs::write(outside.path().join("secret"), b"secret").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path().join("secret"), dir.path().join("link")).unwrap();
    #[cfg(windows)]
    {
        if std::os::windows::fs::symlink_file(
            outside.path().join("secret"),
            dir.path().join("link"),
        )
        .is_err()
        {
            return;
        }
    }

    let source = DirSource::new(dir.path()).unwrap();
    assert!(source.read(&vfs::RelPath::new("link").unwrap()).is_err());
}

#[test]
fn pack_corruption_is_rejected() {
    let (dir, path) = write_pack(
        &[("a.txt", b"a".to_vec(), Compression::Stored)],
        PackOptions::default(),
    );
    let mut bytes = fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    let broken = dir.path().join("broken.pak");
    fs::write(&broken, bytes).unwrap();
    assert!(PackageSource::open(&broken).is_err());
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
    assert!(
        writer
            .add_file("a/b", 1, Cursor::new(b"b"), Compression::Stored)
            .is_err()
    );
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
