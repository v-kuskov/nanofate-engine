//! The virtual file system.

use std::{collections::BTreeMap, io, path::Path, sync::Arc};

use arc_swap::ArcSwap;
use bytes::Bytes;
use parking_lot::Mutex;

use crate::{
    mount::{Mount, MountTable, rel_path},
    pack::PackageSource,
    path::{MountPoint, VfsPath},
    source::{DirEntry, Source},
};

type Candidates = Vec<(Arc<dyn Source>, MountPoint)>;

/// A virtual file system.
pub struct Vfs {
    mounts: ArcSwap<MountTable>,
    mount_lock: Mutex<()>,
}

impl Vfs {
    /// Starts a VFS.
    pub fn builder() -> VfsBuilder {
        VfsBuilder {
            table: MountTable::default(),
        }
    }

    /// Reads a whole file.
    ///
    /// The call blocks until the source returns the bytes.
    pub fn load(&self, path: &VfsPath) -> io::Result<Bytes> {
        read_candidates(&self.resolve(path), path)
    }

    /// Lists a directory, merging all covering mounts.
    pub fn read_dir(&self, path: &VfsPath) -> io::Result<Vec<DirEntry>> {
        let table = self.mounts.load_full();
        read_dir_table(&table, path)
    }

    /// Writes `data` through the highest-precedence covering mount.
    ///
    /// The call blocks until the source accepts the bytes.
    pub fn save(&self, path: &VfsPath, data: &[u8]) -> io::Result<()> {
        let table = self.mounts.load_full();
        let (source, point) = write_target(&table, path)?;
        write(source.as_ref(), &point, path, data)
    }

    /// Adds a mount at runtime.
    pub fn mount(&self, mount: Mount) -> io::Result<()> {
        let _guard = self.mount_lock.lock();
        let mut table = (*self.mounts.load_full()).clone();
        table.insert(mount)?;
        self.mounts.store(Arc::new(table));
        Ok(())
    }

    /// Removes a mount at runtime.
    pub fn unmount(&self, point: &MountPoint, priority: u8) -> io::Result<()> {
        let _guard = self.mount_lock.lock();
        let mut table = (*self.mounts.load_full()).clone();
        table.remove(point, priority)?;
        self.mounts.store(Arc::new(table));
        Ok(())
    }

    /// Opens a pack and mounts it.
    pub fn mount_pack(&self, point: &str, path: impl AsRef<Path>, priority: u8) -> io::Result<()> {
        let point = MountPoint::new(point)?;
        let source = PackageSource::open(path)?;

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

fn not_found() -> io::Error {
    io::Error::from(io::ErrorKind::NotFound)
}

fn read_candidates(candidates: &Candidates, path: &VfsPath) -> io::Result<Bytes> {
    for (source, point) in candidates {
        let rel = rel_path(point, path).ok_or_else(not_found)?;
        match source.read(&rel) {
            Ok(data) => return Ok(data),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }

    Err(not_found())
}

fn write_target(table: &MountTable, path: &VfsPath) -> io::Result<(Arc<dyn Source>, MountPoint)> {
    let mount = table.covering(path).next().ok_or_else(not_found)?;
    if !mount.writable || !mount.source.is_writable() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }

    Ok((Arc::clone(&mount.source), mount.point.clone()))
}

fn write(source: &dyn Source, point: &MountPoint, path: &VfsPath, data: &[u8]) -> io::Result<()> {
    let rel = rel_path(point, path).ok_or_else(not_found)?;
    source.write(&rel, data)
}

fn read_dir_table(table: &MountTable, path: &VfsPath) -> io::Result<Vec<DirEntry>> {
    let mut names: BTreeMap<String, bool> = BTreeMap::new();
    let mut found_directory = false;

    for mount in table.covering(path) {
        let rel = rel_path(&mount.point, path).ok_or_else(not_found)?;
        match mount.source.read_dir(&rel) {
            Ok(entries) => {
                found_directory = true;
                for child in entries {
                    names.entry(child.name).or_insert(child.is_dir);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) if error.kind() == io::ErrorKind::NotADirectory && found_directory => {}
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
        return Err(not_found());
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
    table: MountTable,
}

impl VfsBuilder {
    /// Adds a mount.
    pub fn mount(&mut self, mount: Mount) -> io::Result<&mut Self> {
        self.table.insert(mount)?;
        Ok(self)
    }

    /// Applies a configuration.
    #[cfg(feature = "config")]
    pub fn config(&mut self, config: &crate::config::VfsConfig) -> io::Result<&mut Self> {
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
            mounts: ArcSwap::from_pointee(self.table),
            mount_lock: Mutex::new(()),
        }
    }
}
