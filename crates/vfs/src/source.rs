//! VFS sources and their common contract.

use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        RwLock,
        atomic::{AtomicU64, Ordering},
    },
};

use bytes::Bytes;

use crate::{
    error::VfsError,
    path::{PathError, RelPath, validate_component},
};

/// Metadata for a file or directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metadata {
    /// The file length in bytes. A directory has length zero.
    pub len: u64,
    /// Whether the path is a directory.
    pub is_dir: bool,
    /// Whether the path is a file.
    pub is_file: bool,
}

impl Metadata {
    fn file(len: u64) -> Self {
        Self {
            len,
            is_dir: false,
            is_file: true,
        }
    }

    fn directory() -> Self {
        Self {
            len: 0,
            is_dir: true,
            is_file: false,
        }
    }
}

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
    /// Returns metadata for `path`.
    fn metadata(&self, path: &RelPath<'_>) -> Result<Metadata, VfsError>;

    /// Reads all bytes of `path`.
    fn read(&self, path: &RelPath<'_>) -> Result<Bytes, VfsError>;

    /// Reads `range` from `path`. It returns exactly `range.len()` bytes or an error.
    fn read_range(&self, path: &RelPath<'_>, range: Range<u64>) -> Result<Bytes, VfsError>;

    /// Lists the entries in directory `path`.
    fn read_dir(&self, path: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError>;

    /// Returns whether this source accepts writes.
    fn is_writable(&self) -> bool {
        false
    }

    /// Writes `data` to `path`.
    fn write(&self, _path: &RelPath<'_>, _data: Bytes) -> Result<(), VfsError> {
        Err(VfsError::ReadOnly)
    }
}

/// A source backed by a physical directory.
#[derive(Debug, Clone)]
pub struct DirSource {
    root: PathBuf,
}

impl DirSource {
    /// Opens a physical directory as a source.
    pub fn new(root: impl AsRef<Path>) -> Result<Self, VfsError> {
        let root = fs::canonicalize(root)?;
        if !fs::metadata(&root)?.is_dir() {
            return Err(VfsError::NotADirectory);
        }

        Ok(Self { root })
    }

    fn path(&self, rel: RelPath<'_>) -> PathBuf {
        if rel.is_empty() {
            self.root.clone()
        } else {
            self.root.join(rel.as_str())
        }
    }

    fn checked(&self, rel: RelPath<'_>) -> Result<PathBuf, VfsError> {
        let path = self.path(rel);
        if rel.is_empty() {
            return Ok(path);
        }

        let mut current = self.root.clone();
        for component in rel.as_str().split('/') {
            current.push(component);
            match fs::symlink_metadata(&current) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    return Err(PathError::Symlink.into());
                }
                Ok(metadata) if !metadata.is_dir() && current != path => {
                    return Err(VfsError::NotADirectory);
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }

        Ok(path)
    }

    fn checked_parent(&self, path: &Path) -> Result<(), VfsError> {
        let Some(parent) = path.parent() else {
            return Ok(());
        };

        let mut current = self.root.clone();
        let relative = parent
            .strip_prefix(&self.root)
            .map_err(|_| VfsError::InvalidPath(PathError::Symlink))?;
        for component in relative.components() {
            current.push(component);
            match fs::symlink_metadata(&current) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    return Err(PathError::Symlink.into());
                }
                Ok(metadata) if !metadata.is_dir() => return Err(VfsError::NotADirectory),
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    fs::create_dir(&current)?;
                }
                Err(error) => return Err(error.into()),
            }
        }

        Ok(())
    }
}

impl Source for DirSource {
    fn metadata(&self, path: &RelPath<'_>) -> Result<Metadata, VfsError> {
        let path = self.checked(*path)?;
        let metadata = fs::symlink_metadata(path).map_err(map_not_found)?;
        if metadata.file_type().is_symlink() {
            return Err(PathError::Symlink.into());
        }

        if metadata.is_dir() {
            Ok(Metadata::directory())
        } else if metadata.is_file() {
            Ok(Metadata::file(metadata.len()))
        } else {
            Err(VfsError::NotFound)
        }
    }

    fn read(&self, path: &RelPath<'_>) -> Result<Bytes, VfsError> {
        let path = self.checked(*path)?;
        let metadata = fs::symlink_metadata(&path).map_err(map_not_found)?;
        if metadata.file_type().is_symlink() {
            return Err(PathError::Symlink.into());
        }
        if metadata.is_dir() {
            return Err(VfsError::IsADirectory);
        }

        Ok(Bytes::from(fs::read(path)?))
    }

    fn read_range(&self, path: &RelPath<'_>, range: Range<u64>) -> Result<Bytes, VfsError> {
        let path = self.checked(*path)?;
        let mut file = File::open(path).map_err(map_not_found)?;
        let len = file.metadata()?.len();
        if range.start > range.end || range.end > len {
            return Err(VfsError::OutOfRange);
        }

        let length = usize::try_from(range.end - range.start).map_err(|_| VfsError::OutOfRange)?;
        let mut data = vec![0; length];
        file.seek(SeekFrom::Start(range.start))?;
        file.read_exact(&mut data)?;
        Ok(Bytes::from(data))
    }

