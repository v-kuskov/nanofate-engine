mod common;

use bytes::Bytes;
use common::{
    BrokenDirectorySource, BrokenFileSource, BrokenWriteSource, FailingSource, LongReadSource,
    PanickingSource, ShortReadSource, ThreadRecordingSource, driver, memory_source, mount_at, span,
};
use vfs::{MemorySource, Metadata, Mount, MountPoint, Vfs, VfsError, VfsPath};

#[test]
fn load_reads_a_file_through_the_mount_table() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
        0,
        memory_source(&[("a.txt", "alpha")]),
    )]);

    assert_eq!(
        driver()
            .block_on(vfs.load(&VfsPath::new("/res/a.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"alpha")
    );
    assert!(matches!(
        driver().block_on(vfs.load(&VfsPath::new("/res/missing").unwrap())),
        Err(VfsError::NotFound)
    ));
    assert!(matches!(
        driver().block_on(vfs.load(&VfsPath::new("/res").unwrap())),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        driver().block_on(vfs.load(&VfsPath::new("/other/a.txt").unwrap())),
        Err(VfsError::NotFound)
    ));
}

#[test]
fn load_many_keeps_the_input_order() {
    let vfs = common::vfs_with(vec![mount_at(
        "/",
        0,
        memory_source(&[("a", "a"), ("b", "b")]),
    )]);
    let driver = driver();

    let paths = [
        VfsPath::new("/b").unwrap(),
        VfsPath::new("/missing").unwrap(),
        VfsPath::new("/a").unwrap(),
    ];
    let results = driver.block_on(vfs.load_many(&paths));
    assert_eq!(results[0].as_ref().unwrap().as_ref(), b"b");
    assert!(matches!(results[1], Err(VfsError::NotFound)));
    assert_eq!(results[2].as_ref().unwrap().as_ref(), b"a");

    assert!(driver.block_on(vfs.load_many(&[])).is_empty());
}

#[test]
fn metadata_and_exists_report_files_and_directories() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
        0,
        memory_source(&[("file.txt", "abc"), ("dir/child.txt", "child")]),
    )]);
    let driver = driver();

    let file = driver
        .block_on(vfs.metadata(&VfsPath::new("/res/file.txt").unwrap()))
        .unwrap();
    assert_eq!(file, Metadata::File { len: 3 });

    let directory = driver
        .block_on(vfs.metadata(&VfsPath::new("/res/dir").unwrap()))
        .unwrap();
    assert_eq!(directory, Metadata::Directory);

    assert!(matches!(
        driver.block_on(vfs.metadata(&VfsPath::new("/res/missing").unwrap())),
        Err(VfsError::NotFound)
    ));

    assert!(
        driver
            .block_on(vfs.exists(&VfsPath::new("/res/file.txt").unwrap()))
            .unwrap()
    );
    assert!(
        driver
            .block_on(vfs.exists(&VfsPath::new("/res/dir").unwrap()))
            .unwrap()
    );
    assert!(
        !driver
            .block_on(vfs.exists(&VfsPath::new("/res/missing").unwrap()))
            .unwrap()
    );
}

#[test]
fn read_dir_lists_a_directory_and_rejects_files() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
        0,
        memory_source(&[("file.txt", "abc"), ("dir/child.txt", "child")]),
    )]);
    let driver = driver();

    let names: Vec<_> = driver
        .block_on(vfs.read_dir(&VfsPath::new("/res").unwrap()))
        .unwrap()
        .into_iter()
        .map(|entry| (entry.name, entry.is_dir))
        .collect();
    assert_eq!(
        names,
        [("dir".to_owned(), true), ("file.txt".to_owned(), false)]
    );

    assert!(matches!(
        driver.block_on(vfs.read_dir(&VfsPath::new("/res/file.txt").unwrap())),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        driver.block_on(vfs.read_dir(&VfsPath::new("/res/missing").unwrap())),
        Err(VfsError::NotFound)
    ));
}

