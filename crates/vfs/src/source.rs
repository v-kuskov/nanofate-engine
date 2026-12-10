//! VFS sources and their common contract.

use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use bytes::Bytes;
use memmap2::Mmap;
use parking_lot::RwLock;

use crate::{
    error::not_found,
    path::{PathError, RelPath, ancestors, validate_component},
};

/// One entry from a directory listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    /// The entry name, without a path.
    pub name: String,
    /// Whether the entry is a directory.
    pub is_dir: bool,
}

/// A read and write target for the VFS.
pub trait Source: Send + Sync + 'static {
    /// Reads all bytes of `path`.
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes>;

    /// Lists the entries in directory `path`.
    ///
    /// A Directory Source reads through a symlink, and it lists a symlink that
    /// names nothing as a file: reading that entry answers not-found.
    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>>;

    /// Writes `data` to `path`.
    ///
    /// A source that does not accept writes answers permission-denied.
    fn write(&self, _path: &RelPath<'_>, _data: &[u8]) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }

    /// Removes the file at `path`.
    ///
    /// A source that does not accept removals answers permission-denied.
    fn remove(&self, _path: &RelPath<'_>) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
}

/// A source backed by a physical directory.
#[derive(Debug, Clone)]
pub struct DirSource {
    root: PathBuf,
}

impl DirSource {
    /// Opens a physical directory as a source.
    pub fn writable(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = fs::canonicalize(root)?;
        if !fs::metadata(&root)?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }

        Ok(Self { root })
    }

    /// Creates a source for a directory that does not exist yet.
    ///
    /// The source reports not-found until the first write creates the directory.
    pub fn deferred(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_owned(),
        }
    }

    fn path(&self, rel: RelPath<'_>) -> PathBuf {
        if rel.is_empty() {
            self.root.clone()
        } else {
            self.root.join(rel.as_str())
        }
    }

    /// Returns the physical path of `rel` after a walk over its components.
    ///
    /// A component that does not exist passes the walk, so a write creates it
    /// and a read answers the error of the path itself. A component that is a
    /// symlink follows to its target, because the file system does.
    fn walk(&self, rel: RelPath<'_>) -> io::Result<PathBuf> {
        let path = self.path(rel);
        if rel.is_empty() {
            return Ok(path);
        }

        let mut current = self.root.clone();
        for component in rel.as_str().split('/') {
            current.push(component);
            match fs::metadata(&current) {
                Ok(metadata) => {
                    if !metadata.is_dir() && current != path {
                        return Err(io::ErrorKind::NotADirectory.into());
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }

        Ok(path)
    }

    fn checked_parent(&self, rel: RelPath<'_>) -> io::Result<()> {
        let Some((parent, _)) = rel.as_str().rsplit_once('/') else {
            return Ok(());
        };

        let mut current = self.root.clone();
        for component in parent.split('/') {
            current.push(component);
            match fs::metadata(&current) {
                Ok(metadata) if !metadata.is_dir() => {
                    return Err(io::ErrorKind::NotADirectory.into());
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    fs::create_dir(&current)?;
                }
                Err(error) => return Err(error),
            }
        }

        Ok(())
    }
}

impl Source for DirSource {
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        let path = self.walk(*path)?;
        if fs::metadata(&path)?.is_dir() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        let file = fs::File::open(&path)?;
        if file.metadata()?.len() == 0 {
            return Ok(Bytes::new());
        }

        // SAFETY: `Mmap::map` requires that the file does not change while the mapping
        // lives. This source keeps that rule: `write` creates a temporary file and renames
        // it over the target, so it never mutates the file behind a live mapping, and a
        // direct write from another process fails with os error 1224 while the mapping is
        // live on Windows (ADR 0002). The `Mmap` becomes the owner of the returned
        // `Bytes`, so the mapping lives exactly as long as the bytes that read through it.
        Ok(Bytes::from_owner(unsafe { Mmap::map(&file)? }))
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        let path = self.walk(*path)?;
        if !fs::metadata(&path)?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }

        let mut entries = Vec::new();
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let is_dir = match fs::metadata(entry.path()) {
                Ok(metadata) => metadata.is_dir(),
                Err(error) if error.kind() == io::ErrorKind::NotFound => false,
                Err(error) => return Err(error),
            };

            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| io::Error::from(PathError::InvalidByte))?;
            validate_component(&name).map_err(io::Error::from)?;
            entries.push(DirEntry { name, is_dir });
        }

        Ok(entries)
    }

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        if path.is_empty() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        let target = self.walk(*path)?;
        fs::create_dir_all(&self.root)?;
        self.checked_parent(*path)?;
        if let Ok(metadata) = fs::metadata(&target)
            && metadata.is_dir()
        {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        let temporary = temporary_path(&target);
        let result: io::Result<()> = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            file.write_all(data)?;
            file.sync_all()?;
            drop(file);

            fs::rename(&temporary, &target)?;
            Ok(())
        })();

        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }

        result
    }

    fn remove(&self, path: &RelPath<'_>) -> io::Result<()> {
        if path.is_empty() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        let target = self.walk(*path)?;
        if fs::metadata(&target)?.is_dir() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        fs::remove_file(target)
    }
}

