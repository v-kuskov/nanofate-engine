// SPDX-License-Identifier: GPL-3.0-or-later

//! The virtual file system.

use std::{collections::BTreeMap, io, path::PathBuf, sync::Arc};

use bytes::Bytes;
use directories::ProjectDirs;

use crate::{
    error::not_found,
    mount::{Mount, MountTable, rel_path},
    path::{RelPath, VfsPath},
    source::{DirEntry, Source},
    watch::Watch,
};

/// A virtual file system.
///
/// One mount table lies behind one shared handle, so a clone of the value is
/// cheap and opens no source. A value that adds mounts takes a new table, and
/// every value that the VFS gave keeps the table that it holds.
#[derive(Debug, Clone)]
pub struct Vfs {
    inner: Arc<VfsInner>,
}

/// The state that the handles of one VFS share.
#[derive(Debug)]
struct VfsInner {
    table: MountTable,
}

impl Vfs {
    /// Starts a VFS that serves the user's data directory at `/user` and the user's cache
    /// directory at `/cache`.
    ///
    /// `company` and `game` name the project directories the two endpoints hold. Both
    /// directories appear on their first write, so starting a VFS touches no directory. The caller
    /// mounts every other point.
    ///
    /// # Errors
    ///
    /// Returns not-found when the platform reports no home directory, so the project directories
    /// cannot be found.
    pub fn builder(company: &str, game: &str) -> io::Result<VfsBuilder> {
        let project = ProjectDirs::from("", company, game)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let mut builder = VfsBuilder {
            table: MountTable::default(),
        };
        builder.mount(Mount::project_dir("/user", project.data_dir())?);
        builder.mount(Mount::project_dir("/cache", project.cache_dir())?);
        Ok(builder)
    }

    /// Returns a VFS that holds every mount of this VFS and then `mounts`.
    ///
    /// A mount at a point that already lies there extends the sources at that point, so
    /// the sources already present answer first. A mount at a deeper point covers the
    /// points above it.
    #[must_use]
    pub fn with_mounts(&self, mounts: impl IntoIterator<Item = Mount>) -> Self {
        let mut table = self.inner.table.clone();
        for mount in mounts {
            table.insert(mount);
        }
        Self {
            inner: Arc::new(VfsInner { table }),
        }
    }

    /// Reads a whole file.
    ///
    /// The call blocks until a source returns the bytes. The first source that does not answer
    /// not-found answers, and any other error stops the walk.
    pub fn load(&self, path: &VfsPath) -> io::Result<Bytes> {
        self.walk(
            path,
            |source, rel| source.read(rel),
            |error| error.kind() == io::ErrorKind::NotFound,
            not_found,
        )
    }

