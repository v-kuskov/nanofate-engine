// SPDX-License-Identifier: GPL-3.0-or-later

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

    /// Lists the entries in directory `path`, in name order.
    ///
    /// A Directory Source reads through a symlink only while the link stays inside its root, and
    /// it lists a symlink that names nothing as a file: reading that entry answers not-found.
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

    /// Creates the directory at `path` and every directory above it.
    ///
    /// A source that holds no directories answers permission-denied.
    fn create_dir(&self, _path: &RelPath<'_>) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }

    /// Returns the physical directory that backs this source, when the source is
    /// a physical directory.
    ///
    /// A source that holds no physical directory answers `None`, so a writer of a
    /// format that a library opens itself asks the VFS for the directory of a path
    /// and never for a file.
    fn directory(&self) -> Option<&Path> {
        None
    }
}

/// A source backed by a physical directory.
///
/// The source serves the files of its directory and no other: a path that resolves outside the
/// root answers permission-denied, so a symlink cannot read or write a file that the directory
/// does not hold.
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

    /// Returns the physical root, which is missing until a deferred source takes its first write.
    fn canonical_root(&self) -> io::Result<PathBuf> {
        fs::canonicalize(&self.root)
    }

    /// Answers permission-denied when `path` lies outside `root`.
    fn check_inside(&self, root: &Path, path: &Path) -> io::Result<()> {
        if path.starts_with(root) {
            Ok(())
        } else {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }

    /// Returns the physical path that `rel` names, after every symlink is followed.
    ///
    /// A path that leaves the root answers permission-denied, so the Ordered Read Walk stops
    /// instead of reading a file that a later source might hold. A path that names nothing
    /// answers not-found, which is what a dangling symlink names.
    fn resolve(&self, rel: RelPath<'_>) -> io::Result<PathBuf> {
        let root = self.canonical_root()?;
        self.check_kinds(rel)?;

        let requested = if rel.is_empty() {
            root.clone()
        } else {
            self.root.join(rel.as_str())
        };
        let resolved = fs::canonicalize(requested)?;
        self.check_inside(&root, &resolved)?;
        Ok(resolved)
    }

    /// Answers not-a-directory when a component above the last one names a file.
    ///
    /// A component that does not exist passes, so a read answers the error of the path itself.
    fn check_kinds(&self, rel: RelPath<'_>) -> io::Result<()> {
        if rel.is_empty() {
            return Ok(());
        }

        let mut current = self.root.clone();
        let mut components = rel.as_str().split('/').peekable();
        while let Some(component) = components.next() {
            current.push(component);
            let last = components.peek().is_none();
            match fs::metadata(&current) {
                Ok(metadata) if !metadata.is_dir() && !last => {
                    return Err(io::ErrorKind::NotADirectory.into());
                }
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }

        Ok(())
    }

    /// Returns the physical path that a write to `rel` lands on, with its parents created.
    ///
    /// A path that leaves the root answers permission-denied, and so does a path whose deepest
    /// existing ancestor leaves it. The last component stays as written, so a write replaces a
    /// symlink instead of the file that it names.
    fn write_target(&self, rel: RelPath<'_>) -> io::Result<PathBuf> {
        let root = self.canonical_root()?;
        let target = self.root.join(rel.as_str());

        match fs::canonicalize(&target) {
            Ok(resolved) => {
                self.check_inside(&root, &resolved)?;
                return Ok(target);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }

        let parent = target.parent().unwrap_or(&self.root);
        let mut ancestor = parent.to_owned();
        let resolved = loop {
            match fs::canonicalize(&ancestor) {
                Ok(resolved) => break resolved,
                Err(error) if error.kind() == io::ErrorKind::NotFound => match ancestor.parent() {
                    Some(parent) => ancestor = parent.to_owned(),
                    None => return Err(error),
                },
                Err(error) => return Err(error),
            }
        };

        self.check_inside(&root, &resolved)?;
        if !fs::metadata(&resolved)?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }

        fs::create_dir_all(parent)?;
        Ok(target)
    }

    /// Returns the physical path of the entry that a removal of `rel` takes.
    ///
    /// A path that leaves the root answers permission-denied. A path that names nothing keeps
    /// its not-found, which the caller reports from the entry itself.
    fn remove_target(&self, rel: RelPath<'_>) -> io::Result<PathBuf> {
        let root = self.canonical_root()?;
        let target = self.root.join(rel.as_str());

        match fs::canonicalize(&target) {
            Ok(resolved) => self.check_inside(&root, &resolved)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }

        Ok(target)
    }
}

impl Source for DirSource {
    #[expect(
        unsafe_code,
        reason = "a memory map is the only way to read a file without a copy, and ADR 0002 holds its rule"
    )]
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        let path = self.resolve(*path)?;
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
        let path = self.resolve(*path)?;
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

        // A directory lists in the order of its filesystem, which differs between platforms and
        // between filesystems. Sorting here is what makes a listing of one Source match the
        // listing of the Virtual File System, which merges through a BTreeMap.
        entries.sort_by(|left, right| left.name.cmp(&right.name));

        Ok(entries)
    }

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        if path.is_empty() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        fs::create_dir_all(&self.root)?;
        let target = self.write_target(*path)?;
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

        let target = self.remove_target(*path)?;
        if fs::metadata(&target)?.is_dir() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        fs::remove_file(target)
    }

    fn create_dir(&self, path: &RelPath<'_>) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let root = self.canonical_root()?;
        let target = self.root.join(path.as_str());
        fs::create_dir_all(&target)?;
        self.check_inside(&root, &fs::canonicalize(&target)?)
    }

    fn directory(&self) -> Option<&Path> {
        Some(&self.root)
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