#[test]
fn read_dir_merges_mounts_at_the_same_point() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", 10, memory_source(&[("a/b", "b")])),
        mount_at("/res", 0, memory_source(&[("a", "file")])),
    ]);
    let driver = driver();

    let names: Vec<_> = driver
        .block_on(vfs.read_dir(&VfsPath::new("/res/a").unwrap()))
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

    assert!(matches!(
        driver().block_on(vfs.read_dir(&VfsPath::new("/res/a").unwrap())),
        Err(VfsError::NotADirectory)
    ));
}

#[test]
fn read_dir_takes_the_entry_kind_from_the_highest_mount() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", 10, memory_source(&[("a", "file")])),
        mount_at("/res", 0, memory_source(&[("a/b", "b")])),
    ]);

    let entries = driver()
        .block_on(vfs.read_dir(&VfsPath::new("/res").unwrap()))
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "a");
    assert!(!entries[0].is_dir);
}

#[test]
fn open_reads_chunks_and_ranges() {
    let data: Vec<u8> = (0..600_000).map(|index| (index % 253) as u8).collect();
    let source = memory_source(&[("dir/child.txt", "child")]);
    source.insert("big.bin", data.clone()).unwrap();
    let vfs = common::vfs_with(vec![mount_at("/res", 0, source)]);
    let driver = driver();

    let mut file = driver
        .block_on(vfs.open(&VfsPath::new("/res/big.bin").unwrap()))
        .unwrap();
    assert_eq!(file.len(), data.len() as u64);
    assert!(!file.is_empty());

    let mut chunks = Vec::new();
    let mut read = Vec::new();
    while let Some(chunk) = driver.block_on(file.read_chunk()).unwrap() {
        chunks.push(chunk.len());
        read.extend_from_slice(&chunk);
    }
    assert!(chunks.len() > 1);
    assert!(chunks.iter().all(|&len| len <= 262_144));
    assert_eq!(read, data);
    assert!(driver.block_on(file.read_chunk()).unwrap().is_none());

    assert_eq!(
        driver.block_on(file.read_range(0..3)).unwrap(),
        Bytes::copy_from_slice(&data[0..3])
    );
    assert_eq!(
        driver.block_on(file.read_range(10..10)).unwrap(),
        Bytes::new()
    );
    assert!(matches!(
        driver.block_on(file.read_range(span(10, 5))),
        Err(VfsError::OutOfRange)
    ));
    assert!(matches!(
        driver.block_on(file.read_range(0..600_001)),
        Err(VfsError::OutOfRange)
    ));
}

#[test]
fn an_empty_file_has_no_chunks() {
    let vfs = common::vfs_with(vec![mount_at("/res", 0, memory_source(&[("empty", "")]))]);
    let driver = driver();

    let mut file = driver
        .block_on(vfs.open(&VfsPath::new("/res/empty").unwrap()))
        .unwrap();
    assert!(file.is_empty());
    assert!(driver.block_on(file.read_chunk()).unwrap().is_none());
}

#[test]
fn open_rejects_directories() {
    let vfs = common::vfs_with(vec![mount_at(
        "/res",
        0,
        memory_source(&[("dir/child.txt", "child")]),
    )]);
    let driver = driver();

    assert!(matches!(
        driver.block_on(vfs.open(&VfsPath::new("/res").unwrap())),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        driver.block_on(vfs.open(&VfsPath::new("/res/dir").unwrap())),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        driver.block_on(vfs.open(&VfsPath::new("/res/missing").unwrap())),
        Err(VfsError::NotFound)
    ));
}