    fn read_dir(&self, path: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        let path = self.checked(*path)?;
        let metadata = fs::symlink_metadata(&path).map_err(map_not_found)?;
        if metadata.file_type().is_symlink() {
            return Err(PathError::Symlink.into());
        }
        if !metadata.is_dir() {
            return Err(VfsError::NotADirectory);
        }

        let mut entries = Vec::new();
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            if file_type.is_symlink() {
                return Err(PathError::Symlink.into());
            }

            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| VfsError::InvalidPath(PathError::InvalidByte))?;
            validate_component(&name)?;
            entries.push(DirEntry {
                name,
                is_dir: file_type.is_dir(),
            });
        }

        Ok(entries)
    }

    fn is_writable(&self) -> bool {
        true
    }

    fn write(&self, path: &RelPath<'_>, data: Bytes) -> Result<(), VfsError> {
        if path.is_empty() {
            return Err(VfsError::IsADirectory);
        }

        let target = self.checked(*path)?;
        self.checked_parent(&target)?;
        if let Ok(metadata) = fs::symlink_metadata(&target) {
            if metadata.file_type().is_symlink() {
                return Err(PathError::Symlink.into());
            }
            if metadata.is_dir() {
                return Err(VfsError::IsADirectory);
            }
        }

        let temporary = temporary_path(&target);
        let result = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            file.write_all(&data)?;
            file.sync_all()?;
            drop(file);

            match fs::rename(&temporary, &target) {
                Ok(()) => Ok(()),
                // Only Windows refuses to rename onto an existing file. Tests run on
                // one platform, so this retry has no test on the others.
                Err(error)
                    if cfg!(windows)
                        && matches!(
                            error.kind(),
                            std::io::ErrorKind::AlreadyExists
                                | std::io::ErrorKind::PermissionDenied
                        ) =>
                {
                    fs::remove_file(&target)?;
                    fs::rename(&temporary, &target)?;
                    Ok(())
                }
                Err(error) => Err(error),
            }
        })();

        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }

        result.map_err(Into::into)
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

fn map_not_found(error: std::io::Error) -> VfsError {
    if error.kind() == std::io::ErrorKind::NotFound {
        VfsError::NotFound
    } else {
        VfsError::Io(error)
    }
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
    pub fn insert(&self, path: impl Into<String>, data: impl Into<Bytes>) -> Result<(), VfsError> {
        let path = path.into();
        let rel = RelPath::new(&path)?;
        self.write(&rel, data.into())
    }

    fn is_directory(&self, path: &str) -> bool {
        let prefix = format!("{path}/");
        self.files
            .read()
            .expect("memory source lock poisoned")
            .keys()
            .any(|key| key.starts_with(&prefix))
    }
}

impl Source for MemorySource {
    fn metadata(&self, path: &RelPath<'_>) -> Result<Metadata, VfsError> {
        if path.is_empty() {
            return Ok(Metadata::directory());
        }

        let files = self.files.read().expect("memory source lock poisoned");
        if let Some(data) = files.get(path.as_str()) {
            return Ok(Metadata::file(data.len() as u64));
        }

        let prefix = format!("{}/", path.as_str());
        if files.keys().any(|key| key.starts_with(&prefix)) {
            return Ok(Metadata::directory());
        }

        Err(VfsError::NotFound)
    }

    fn read(&self, path: &RelPath<'_>) -> Result<Bytes, VfsError> {
        if path.is_empty() {
            return Err(VfsError::IsADirectory);
        }

        let data = {
            let files = self.files.read().expect("memory source lock poisoned");
            files.get(path.as_str()).cloned()
        };

        match data {
            Some(data) => Ok(data),
            None if self.is_directory(path.as_str()) => Err(VfsError::IsADirectory),
            None => Err(VfsError::NotFound),
        }
    }

    fn read_range(&self, path: &RelPath<'_>, range: Range<u64>) -> Result<Bytes, VfsError> {
        let data = self.read(path)?;
        if range.start > range.end || range.end > data.len() as u64 {
            return Err(VfsError::OutOfRange);
        }

        let start = usize::try_from(range.start).map_err(|_| VfsError::OutOfRange)?;
        let end = usize::try_from(range.end).map_err(|_| VfsError::OutOfRange)?;
        Ok(data.slice(start..end))
    }

    fn read_dir(&self, path: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        if !path.is_empty() {
            let files = self.files.read().expect("memory source lock poisoned");
            if files.contains_key(path.as_str()) {
                return Err(VfsError::NotADirectory);
            }
            let prefix = format!("{}/", path.as_str());
            if !files.keys().any(|key| key.starts_with(&prefix)) {
                return Err(VfsError::NotFound);
            }
        }

        let prefix = if path.is_empty() {
            String::new()
        } else {
            format!("{}/", path.as_str())
        };

        let files = self.files.read().expect("memory source lock poisoned");
        let mut entries: BTreeMap<String, bool> = BTreeMap::new();
        for key in files.keys().filter(|key| key.starts_with(&prefix)) {
            let rest = &key[prefix.len()..];
            let (name, is_dir) = match rest.split_once('/') {
                Some((name, _)) => (name, true),
                None => (rest, false),
            };
            entries.entry(name.to_owned()).or_insert(is_dir);
        }

        Ok(entries
            .into_iter()
            .map(|(name, is_dir)| DirEntry { name, is_dir })
            .collect())
    }

    fn is_writable(&self) -> bool {
        true
    }

    fn write(&self, path: &RelPath<'_>, data: Bytes) -> Result<(), VfsError> {
        if path.is_empty() {
            return Err(VfsError::IsADirectory);
        }

        if self.is_directory(path.as_str()) {
            return Err(VfsError::IsADirectory);
        }

        if let Some((parent, _)) = path.as_str().rsplit_once('/') {
            let parent = RelPath::new(parent)?;
            if self
                .metadata(&parent)
                .is_ok_and(|metadata| metadata.is_file)
            {
                return Err(VfsError::NotADirectory);
            }
        }

        self.files
            .write()
            .expect("memory source lock poisoned")
            .insert(path.as_str().to_owned(), data);
        Ok(())
    }
}
