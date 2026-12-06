#![allow(dead_code)]

use std::{
    fs,
    io::{self, Cursor},
    num::NonZeroUsize,
    ops::Range,
    path::PathBuf,
    sync::Arc,
};

use async_pool::Executor;
use bytes::Bytes;
use tempfile::{TempDir, tempdir};
use vfs::{
    Compression, DirEntry, MemorySource, Metadata, Mount, MountPoint, PackOptions, PackWriter,
    RelPath, Source, Vfs, VfsError,
};

pub fn span(start: u64, end: u64) -> Range<u64> {
    Range { start, end }
}

pub fn executor() -> Executor {
    Executor::new(NonZeroUsize::new(2).unwrap())
}

pub fn driver() -> Executor {
    Executor::new(NonZeroUsize::new(1).unwrap())
}

pub fn vfs_with(mounts: Vec<Mount>) -> Vfs {
    let mut builder = Vfs::builder(executor());
    for mount in mounts {
        builder.mount(mount).unwrap();
    }
    builder.build()
}

pub fn memory_source(entries: &[(&str, &str)]) -> Arc<MemorySource> {
    let source = MemorySource::new();
    for (path, data) in entries {
        source.insert(*path, data.to_string()).unwrap();
    }
    Arc::new(source)
}

pub fn mount_at(point: &str, priority: u8, source: Arc<dyn Source>) -> Mount {
    Mount {
        point: MountPoint::new(point).unwrap(),
        source,
        priority,
        writable: false,
    }
}

pub fn pack_bytes(entries: &[(&str, Vec<u8>, Compression)], options: PackOptions) -> Vec<u8> {
    let cursor = Cursor::new(Vec::new());
    let mut writer = PackWriter::new(cursor, 7, options).unwrap();
    for (path, data, method) in entries {
        writer
            .add_file(path, data.len() as u64, Cursor::new(data), *method)
            .unwrap();
    }
    writer.finish().unwrap().into_inner()
}

pub fn write_pack(
    entries: &[(&str, Vec<u8>, Compression)],
    options: PackOptions,
) -> (TempDir, PathBuf) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.pak");
    fs::write(&path, pack_bytes(entries, options)).unwrap();
    (dir, path)
}

pub fn failing() -> VfsError {
    VfsError::Io(io::Error::other("boom"))
}

pub struct FailingSource;

impl Source for FailingSource {
    fn metadata(&self, _: &RelPath<'_>) -> Result<Metadata, VfsError> {
        Err(failing())
    }

    fn read(&self, _: &RelPath<'_>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_range(&self, _: &RelPath<'_>, _: Range<u64>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_dir(&self, _: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        Err(failing())
    }
}

pub struct BrokenFileSource;

impl Source for BrokenFileSource {
    fn metadata(&self, _: &RelPath<'_>) -> Result<Metadata, VfsError> {
        Ok(Metadata::File { len: 4 })
    }

    fn read(&self, _: &RelPath<'_>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_range(&self, _: &RelPath<'_>, _: Range<u64>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_dir(&self, _: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        Err(failing())
    }
}

pub struct BrokenDirectorySource;

impl Source for BrokenDirectorySource {
    fn metadata(&self, _: &RelPath<'_>) -> Result<Metadata, VfsError> {
        Ok(Metadata::Directory)
    }

    fn read(&self, _: &RelPath<'_>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_range(&self, _: &RelPath<'_>, _: Range<u64>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_dir(&self, _: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        Err(failing())
    }
}

pub struct ShortReadSource;
impl Source for ShortReadSource {
    fn metadata(&self, _: &RelPath<'_>) -> Result<Metadata, VfsError> {
        Ok(Metadata::File { len: 4 })
    }

    fn read(&self, _: &RelPath<'_>) -> Result<Bytes, VfsError> {
        Ok(Bytes::from_static(b"a"))
    }

    fn read_range(&self, _: &RelPath<'_>, _: Range<u64>) -> Result<Bytes, VfsError> {
        Ok(Bytes::from_static(b"a"))
    }

    fn read_dir(&self, _: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        Err(VfsError::NotADirectory)
    }
}

pub struct LongReadSource;
impl Source for LongReadSource {
    fn metadata(&self, _: &RelPath<'_>) -> Result<Metadata, VfsError> {
        Ok(Metadata::File { len: 4 })
    }

    fn read(&self, _: &RelPath<'_>) -> Result<Bytes, VfsError> {
        Ok(Bytes::from_static(b"abcde"))
    }

    fn read_range(&self, _: &RelPath<'_>, _: Range<u64>) -> Result<Bytes, VfsError> {
        Ok(Bytes::from_static(b"abcde"))
    }

    fn read_dir(&self, _: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        Err(VfsError::NotADirectory)
    }
}

pub struct PanickingSource;
impl Source for PanickingSource {
    fn metadata(&self, _: &RelPath<'_>) -> Result<Metadata, VfsError> {
        panic!("source panics")
    }

    fn read(&self, _: &RelPath<'_>) -> Result<Bytes, VfsError> {
        panic!("source panics")
    }

    fn read_range(&self, _: &RelPath<'_>, _: Range<u64>) -> Result<Bytes, VfsError> {
        panic!("source panics")
    }

    fn read_dir(&self, _: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        panic!("source panics")
    }
}

pub struct BrokenWriteSource;
impl Source for BrokenWriteSource {
    fn metadata(&self, _: &RelPath<'_>) -> Result<Metadata, VfsError> {
        Err(VfsError::NotFound)
    }

    fn read(&self, _: &RelPath<'_>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_range(&self, _: &RelPath<'_>, _: Range<u64>) -> Result<Bytes, VfsError> {
        Err(failing())
    }

    fn read_dir(&self, _: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        Err(failing())
    }

    fn is_writable(&self) -> bool {
        true
    }

    fn write(&self, _: &RelPath<'_>, _: Bytes) -> Result<(), VfsError> {
        Err(failing())
    }
}

pub struct ThreadRecordingSource {
    threads: std::sync::Mutex<Vec<std::thread::ThreadId>>,
}

impl ThreadRecordingSource {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            threads: std::sync::Mutex::new(Vec::new()),
        })
    }

    pub fn threads(&self) -> Vec<std::thread::ThreadId> {
        self.threads.lock().unwrap().clone()
    }

    fn record(&self) {
        self.threads
            .lock()
            .unwrap()
            .push(std::thread::current().id());
    }
}

impl Source for ThreadRecordingSource {
    fn metadata(&self, path: &RelPath<'_>) -> Result<Metadata, VfsError> {
        self.record();
        if path.is_empty() {
            Ok(Metadata::Directory)
        } else {
            Ok(Metadata::File { len: 1 })
        }
    }

    fn read(&self, _: &RelPath<'_>) -> Result<Bytes, VfsError> {
        self.record();
        Ok(Bytes::from_static(b"a"))
    }

    fn read_range(&self, _: &RelPath<'_>, _: Range<u64>) -> Result<Bytes, VfsError> {
        self.record();
        Ok(Bytes::from_static(b"a"))
    }

    fn read_dir(&self, _: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        self.record();
        Ok(Vec::new())
    }
}
