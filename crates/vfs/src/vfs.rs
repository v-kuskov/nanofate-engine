//! The virtual file system.

use std::{
    collections::BTreeMap,
    ops::Range,
    path::Path,
    sync::{Arc, Mutex},
};

use arc_swap::ArcSwap;
use async_pool::{Executor, Task};
use bytes::Bytes;

use crate::{
    error::VfsError,
    mount::{Mount, MountTable},
    pack::PackageSource,
    path::{MountPoint, RelPath, VfsPath},
    source::{DirEntry, Metadata, Source},
};

const FILE_CHUNK: u64 = 256 * 1024;

type Candidates = Vec<(Arc<dyn Source>, MountPoint)>;

/// A virtual file system.
pub struct Vfs {
    io: Arc<Executor>,
    mounts: ArcSwap<MountTable>,
    mount_lock: Mutex<()>,
}

impl Vfs {
    /// Starts a VFS with `io` for blocking work.
    pub fn builder(io: Executor) -> VfsBuilder {
        VfsBuilder {
            io: Arc::new(io),
            table: MountTable::default(),
        }
    }

    /// Reads a whole file.
    pub async fn load(&self, path: &VfsPath) -> Result<Bytes, VfsError> {
        let (table, candidates) = self.resolve(path);
        drop(table);
        if candidates.is_empty() {
            return Err(VfsError::NotFound);
        }

        let path = path.clone();
        self.io
            .spawn_blocking(move || read_candidates(&candidates, &path))
            .await
    }

    /// Reads many files in one batch.
    pub async fn load_many(&self, paths: &[VfsPath]) -> Vec<Result<Bytes, VfsError>> {
        let mut tasks: Vec<Task<Result<Bytes, VfsError>>> = Vec::with_capacity(paths.len());
        for path in paths {
            let (table, candidates) = self.resolve(path);
            drop(table);
            if candidates.is_empty() {
                tasks.push(
                    self.io
                        .spawn_blocking(|| -> Result<Bytes, VfsError> { Err(VfsError::NotFound) }),
                );
            } else {
                let path = path.clone();
                tasks.push(
                    self.io
                        .spawn_blocking(move || read_candidates(&candidates, &path)),
                );
            }
        }

        let mut results = Vec::with_capacity(tasks.len());
        for task in tasks {
            results.push(task.await);
        }
        results
    }

    /// Opens a file for chunked and ranged reads.
    pub async fn open(&self, path: &VfsPath) -> Result<File, VfsError> {
        let (table, candidates) = self.resolve(path);
        drop(table);
        let task_path = path.clone();
        let (source, point, len) = self
            .io
            .spawn_blocking(move || {
                for (source, point) in candidates {
                    let rel = rel_path(&point, &task_path).ok_or(VfsError::NotFound)?;
                    match source.metadata(&rel) {
                        Ok(metadata) if metadata.is_file => {
                            return Ok((source, point, metadata.len));
                        }
                        Ok(_) => return Err(VfsError::IsADirectory),
                        Err(VfsError::NotFound) => {}
                        Err(error) => return Err(error),
                    }
                }

                Err(VfsError::NotFound)
            })
            .await?;

        Ok(File {
            io: Arc::clone(&self.io),
            source,
            point,
            path: path.clone(),
            len,
            cursor: 0,
        })
    }

