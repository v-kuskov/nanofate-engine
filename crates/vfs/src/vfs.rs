//! The virtual file system.

use std::{collections::BTreeMap, path::Path, sync::Arc};

use arc_swap::ArcSwap;
use async_pool::Executor;
use bytes::Bytes;
use parking_lot::Mutex;

use crate::{
    error::VfsError,
    mount::{Mount, MountTable, rel_path},
    pack::PackageSource,
    path::{MountPoint, VfsPath},
    source::{DirEntry, Metadata, Source},
};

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
        let candidates = self.resolve(path);
        if candidates.is_empty() {
            return Err(VfsError::NotFound);
        }

        let path = path.clone();
        self.io
            .spawn(async move { read_candidates(&candidates, &path) })
            .await
    }

    /// Reads a whole file on the calling thread.
    ///
    /// The call blocks until the source returns the bytes. It does not use the IO executor, so it
    /// holds the calling thread. A caller that runs on an executor worker holds that worker.
    pub fn load_sync(&self, path: &VfsPath) -> Result<Bytes, VfsError> {
        read_candidates(&self.resolve(path), path)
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
        let candidates = self.resolve(path);
        let path = path.clone();

        self.io
            .spawn(async move {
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
            .spawn(async move { read_dir_table(&table, &path) })
            .await
    }

    /// Writes `data` through the highest-precedence covering mount.
    pub async fn save(&self, path: &VfsPath, data: Bytes) -> Result<(), VfsError> {
        let table = self.mounts.load_full();
        let (source, point) = write_target(&table, path)?;
        let path = path.clone();
        drop(table);

        self.io
            .spawn(async move { write(source.as_ref(), &point, &path, data) })
            .await
    }

    /// Writes `data` on the calling thread through the highest-precedence covering mount.
    ///
    /// The call blocks until the source accepts the bytes. It does not use the IO executor, so it
    /// holds the calling thread. A caller that runs on an executor worker holds that worker.
    pub fn save_sync(&self, path: &VfsPath, data: Bytes) -> Result<(), VfsError> {
        let table = self.mounts.load_full();
        let (source, point) = write_target(&table, path)?;
        write(source.as_ref(), &point, path, data)
    }

    /// Adds a mount at runtime.
    pub fn mount(&self, mount: Mount) -> Result<(), VfsError> {
        let _guard = self.mount_lock.lock();
        let mut table = (*self.mounts.load_full()).clone();
        table.insert(mount)?;
        self.mounts.store(Arc::new(table));
        Ok(())
    }

    /// Removes a mount at runtime.
    pub fn unmount(&self, point: &MountPoint, priority: u8) -> Result<(), VfsError> {
        let _guard = self.mount_lock.lock();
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
            .spawn(async move { PackageSource::open(path) })
            .await?;

        self.mount(Mount {
            point,
            source: Arc::new(source),
            priority,
            writable: false,
        })
    }

    fn resolve(&self, path: &VfsPath) -> Candidates {
        let table = self.mounts.load_full();
        table
            .covering(path)
            .filter(|mount| rel_path(&mount.point, path).is_some())
            .map(|mount| (Arc::clone(&mount.source), mount.point.clone()))
            .collect()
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

fn write_target(
    table: &MountTable,
    path: &VfsPath,
) -> Result<(Arc<dyn Source>, MountPoint), VfsError> {
    let mount = table.covering(path).next().ok_or(VfsError::NotFound)?;
    if !mount.writable || !mount.source.is_writable() {
        return Err(VfsError::ReadOnly);
    }

    Ok((Arc::clone(&mount.source), mount.point.clone()))
}

fn write(
    source: &dyn Source,
    point: &MountPoint,
    path: &VfsPath,
    data: Bytes,
) -> Result<(), VfsError> {
    let rel = rel_path(point, path).ok_or(VfsError::NotFound)?;
    source.write(&rel, data)
}

fn read_dir_table(table: &MountTable, path: &VfsPath) -> Result<Vec<DirEntry>, VfsError> {
    let mut names: BTreeMap<String, bool> = BTreeMap::new();
    let mut found_directory = false;

    for mount in table.covering(path) {
        let rel = rel_path(&mount.point, path).ok_or(VfsError::NotFound)?;
        match mount.source.metadata(&rel) {
            Ok(Metadata::File { .. }) => {
                if found_directory {
                    continue;
                }
                return Err(VfsError::NotADirectory);
            }
            Ok(Metadata::Directory) => {
                found_directory = true;
                for child in mount.source.read_dir(&rel)? {
                    names.entry(child.name).or_insert(child.is_dir);
                }
            }
            Err(VfsError::NotFound) => {}
            Err(error) => return Err(error),
        }
    }

    for mount in table.entries() {
        let Some(name) = virtual_child(path, mount.point.as_str()) else {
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
        let mut table = self.table.clone();
        for mount in config.mounts()? {
            table.insert(mount)?;
        }

        self.table = table;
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