fn temporary_path(target: &Path) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    target.with_file_name(format!(".{name}.{}.{counter}.tmp", std::process::id()))
}

/// An in-memory source. It is useful for tests and small generated data.
#[derive(Debug, Default)]
pub struct MemorySource {
    files: RwLock<BTreeMap<String, Bytes>>,
}

impl MemorySource {
    /// Creates an empty memory source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a file.
    pub fn insert(&self, path: impl Into<String>, data: impl Into<Bytes>) -> io::Result<()> {
        let path = path.into();
        let rel = RelPath::new(&path)?;
        self.store(&rel, data.into())
    }

    fn is_directory(&self, path: &RelPath<'_>) -> bool {
        has_child(&self.files.read(), path)
    }

    fn store(&self, path: &RelPath<'_>, data: Bytes) -> io::Result<()> {
        let mut files = self.files.write();
        guard(&files, path)?;
        files.insert(path.as_str().to_owned(), data);
        Ok(())
    }
}

impl Source for MemorySource {
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        if path.is_empty() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        let data = {
            let files = self.files.read();
            files.get(path.as_str()).cloned()
        };

        match data {
            Some(data) => Ok(data),
            None if self.is_directory(path) => Err(io::ErrorKind::IsADirectory.into()),
            None => Err(not_found()),
        }
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        let files = self.files.read();
        if !path.is_empty() {
            if files.contains_key(path.as_str()) {
                return Err(io::ErrorKind::NotADirectory.into());
            }
            if !has_child(&files, path) {
                return Err(not_found());
            }
        }

        Ok(listing(path, files.keys().map(String::as_str)))
    }

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        self.store(path, Bytes::copy_from_slice(data))
    }

    fn remove(&self, path: &RelPath<'_>) -> io::Result<()> {
        let mut files = self.files.write();
        guard(&files, path)?;
        match files.remove(path.as_str()) {
            Some(_) => Ok(()),
            None => Err(not_found()),
        }
    }
}

/// Returns the error of a path that a write or a removal cannot take, because
/// the path names a directory or reaches through a file.
fn guard(files: &BTreeMap<String, Bytes>, path: &RelPath<'_>) -> io::Result<()> {
    if path.is_empty() || has_child(files, path) {
        return Err(io::ErrorKind::IsADirectory.into());
    }

    if ancestors(path.as_str()).any(|ancestor| files.contains_key(ancestor)) {
        return Err(io::ErrorKind::NotADirectory.into());
    }

    Ok(())
}

fn has_child(files: &BTreeMap<String, Bytes>, path: &RelPath<'_>) -> bool {
    let mut prefix = path.as_str().to_owned();
    prefix.push('/');
    files.keys().any(|key| key.starts_with(&prefix))
}

/// Returns the string that every entry path below `path` starts with.
pub(crate) fn prefix(path: &RelPath<'_>) -> String {
    if path.is_empty() {
        String::new()
    } else {
        format!("{}/", path.as_str())
    }
}

/// Builds one listing level from `paths`, which are relative to the source root.
///
/// An entry name is the first component of a path below `path`, and an entry is a directory when
/// the path continues below that component. The first path that names an entry gives its kind.
pub(crate) fn listing<'a>(
    path: &RelPath<'_>,
    paths: impl IntoIterator<Item = &'a str>,
) -> Vec<DirEntry> {
    let prefix = prefix(path);
    let mut entries: BTreeMap<String, bool> = BTreeMap::new();
    for entry in paths {
        let Some(rest) = entry.strip_prefix(&prefix) else {
            continue;
        };
        let (name, is_dir) = match rest.split_once('/') {
            Some((name, _)) => (name, true),
            None => (rest, false),
        };
        entries.entry(name.to_owned()).or_insert(is_dir);
    }

    entries
        .into_iter()
        .map(|(name, is_dir)| DirEntry { name, is_dir })
        .collect()
}