    /// Returns whether `path` exists.
    pub async fn exists(&self, path: &VfsPath) -> Result<bool, VfsError> {
        match self.metadata(path).await {
            Ok(_) => Ok(true),
            Err(VfsError::NotFound) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Returns metadata for `path`.
    pub async fn metadata(&self, path: &VfsPath) -> Result<Metadata, VfsError> {
        let (table, candidates) = self.resolve(path);
        drop(table);
        let path = path.clone();

        self.io
            .spawn_blocking(move || {
                for (source, point) in candidates {
                    let rel = rel_path(&point, &path).ok_or(VfsError::NotFound)?;
                    match source.metadata(&rel) {
                        Ok(metadata) => return Ok(metadata),
                        Err(VfsError::NotFound) => {}
                        Err(error) => return Err(error),
                    }
                }

                Err(VfsError::NotFound)
            })
            .await
    }

    /// Lists a directory, merging all covering mounts.
    pub async fn read_dir(&self, path: &VfsPath) -> Result<Vec<DirEntry>, VfsError> {
        let table = self.mounts.load_full();
        let path = path.clone();
        self.io
            .spawn_blocking(move || read_dir_table(&table, &path))
            .await
    }

    /// Writes `data` through the highest-precedence covering mount.
    pub async fn save(&self, path: &VfsPath, data: Bytes) -> Result<(), VfsError> {
        let table = self.mounts.load_full();
        let entry = table.covering(path).next().ok_or(VfsError::NotFound)?;
        if !entry.mount.writable || !entry.mount.source.is_writable() {
            return Err(VfsError::ReadOnly);
        }

        let source = Arc::clone(&entry.mount.source);
        let point = entry.mount.point.clone();
        let path = path.clone();
        drop(table);

        self.io
            .spawn_blocking(move || {
                let rel = rel_path(&point, &path).ok_or(VfsError::NotFound)?;
                source.write(&rel, data)
            })
            .await
    }

    /// Adds a mount at runtime.
    pub fn mount(&self, mount: Mount) -> Result<(), VfsError> {
        let _guard = self.mount_lock.lock().expect("mount lock poisoned");
        let mut table = (*self.mounts.load_full()).clone();
        table.insert(mount)?;
        self.mounts.store(Arc::new(table));
        Ok(())
    }

    /// Removes a mount at runtime.
    pub fn unmount(&self, point: &MountPoint, priority: u8) -> Result<(), VfsError> {
        let _guard = self.mount_lock.lock().expect("mount lock poisoned");
        let mut table = (*self.mounts.load_full()).clone();
        table.remove(point, priority)?;
        self.mounts.store(Arc::new(table));
        Ok(())
    }

    /// Opens a pack on the IO executor and mounts it.
    pub async fn mount_pack(
        &self,
        point: &str,
        path: impl AsRef<Path>,
        priority: u8,
    ) -> Result<(), VfsError> {
        let point = MountPoint::new(point)?;
        let path = path.as_ref().to_owned();
        let source = self
            .io
            .spawn_blocking(move || PackageSource::open(path))
            .await?;

        self.mount(Mount {
            point,
            source: Arc::new(source),
            priority,
            writable: false,
        })
    }

    fn resolve(&self, path: &VfsPath) -> (Arc<MountTable>, Candidates) {
        let table = self.mounts.load_full();
        let candidates = table
            .covering(path)
            .filter_map(|entry| {
                let _ = entry.rel(path)?;
                Some((Arc::clone(&entry.mount.source), entry.mount.point.clone()))
            })
            .collect();
        (table, candidates)
    }
}

fn read_candidates(candidates: &Candidates, path: &VfsPath) -> Result<Bytes, VfsError> {
    for (source, point) in candidates {
        let rel = rel_path(point, path).ok_or(VfsError::NotFound)?;
        match source.read(&rel) {
            Ok(data) => return Ok(data),
            Err(VfsError::NotFound) => {}
            Err(error) => return Err(error),
        }
    }

    Err(VfsError::NotFound)
}

fn read_dir_table(table: &MountTable, path: &VfsPath) -> Result<Vec<DirEntry>, VfsError> {
    let mut names: BTreeMap<String, bool> = BTreeMap::new();
    let mut found_directory = false;

    for entry in table.covering(path) {
        let rel = entry.rel(path).ok_or(VfsError::NotFound)?;
        match entry.mount.source.metadata(&rel) {
            Ok(metadata) if metadata.is_file => {
                if found_directory {
                    continue;
                }
                return Err(VfsError::NotADirectory);
            }
            Ok(metadata) if metadata.is_dir => {
                found_directory = true;
                for child in entry.mount.source.read_dir(&rel)? {
                    names.entry(child.name).or_insert(child.is_dir);
                }
            }
            Ok(_) => {}
            Err(VfsError::NotFound) => {}
            Err(error) => return Err(error),
        }
    }

    for entry in table.entries() {
        let Some(name) = virtual_child(path, entry.mount.point.as_str()) else {
            continue;
        };
        found_directory = true;
        names.entry(name.to_owned()).or_insert(true);
    }

    if !found_directory {
        return Err(VfsError::NotFound);
    }

    Ok(names
        .into_iter()
        .map(|(name, is_dir)| DirEntry { name, is_dir })
        .collect())
}

fn rel_path<'a>(point: &MountPoint, path: &'a VfsPath) -> Option<RelPath<'a>> {
    let point = point.as_str();
    if point == "/" {
        return RelPath::new(&path[1..]).ok();
    }