#[test]
fn save_writes_through_a_writable_mount() {
    let source = std::sync::Arc::new(MemorySource::new());
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/user").unwrap(),
        source: source.clone(),
        priority: 0,
        writable: true,
    }]);
    let driver = driver();

    driver
        .block_on(vfs.save(
            &VfsPath::new("/user/sub/a.txt").unwrap(),
            Bytes::from_static(b"data"),
        ))
        .unwrap();

    assert_eq!(
        driver
            .block_on(vfs.load(&VfsPath::new("/user/sub/a.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"data")
    );
    let entries = driver
        .block_on(vfs.read_dir(&VfsPath::new("/user").unwrap()))
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "sub");
    assert!(entries[0].is_dir);
}

#[test]
fn save_overwrites_and_rejects_invalid_targets() {
    let source = std::sync::Arc::new(MemorySource::new());
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/user").unwrap(),
        source: source.clone(),
        priority: 0,
        writable: true,
    }]);
    let driver = driver();
    let path = VfsPath::new("/user/a.txt").unwrap();

    driver
        .block_on(vfs.save(&path, Bytes::from_static(b"one")))
        .unwrap();
    driver
        .block_on(vfs.save(&path, Bytes::from_static(b"two")))
        .unwrap();
    assert_eq!(
        driver.block_on(vfs.load(&path)).unwrap(),
        Bytes::from_static(b"two")
    );

    source.insert("parent", "p").unwrap();
    assert!(matches!(
        driver.block_on(vfs.save(
            &VfsPath::new("/user/parent/child").unwrap(),
            Bytes::from_static(b"x")
        )),
        Err(VfsError::NotADirectory)
    ));
    assert!(matches!(
        driver.block_on(vfs.save(&VfsPath::new("/user").unwrap(), Bytes::from_static(b"x"))),
        Err(VfsError::IsADirectory)
    ));
    assert!(matches!(
        driver.block_on(vfs.save(
            &VfsPath::new("/missing/a").unwrap(),
            Bytes::from_static(b"x")
        )),
        Err(VfsError::NotFound)
    ));
}

#[test]
fn save_through_a_read_only_mount_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let vfs = common::vfs_with(vec![Mount::dir("/ro", dir.path(), 0).unwrap()]);

    assert!(matches!(
        driver().block_on(vfs.save(&VfsPath::new("/ro/a").unwrap(), Bytes::from_static(b"x"))),
        Err(VfsError::ReadOnly)
    ));
    assert!(!dir.path().join("a").exists());
}

#[test]
fn a_directory_stops_the_fallthrough() {
    let vfs = common::vfs_with(vec![
        mount_at("/res", 10, memory_source(&[("x/y", "y")])),
        mount_at("/res", 0, memory_source(&[("x", "file")])),
    ]);
    let driver = driver();
    let path = VfsPath::new("/res/x").unwrap();

    assert!(matches!(
        driver.block_on(vfs.load(&path)),
        Err(VfsError::IsADirectory)
    ));
    assert!(
        driver.block_on(vfs.metadata(&path)).unwrap().is_dir(),
        "the higher mount hides the lower file"
    );
    assert!(matches!(
        driver.block_on(vfs.open(&path)),
        Err(VfsError::IsADirectory)
    ));
}

#[test]
fn source_errors_propagate_through_the_vfs() {
    let vfs = common::vfs_with(vec![mount_at(
        "/fail",
        0,
        std::sync::Arc::new(FailingSource),
    )]);
    let driver = driver();
    let path = VfsPath::new("/fail/x").unwrap();

    assert!(matches!(
        driver.block_on(vfs.load(&path)),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        driver.block_on(vfs.metadata(&path)),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        driver.block_on(vfs.exists(&path)),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        driver.block_on(vfs.read_dir(&VfsPath::new("/fail").unwrap())),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        driver.block_on(vfs.open(&path)),
        Err(VfsError::Io(_))
    ));
    let many = driver.block_on(vfs.load_many(&[path]));
    assert!(matches!(many[0], Err(VfsError::Io(_))));
}

#[test]
fn range_errors_propagate_through_an_open_file() {
    let vfs = common::vfs_with(vec![mount_at(
        "/fail",
        0,
        std::sync::Arc::new(BrokenFileSource),
    )]);
    let driver = driver();

    let mut file = driver
        .block_on(vfs.open(&VfsPath::new("/fail/a").unwrap()))
        .unwrap();
    assert_eq!(file.len(), 4);
    assert!(matches!(
        driver.block_on(file.read_chunk()),
        Err(VfsError::Io(_))
    ));
    assert!(matches!(
        driver.block_on(file.read_range(0..4)),
        Err(VfsError::Io(_))
    ));
}

