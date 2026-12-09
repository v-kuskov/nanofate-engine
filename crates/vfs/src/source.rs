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

use crate::path::{PathError, RelPath, ancestors, validate_component};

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
    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>>;

    /// Writes `data` to `path`.
    ///
    /// A source that does not accept writes answers permission-denied.
    fn write(&self, _path: &RelPath<'_>, _data: &[u8]) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    }
}

/// A source backed by a physical directory.
#[derive(Debug, Clone)]
pub struct DirSource {
    root: PathBuf,
    policy: WritePolicy,
}

/// Whether a source accepts writes or refuses them. A source states it when it is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WritePolicy {
    /// The source writes files into its directory.
    Accepted,
    /// The source refuses every write.
    Refused,
}

impl DirSource {
    /// Opens a physical directory that accepts writes as a source.
    pub fn writable(root: impl AsRef<Path>) -> io::Result<Self> {
        Self::open(root, WritePolicy::Accepted)
    }

    /// Opens a physical directory that refuses writes as a source.
    pub fn read_only(root: impl AsRef<Path>) -> io::Result<Self> {
        Self::open(root, WritePolicy::Refused)
    }

    /// Creates a writable source for a directory that does not exist yet.
    ///
    /// The source reports not-found until the first write creates the directory.
    pub fn deferred(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_owned(),
            policy: WritePolicy::Accepted,
        }
    }

    fn open(root: impl AsRef<Path>, policy: WritePolicy) -> io::Result<Self> {
        let root = fs::canonicalize(root)?;
        if !fs::metadata(&root)?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }

        Ok(Self { root, policy })
    }

    fn path(&self, rel: RelPath<'_>) -> PathBuf {
        if rel.is_empty() {
            self.root.clone()
        } else {
            self.root.join(rel.as_str())
        }
    }

    fn checked(&self, rel: RelPath<'_>) -> io::Result<PathBuf> {
        let path = self.path(rel);
        if rel.is_empty() {
            return Ok(path);
        }

        let mut current = self.root.clone();
        for component in rel.as_str().split('/') {
            current.push(component);
            match fs::metadata(&current) {
                Ok(metadata) if !metadata.is_dir() && current != path => {
                    return Err(io::ErrorKind::NotADirectory.into());
                }
                Ok(_) => {}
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
        let path = self.checked(*path)?;
        if fs::metadata(&path)?.is_dir() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        let file = fs::File::open(&path)?;
        if file.metadata()?.len() == 0 {
            return Ok(Bytes::new());
        }

        Ok(Bytes::from_owner(unsafe { Mmap::map(&file)? }))
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        let path = self.checked(*path)?;
        if !fs::metadata(&path)?.is_dir() {
            return Err(io::ErrorKind::NotADirectory.into());
        }

        let mut entries = Vec::new();
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let metadata = fs::metadata(entry.path())?;

            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| io::Error::from(PathError::InvalidByte))?;
            validate_component(&name).map_err(io::Error::from)?;
            entries.push(DirEntry {
                name,
                is_dir: metadata.is_dir(),
            });
        }

        Ok(entries)
    }

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        if self.policy == WritePolicy::Refused {
            return Err(io::ErrorKind::PermissionDenied.into());
        }

        if path.is_empty() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        let target = self.checked(*path)?;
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
        self.write(&rel, &data.into())
    }

    fn is_directory(&self, path: &str) -> bool {
        has_child(&self.files.read(), path)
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
            None if self.is_directory(path.as_str()) => Err(io::ErrorKind::IsADirectory.into()),
            None => Err(io::ErrorKind::NotFound.into()),
        }
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        if !path.is_empty() {
            let files = self.files.read();
            if files.contains_key(path.as_str()) {
                return Err(io::ErrorKind::NotADirectory.into());
            }
            let prefix = format!("{}/", path.as_str());
            if !files.keys().any(|key| key.starts_with(&prefix)) {
                return Err(io::ErrorKind::NotFound.into());
            }
        }

        let prefix = if path.is_empty() {
            String::new()
        } else {
            format!("{}/", path.as_str())
        };

        let files = self.files.read();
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

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        let mut files = self.files.write();

        if path.is_empty() || has_child(&files, path.as_str()) {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        if ancestors(path.as_str()).any(|ancestor| files.contains_key(ancestor)) {
            return Err(io::ErrorKind::NotADirectory.into());
        }

        files.insert(path.as_str().to_owned(), Bytes::copy_from_slice(data));
        Ok(())
    }
}

fn has_child(files: &BTreeMap<String, Bytes>, path: &str) -> bool {
    let prefix = format!("{path}/");
    files.keys().any(|key| key.starts_with(&prefix))
}