    if path.as_str() == point {
        return RelPath::new("").ok();
    }

    path.as_str()
        .strip_prefix(point)
        .and_then(|rest| rest.strip_prefix('/'))
        .and_then(|rest| RelPath::new(rest).ok())
}

fn virtual_child<'a>(path: &VfsPath, point: &'a str) -> Option<&'a str> {
    if point == "/" || point == path.as_str() {
        return None;
    }

    let rest = if path.as_str() == "/" {
        point.strip_prefix('/')?
    } else {
        point.strip_prefix(path.as_str())?.strip_prefix('/')?
    };

    let name = rest.split('/').next()?;
    (!name.is_empty()).then_some(name)
}

/// An open file handle.
pub struct File {
    io: Arc<Executor>,
    source: Arc<dyn Source>,
    point: MountPoint,
    path: VfsPath,
    len: u64,
    cursor: u64,
}

impl File {
    /// Returns the file length.
    pub fn len(&self) -> u64 {
        self.len
    }

    /// Returns whether the file is empty.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Reads the next chunk from the cursor.
    pub async fn read_chunk(&mut self) -> Result<Option<Bytes>, VfsError> {
        if self.cursor >= self.len {
            return Ok(None);
        }

        let end = self.cursor.saturating_add(FILE_CHUNK).min(self.len);
        let range = self.cursor..end;
        let source = Arc::clone(&self.source);
        let point = self.point.clone();
        let path = self.path.clone();
        let data = self
            .io
            .spawn_blocking(move || {
                let rel = rel_path(&point, &path).ok_or(VfsError::NotFound)?;
                source.read_range(&rel, range)
            })
            .await?;
        self.cursor += data.len() as u64;
        Ok(Some(data))
    }

    /// Reads a range without changing the cursor.
    pub async fn read_range(&self, range: Range<u64>) -> Result<Bytes, VfsError> {
        if range.start > range.end || range.end > self.len {
            return Err(VfsError::OutOfRange);
        }

        let source = Arc::clone(&self.source);
        let point = self.point.clone();
        let path = self.path.clone();
        self.io
            .spawn_blocking(move || {
                let rel = rel_path(&point, &path).ok_or(VfsError::NotFound)?;
                source.read_range(&rel, range)
            })
            .await
    }
}

/// Builds a [`Vfs`].
pub struct VfsBuilder {
    io: Arc<Executor>,
    table: MountTable,
}

impl VfsBuilder {
    /// Adds a mount.
    pub fn mount(&mut self, mount: Mount) -> Result<&mut Self, VfsError> {
        self.table.insert(mount)?;
        Ok(self)
    }

    /// Applies a configuration.
    #[cfg(feature = "config")]
    pub fn config(&mut self, config: &crate::config::VfsConfig) -> Result<&mut Self, VfsError> {
        for mount in config.mounts()? {
            self.mount(mount)?;
        }
        Ok(self)
    }

    /// Builds the VFS.
    pub fn build(self) -> Vfs {
        Vfs {
            io: self.io,
            mounts: ArcSwap::from_pointee(self.table),
            mount_lock: Mutex::new(()),
        }
    }
}
