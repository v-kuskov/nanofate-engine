//! A pack-backed source.

use std::{ops::Range, path::Path, sync::Arc};

use bytes::Bytes;
use memmap2::Mmap;

use crate::{
    error::{PackError, VfsError},
    pack::PackMetadata,
    pack::format::{
        Chunk, Entry, Header, Index, MAGIC, METHOD_STORED, METHOD_ZSTD, checksum_bytes,
        decode_header, decode_index, hash_bytes, pack_name, validate,
    },
    path::RelPath,
    source::{DirEntry, Metadata, Source},
};

#[derive(Debug)]
struct MmapOwner(Mmap);

impl AsRef<[u8]> for MmapOwner {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Debug, Clone)]
struct MmapBytes(Arc<MmapOwner>);

impl AsRef<[u8]> for MmapBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0.0
    }
}

/// A source backed by a memory-mapped DCPK pack.
#[derive(Debug)]
pub struct PackageSource {
    mmap: Arc<MmapOwner>,
    index: Index,
    header: Header,
    name: Arc<str>,
}

impl PackageSource {
    /// Opens and validates a pack.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, VfsError> {
        let path = path.as_ref();
        let name = pack_name(path);
        let file = std::fs::File::open(path)?;
        let len = file.metadata()?.len();
        let mmap = unsafe { Mmap::map(&file)? };
        let (header, consumed) =
            decode_header(&mmap).map_err(|reason| VfsError::corrupt(Arc::clone(&name), reason))?;

        if header.magic != MAGIC {
            return Err(VfsError::corrupt(name, PackError::BadMagic));
        }

        if header.format_version != crate::pack::format::FORMAT_VERSION {
            return Err(VfsError::corrupt(
                name,
                PackError::UnsupportedVersion(header.format_version),
            ));
        }

        if header.pack_version == 0
            || header.flags
                & !(crate::pack::format::HEADER_HAS_ZSTD
                    | crate::pack::format::HEADER_HAS_CONTENT_HASH)
                != 0
        {
            return Err(VfsError::corrupt(name, PackError::BadHeader));
        }

        if header.header_len as usize != consumed {
            return Err(VfsError::corrupt(name, PackError::BadHeader));
        }

        if header.index_offset < header.header_len as u64 {
            return Err(VfsError::corrupt(name, PackError::IndexOutOfBounds));
        }