    /// Lists a directory, merging the entries of every source at the covering mounts.
    ///
    /// The entry kind comes from the first source that has the entry.
    pub fn read_dir(&self, path: &VfsPath) -> io::Result<Vec<DirEntry>> {
        let mut entries: BTreeMap<String, DirEntry> = BTreeMap::new();
        let mut found_directory = false;

        for mount in self.inner.table.covering(path) {
            let rel = rel_path(&mount.point, path).ok_or_else(not_found)?;
            for source in &mount.sources {
                match source.read_dir(&rel) {
                    Ok(listing) => {
                        found_directory = true;
                        for child in listing {
                            entries.entry(child.name.clone()).or_insert(child);
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error)
                        if error.kind() == io::ErrorKind::NotADirectory && found_directory => {}
                    Err(error) => return Err(error),
                }
            }
        }

        for mount in self.inner.table.entries() {
            let Some(name) = virtual_child(path, mount.point.as_str()) else {
                continue;
            };
            found_directory = true;
            entries.entry(name.to_owned()).or_insert(DirEntry {
                name: name.to_owned(),
                is_dir: true,
            });
        }

        if !found_directory {
            return Err(not_found());
        }

        Ok(entries.into_values().collect())
    }

    /// Writes `data` to the first source that accepts it.
    ///
    /// The call blocks until a source accepts the bytes. The first source that does not answer
    /// permission-denied accepts, any other error stops the walk, and when every source refuses
    /// the caller sees permission-denied.
    pub fn save(&self, path: &VfsPath, data: &[u8]) -> io::Result<()> {
        self.walk(
            path,
            |source, rel| source.write(rel, data),
            |error| error.kind() == io::ErrorKind::PermissionDenied,
            || io::ErrorKind::PermissionDenied.into(),
        )
    }

    /// Removes a file from the first source that accepts the removal.
    ///
    /// The call blocks until a source removes the file. The first source that does not answer
    /// permission-denied removes, any other error stops the walk, and when every source refuses
    /// the caller sees permission-denied.
    pub fn remove(&self, path: &VfsPath) -> io::Result<()> {
        self.walk(
            path,
            |source, rel| source.remove(rel),
            |error| error.kind() == io::ErrorKind::PermissionDenied,
            || io::ErrorKind::PermissionDenied.into(),
        )
    }

    /// Creates the directory at `path` and every directory above it.
    ///
    /// The call blocks until a source creates the directory. The first source that
    /// does not answer permission-denied creates it, any other error stops the
    /// walk, and when every source refuses the caller sees permission-denied.
    pub fn create_dir(&self, path: &VfsPath) -> io::Result<()> {
        self.walk(
            path,
            |source, rel| source.create_dir(rel),
            |error| error.kind() == io::ErrorKind::PermissionDenied,
            || io::ErrorKind::PermissionDenied.into(),
        )
    }

    /// Returns the physical directory that backs `path`, when a source of a
    /// covering mount is a physical directory.
    ///
    /// The path need not exist. A writer of a format that a library opens itself,
    /// such as a database, takes this directory and names its own file inside it.
    #[must_use]
    pub fn directory(&self, path: &VfsPath) -> Option<PathBuf> {
        self.inner.table.covering(path).find_map(|mount| {
            let rel = rel_path(&mount.point, path)?;
            mount.sources.iter().find_map(|source| {
                let root = source.directory()?;
                Some(if rel.is_empty() {
                    root.to_owned()
                } else {
                    root.join(rel.as_str())
                })
            })
        })
    }

    /// Watches `path` and every directory below it for the changes that the
    /// operating system reports.
    ///
    /// The watch reports the virtual path of every change, so a caller works in
    /// virtual paths and never holds a physical one. Only a source backed by a
    /// physical directory can be watched.
    ///
    /// # Errors
    ///
    /// Returns not-found when no source holds `path` as a directory, and the error
    /// of the operating system when it cannot watch the directory that backs it.
    pub fn watch(&self, path: &VfsPath) -> io::Result<Watch> {
        self.read_dir(path)?;
        let directory = self
            .directory(path)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        Watch::new(path.clone(), &directory)
    }

    /// Runs visit over the sources of every covering mount, in walk order.
    ///
    /// Visit answers a value that ends the walk, or an error. An error that continues accepts
    /// passes the walk to the next source, and any other error ends it. When no source answers,
    /// fallback gives the error, or not-found when no mount covers the path.
    fn walk<T>(
        &self,
        path: &VfsPath,
        mut visit: impl FnMut(&dyn Source, &RelPath<'_>) -> io::Result<T>,
        continues: impl Fn(&io::Error) -> bool,
        fallback: impl FnOnce() -> io::Error,
    ) -> io::Result<T> {
        let mut covered = false;

        for mount in self.inner.table.covering(path) {
            let rel = rel_path(&mount.point, path).ok_or_else(not_found)?;
            covered = true;
            for source in &mount.sources {
                match visit(source.as_ref(), &rel) {
                    Ok(value) => return Ok(value),
                    Err(error) if continues(&error) => {}
                    Err(error) => return Err(error),
                }
            }
        }

        Err(if covered { fallback() } else { not_found() })
    }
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
#[derive(Debug)]
pub struct VfsBuilder {
    table: MountTable,
}

impl VfsBuilder {
    /// Adds the sources of `mount` at its mount point, after the sources already there.
    pub fn mount(&mut self, mount: Mount) -> &mut Self {
        self.table.insert(mount);
        self
    }

    /// Builds the VFS.
    pub fn build(self) -> Vfs {
        Vfs {
            inner: Arc::new(VfsInner { table: self.table }),
        }
    }
}
