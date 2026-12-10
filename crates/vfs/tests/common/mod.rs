#![allow(
    dead_code,
    reason = "each test binary compiles this shared module and uses only part of it"
)]

use std::{io, path::Path, sync::Arc};

use bytes::Bytes;
use vfs::{DirEntry, MemorySource, Mount, MountPoint, PathError, RelPath, Source, Vfs};

/// Links `link` to the file `target`. A relative target is relative to the directory of `link`.
///
/// A Windows test needs the symlink privilege, which the developer mode grants.
pub fn symlink_file(target: impl AsRef<Path>, link: impl AsRef<Path>) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(target, link).unwrap();
}

/// Links `link` to the directory `target`. A relative target is relative to the directory of
/// `link`.
pub fn symlink_dir(target: impl AsRef<Path>, link: impl AsRef<Path>) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(target, link).unwrap();
}

pub fn vfs_with(mounts: Vec<Mount>) -> Vfs {
    let mut builder = Vfs::builder("vfs-tests", "vfs-tests").unwrap();
    for mount in mounts {
        builder.mount(mount);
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

pub fn memory_source(entries: &[(&str, &str)]) -> Arc<MemorySource> {
    let source = MemorySource::new();
    for (path, data) in entries {
        source.insert(*path, data.to_string()).unwrap();
    }
    Arc::new(source)
}

pub fn mount_at(point: &str, source: Arc<dyn Source>) -> Mount {
    Mount {
        point: MountPoint::new(point).unwrap(),
        sources: vec![source],
    }
}

/// The error that every source double in this module returns.
pub fn failing() -> io::Error {
    io::Error::from(io::ErrorKind::BrokenPipe)
}

/// A source that refuses writes and removals.
pub struct RefusingSource;

impl Source for RefusingSource {
    fn read(&self, _: &RelPath<'_>) -> io::Result<Bytes> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }

    fn read_dir(&self, _: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }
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

    fn write(&self, _: &RelPath<'_>, _: &[u8]) -> io::Result<()> {
        Err(failing())
    }
}

pub struct BrokenRemoveSource;

impl Source for BrokenRemoveSource {
    fn read(&self, _: &RelPath<'_>) -> io::Result<Bytes> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }

    fn read_dir(&self, _: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        Err(failing())
    }

    fn remove(&self, _: &RelPath<'_>) -> io::Result<()> {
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

    fn write(&self, _: &RelPath<'_>, _: &[u8]) -> io::Result<()> {
        self.record();
        Ok(())
    }
}