        let index_end = header
            .index_offset
            .checked_add(header.index_size)
            .ok_or_else(|| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        if index_end != len {
            return Err(VfsError::corrupt(name, PackError::IndexOutOfBounds));
        }

        let index_start = usize::try_from(header.index_offset)
            .map_err(|_| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        let index_end = usize::try_from(index_end)
            .map_err(|_| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        let index_bytes = mmap
            .get(index_start..index_end)
            .ok_or_else(|| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;

        if hash_bytes(index_bytes) != header.index_hash {
            return Err(VfsError::corrupt(name, PackError::BadIndexHash));
        }

        let index = decode_index(index_bytes, &header)
            .map_err(|reason| VfsError::corrupt(Arc::clone(&name), reason))?;
        validate(&header, &index, len).map_err(|reason| VfsError::corrupt(name, reason))?;

        Ok(Self {
            mmap: Arc::new(MmapOwner(mmap)),
            index,
            header,
            name: pack_name(path),
        })
    }

    /// Returns pack metadata from the header.
    pub fn pack_metadata(&self) -> PackMetadata {
        PackMetadata {
            format_version: self.header.format_version,
            pack_version: self.header.pack_version,
            entry_count: self.header.entry_count,
            chunk_count: self.header.chunk_count,
        }
    }

    /// Returns the paths in pack order.
    pub fn entry_paths(&self) -> impl Iterator<Item = &str> {
        self.index.entries.iter().map(|entry| entry.path.as_str())
    }

    /// Verifies the pack. A full verification reads and hashes every entry.
    pub fn verify(&self, full: bool) -> Result<(), VfsError> {
        if !full {
            return Ok(());
        }

        for entry in &self.index.entries {
            let data = self.read_entry(entry)?;
            if entry.content_hash != 0 && hash_bytes(&data) != entry.content_hash {
                return Err(VfsError::corrupt(
                    Arc::clone(&self.name),
                    PackError::ChecksumMismatch,
                ));
            }
        }

        Ok(())
    }

    fn entry(&self, path: &RelPath<'_>) -> Option<&Entry> {
        self.index.entry(path)
    }

    fn read_entry(&self, entry: &Entry) -> Result<Bytes, VfsError> {
        let chunks = &self.index.chunks
            [entry.first_chunk as usize..(entry.first_chunk + entry.chunk_count) as usize];

        match entry.method() {
            METHOD_STORED => {
                if entry.raw_size == 0 {
                    return Ok(Bytes::new());
                }

                let chunk = &chunks[0];
                Ok(self.slice(chunk.offset, chunk.stored_size as u64))
            }
            METHOD_ZSTD => {
                let mut output = Vec::new();
                for chunk in chunks {
                    let data = self.decompress(chunk)?;
                    output.extend_from_slice(&data);
                }
                Ok(Bytes::from(output))
            }
            method => Err(VfsError::UnsupportedCompression { method }),
        }
    }

    fn decompress(&self, chunk: &Chunk) -> Result<Vec<u8>, VfsError> {
        let bytes = self.slice_bytes(chunk.offset, chunk.stored_size as u64);
        if checksum_bytes(&bytes) != chunk.checksum {
            return Err(VfsError::corrupt(
                Arc::clone(&self.name),
                PackError::ChecksumMismatch,
            ));
        }

        let data = zstd::bulk::decompress(&bytes, chunk.raw_size as usize)?;
        if data.len() != chunk.raw_size as usize {
            return Err(VfsError::corrupt(
                Arc::clone(&self.name),
                PackError::InvalidChunk,
            ));
        }

        Ok(data)
    }

    fn slice_bytes(&self, offset: u64, len: u64) -> Bytes {
        let start = usize::try_from(offset).expect("validated pack offset");
        let end = usize::try_from(offset + len).expect("validated pack offset");
        Bytes::from_owner(MmapBytes(Arc::clone(&self.mmap))).slice(start..end)
    }

    fn slice(&self, offset: u64, len: u64) -> Bytes {
        self.slice_bytes(offset, len)
    }

    fn directory_prefix(&self, path: &RelPath<'_>) -> String {
        if path.is_empty() {
            String::new()
        } else {
            format!("{}/", path.as_str())
        }
    }
}

impl Source for PackageSource {
    fn metadata(&self, path: &RelPath<'_>) -> Result<Metadata, VfsError> {
        if path.is_empty() {
            return Ok(Metadata {
                len: 0,
                is_dir: true,
                is_file: false,
            });
        }

        if let Some(entry) = self.entry(path) {
            return Ok(Metadata {
                len: entry.raw_size,
                is_dir: false,
                is_file: true,
            });
        }

        let prefix = self.directory_prefix(path);
        if self
            .index
            .entries
            .iter()
            .any(|entry| entry.path.starts_with(&prefix))
        {
            return Ok(Metadata {
                len: 0,
                is_dir: true,
                is_file: false,
            });
        }

        Err(VfsError::NotFound)
    }

    fn read(&self, path: &RelPath<'_>) -> Result<Bytes, VfsError> {
        if path.is_empty() {
            return Err(VfsError::IsADirectory);
        }

        if let Some(entry) = self.entry(path) {
            return self.read_entry(entry);
        }

        if self.metadata(path)?.is_dir {
            Err(VfsError::IsADirectory)
        } else {
            Err(VfsError::NotFound)
        }
    }

    fn read_range(&self, path: &RelPath<'_>, range: Range<u64>) -> Result<Bytes, VfsError> {
        let entry = self.entry(path).ok_or_else(|| {
            if self.metadata(path).is_ok_and(|metadata| metadata.is_dir) {
                VfsError::IsADirectory
            } else {
                VfsError::NotFound
            }
        })?;

        if range.start > range.end || range.end > entry.raw_size {
            return Err(VfsError::OutOfRange);
        }

        if range.start == range.end {
            return Ok(Bytes::new());
        }

        let chunks = &self.index.chunks
            [entry.first_chunk as usize..(entry.first_chunk + entry.chunk_count) as usize];

        match entry.method() {
            METHOD_STORED => {
                let chunk = &chunks[0];
                Ok(self.slice(chunk.offset + range.start, range.end - range.start))
            }
            METHOD_ZSTD => {
                let length =
                    usize::try_from(range.end - range.start).map_err(|_| VfsError::OutOfRange)?;
                let mut output = Vec::with_capacity(length);
                let mut raw_start = 0_u64;
                for chunk in chunks {
                    let raw_end = raw_start + chunk.raw_size as u64;
                    if raw_end <= range.start {
                        raw_start = raw_end;
                        continue;
                    }
                    if raw_start >= range.end {
                        break;
                    }

                    let data = self.decompress(chunk)?;
                    let copy_start = range.start.max(raw_start) - raw_start;
                    let copy_end = range.end.min(raw_end) - raw_start;
                    output.extend_from_slice(&data[copy_start as usize..copy_end as usize]);
                    raw_start = raw_end;
                }

                Ok(Bytes::from(output))
            }
            method => Err(VfsError::UnsupportedCompression { method }),
        }
    }

    fn read_dir(&self, path: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        if !path.is_empty() {
            if self.entry(path).is_some() {
                return Err(VfsError::NotADirectory);
            }
            if self.metadata(path)?.is_file {
                return Err(VfsError::NotADirectory);
            }
        }

        let prefix = self.directory_prefix(path);
        let mut entries = std::collections::BTreeMap::new();
        for entry in &self.index.entries {
            let Some(rest) = entry.path.strip_prefix(&prefix) else {
                continue;
            };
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
}