#[test]
fn directory_errors_propagate_through_the_vfs() {
    let vfs = common::vfs_with(vec![mount_at(
        "/fail",
        0,
        std::sync::Arc::new(BrokenDirectorySource),
    )]);

    assert!(matches!(
        driver().block_on(vfs.read_dir(&VfsPath::new("/fail").unwrap())),
        Err(VfsError::Io(_))
    ));
}

#[test]
fn a_short_read_is_an_error() {
    let vfs = common::vfs_with(vec![mount_at(
        "/short",
        0,
        std::sync::Arc::new(ShortReadSource),
    )]);
    let driver = driver();

    let mut file = driver
        .block_on(vfs.open(&VfsPath::new("/short/a").unwrap()))
        .unwrap();
    assert!(matches!(
        driver.block_on(file.read_chunk()),
        Err(VfsError::ShortRead)
    ));
    assert!(matches!(
        driver.block_on(file.read_chunk()),
        Err(VfsError::ShortRead)
    ));
    assert!(matches!(
        driver.block_on(file.read_range(span(0, 4))),
        Err(VfsError::ShortRead)
    ));

    let vfs = common::vfs_with(vec![mount_at(
        "/long",
        0,
        std::sync::Arc::new(LongReadSource),
    )]);
    let file = driver
        .block_on(vfs.open(&VfsPath::new("/long/a").unwrap()))
        .unwrap();
    assert!(matches!(
        driver.block_on(file.read_range(span(0, 4))),
        Err(VfsError::ShortRead)
    ));
}

#[test]
fn save_errors_propagate_from_the_source() {
    let vfs = common::vfs_with(vec![Mount {
        point: MountPoint::new("/fail").unwrap(),
        source: std::sync::Arc::new(BrokenWriteSource),
        priority: 0,
        writable: true,
    }]);

    assert!(matches!(
        driver().block_on(vfs.save(&VfsPath::new("/fail/a").unwrap(), Bytes::from_static(b"x"))),
        Err(VfsError::Io(_))
    ));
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

    let mut builder = Vfs::builder(common::executor());
    builder.config(&config).unwrap();
    let vfs = builder.build();

    assert_eq!(
        driver()
            .block_on(vfs.load(&VfsPath::new("/res/hello.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"hello")
    );
}

#[test]
fn a_panicking_source_reaches_the_caller_and_the_executor_survives() {
    let vfs = common::vfs_with(vec![
        mount_at("/boom", 0, std::sync::Arc::new(PanickingSource)),
        mount_at("/ok", 0, memory_source(&[("a.txt", "a")])),
    ]);
    let driver = driver();

    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = driver.block_on(vfs.load(&VfsPath::new("/boom/a.txt").unwrap()));
    }));
    assert!(panicked.is_err());
    assert_eq!(
        driver
            .block_on(vfs.load(&VfsPath::new("/ok/a.txt").unwrap()))
            .unwrap(),
        Bytes::from_static(b"a")
    );
}

#[test]
fn every_read_reaches_its_source_on_a_worker_thread() {
    let source = ThreadRecordingSource::new();
    let vfs = common::vfs_with(vec![mount_at("/rec", 0, source.clone())]);
    let driver = driver();
    let caller = std::thread::current().id();

    let file = VfsPath::new("/rec/a.txt").unwrap();
    let _ = driver.block_on(vfs.load(&file));
    let _ = driver.block_on(vfs.metadata(&file));
    let _ = driver.block_on(vfs.exists(&file));
    let _ = driver.block_on(vfs.read_dir(&VfsPath::new("/rec").unwrap()));
    let open = driver.block_on(vfs.open(&file)).unwrap();
    let _ = driver.block_on(open.read_range(span(0, 1)));
    let mut open = open;
    let _ = driver.block_on(open.read_chunk());

    let threads = source.threads();
    assert!(threads.len() >= 7);
    assert!(threads.iter().all(|thread| thread != &caller));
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

    let mut builder = Vfs::builder(common::executor());
    assert!(matches!(
        builder.config(&config),
        Err(VfsError::AlreadyExists)
    ));

    let vfs = builder.build();
    assert!(matches!(
        driver().block_on(vfs.metadata(&VfsPath::new("/a").unwrap())),
        Err(VfsError::NotFound)
    ));
}
