#![allow(dead_code)]

use std::{
    fs,
    io::{self, Cursor},
    path::PathBuf,
    sync::Arc,
};

use bytes::Bytes;
use tempfile::{TempDir, tempdir};
use vfs::{
    Compression, DirEntry, MemorySource, Mount, MountPoint, PackError, PackWriter, PathError,
    RelPath, Source, Vfs,
};

pub fn vfs_with(mounts: Vec<Mount>) -> Vfs {
    let mut builder = Vfs::builder();
    for mount in mounts {
        builder.mount(mount).unwrap();
    }
    builder.build()
}

/// Returns the kind of the error that `result` carries.
pub fn kind<T>(result: io::Result<T>) -> io::ErrorKind {
    match result {
        Ok(_) => panic!("the operation was expected to fail"),
        Err(error) => error.kind(),
    }
}

/// Returns the path error that `error` carries, if it carries one.
pub fn path_error(error: &io::Error) -> Option<&PathError> {
    error.get_ref()?.downcast_ref::<PathError>()
}

/// Returns the pack error that `error` carries, if it carries one.
pub fn pack_error(error: &io::Error) -> Option<&PackError> {
    error.get_ref()?.downcast_ref::<PackError>()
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

pub fn pack_bytes(entries: &[(&str, Vec<u8>, Compression)]) -> Vec<u8> {
    let cursor = Cursor::new(Vec::new());
    let mut writer = PackWriter::new(cursor, 7, 3).unwrap();
    for (path, data, method) in entries {
        writer
            .add_file(path, data.len() as u64, Cursor::new(data), *method)
            .unwrap();
    }
    writer.finish().unwrap().into_inner()
}

pub fn write_pack(entries: &[(&str, Vec<u8>, Compression)]) -> (TempDir, PathBuf) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.pak");
    fs::write(&path, pack_bytes(entries)).unwrap();
    (dir, path)
}

/// The error that every source double in this module returns.
pub fn failing() -> io::Error {
    io::Error::from(io::ErrorKind::BrokenPipe)
}

pub struct FailingSource;

impl Source for FailingSource {
    fn read(&self, _: &RelPath<'_>) -> io::Result<Bytes> {
        Err(failing())
    }

    fn read_dir(&self, _: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        Err(failing())
    }
}

pub struct PanickingSource;

impl Source for PanickingSource {
    fn read(&self, _: &RelPath<'_>) -> io::Result<Bytes> {
        panic!("source panics")
    }

    fn read_dir(&self, _: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        panic!("source panics")
    }
}

pub struct BrokenWriteSource;

impl Source for BrokenWriteSource {
    fn read(&self, _: &RelPath<'_>) -> io::Result<Bytes> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }

    fn read_dir(&self, _: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        Err(failing())
    }

    fn is_writable(&self) -> bool {
        true
    }

    fn write(&self, _: &RelPath<'_>, _: &[u8]) -> io::Result<()> {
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
    fn read(&self, _: &RelPath<'_>) -> io::Result<Bytes> {
        self.record();
        Ok(Bytes::from_static(b"a"))
    }

    fn read_dir(&self, _: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        self.record();
        Ok(Vec::new())
    }

    fn is_writable(&self) -> bool {
        true
    }

    fn write(&self, _: &RelPath<'_>, _: &[u8]) -> io::Result<()> {
        self.record();
        Ok(())
    }
}
