//! A pack-backed source.

use std::{ops::Range, path::Path, sync::Arc};

use bytes::Bytes;
use memmap2::Mmap;

use crate::{
    error::{PackError, VfsError},
    pack::PackMetadata,
    pack::format::{
        Chunk, Entry, Header, INDEX_ALIGNMENT, Index, MAGIC, Size, TRAILER_LEN, TRAILER_MAGIC,
        checksum_bytes, decode_header, decode_index, decode_trailer, hash_bytes, pack_name,
        validate,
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
        let mmap = unsafe { Mmap::map(&file)? };
        let len = mmap.len() as u64;
        let trailer_start = len
            .checked_sub(TRAILER_LEN as u64)
            .ok_or_else(|| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        let trailer_start = usize::try_from(trailer_start)
            .map_err(|_| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        let trailer_bytes = mmap
            .get(trailer_start..)
            .ok_or_else(|| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        let (trailer, consumed) = decode_trailer(trailer_bytes)
            .map_err(|reason| VfsError::corrupt(Arc::clone(&name), reason))?;

        if consumed != TRAILER_LEN
            || trailer.magic != TRAILER_MAGIC
            || trailer.format_version != crate::pack::format::FORMAT_VERSION
            || trailer.header_len == 0
        {
            return Err(VfsError::corrupt(name, PackError::BadHeader));
        }

        if !trailer.index_offset.is_multiple_of(INDEX_ALIGNMENT) {
            return Err(VfsError::corrupt(name, PackError::IndexOutOfBounds));
        }

        let header_offset = len
            .checked_sub(TRAILER_LEN as u64)
            .and_then(|offset| offset.checked_sub(trailer.header_len as u64))
            .ok_or_else(|| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        let index_end = trailer
            .index_offset
            .checked_add(trailer.index_size)
            .ok_or_else(|| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        if index_end != header_offset {
            return Err(VfsError::corrupt(name, PackError::IndexOutOfBounds));
        }

        let header_start = usize::try_from(header_offset)
            .map_err(|_| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        let (header, consumed) = decode_header(&mmap[header_start..])
            .map_err(|reason| VfsError::corrupt(Arc::clone(&name), reason))?;

        if consumed != trailer.header_len as usize {
            return Err(VfsError::corrupt(name, PackError::BadHeader));
        }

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
            || header.header_len != trailer.header_len
            || header.index_offset != trailer.index_offset
            || header.index_size != trailer.index_size
        {
            return Err(VfsError::corrupt(name, PackError::BadHeader));
        }

        let index_start = usize::try_from(trailer.index_offset)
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
            if let Some(expected) = entry.content_hash
                && hash_bytes(&data) != expected
            {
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

        match entry.size {
            Size::Unpacked(raw) => {
                if raw == 0 {
                    return Ok(Bytes::new());
                }

                let chunk = &chunks[0];
                Ok(self.slice(chunk.offset, chunk.stored_size as u64))
            }
            Size::Zstd(_, _) => {
                let mut output = Vec::new();
                for chunk in chunks {
                    let data = self.decompress(chunk)?;
                    output.extend_from_slice(&data);
                }
                Ok(Bytes::from(output))
            }
        }
    }

    fn decompress(&self, chunk: &Chunk) -> Result<Vec<u8>, VfsError> {
        let bytes = self.slice_bytes(chunk.offset, chunk.stored_size as u64);
        let Some(expected) = chunk.checksum else {
            return Err(VfsError::corrupt(
                Arc::clone(&self.name),
                PackError::InvalidChunk,
            ));
        };
        if checksum_bytes(&bytes) != expected {
            return Err(VfsError::corrupt(
                Arc::clone(&self.name),
                PackError::ChecksumMismatch,
            ));
        }

        let data = zstd::bulk::decompress(&bytes, chunk.raw_size as usize).map_err(|error| {
            VfsError::corrupt(Arc::clone(&self.name), PackError::Decode(error.to_string()))
        })?;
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
            return Ok(Metadata::Directory);
        }

        if let Some(entry) = self.entry(path) {
            return Ok(Metadata::File {
                len: entry.size.raw(),
            });
        }

        let prefix = self.directory_prefix(path);
        if self
            .index
            .entries
            .iter()
            .any(|entry| entry.path.starts_with(&prefix))
        {
            return Ok(Metadata::Directory);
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

        if self.metadata(path)?.is_dir() {
            Err(VfsError::IsADirectory)
        } else {
            Err(VfsError::NotFound)
        }
    }

    fn read_range(&self, path: &RelPath<'_>, range: Range<u64>) -> Result<Bytes, VfsError> {
        let entry = self.entry(path).ok_or_else(|| {
            if self.metadata(path).is_ok_and(|metadata| metadata.is_dir()) {
                VfsError::IsADirectory
            } else {
                VfsError::NotFound
            }
        })?;

        if range.start > range.end || range.end > entry.size.raw() {
            return Err(VfsError::OutOfRange);
        }

        if range.start == range.end {
            return Ok(Bytes::new());
        }

        let chunks = &self.index.chunks
            [entry.first_chunk as usize..(entry.first_chunk + entry.chunk_count) as usize];

        match entry.size {
            Size::Unpacked(_) => {
                let chunk = &chunks[0];
                Ok(self.slice(chunk.offset + range.start, range.end - range.start))
            }
            Size::Zstd(_, _) => {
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
        }
    }

    fn read_dir(&self, path: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        if !path.is_empty() {
            if self.entry(path).is_some() {
                return Err(VfsError::NotADirectory);
            }
            if self.metadata(path)?.is_file() {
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

#[cfg(test)]
mod tests {
    use std::{fs, io::Cursor, path::PathBuf};

    use super::*;
    use crate::pack::format::encode_index;
    use crate::pack::{Compression, PackOptions, PackWriter};

    type Mutation = fn(&mut Vec<u8>);

    fn sample_pack() -> Vec<u8> {
        let mut writer =
            PackWriter::new(Cursor::new(Vec::new()), 7, PackOptions::default()).unwrap();
        writer
            .add_file("a.txt", 4, Cursor::new(b"data"), Compression::Stored)
            .unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn zstd_pack() -> Vec<u8> {
        let mut writer =
            PackWriter::new(Cursor::new(Vec::new()), 7, PackOptions::default()).unwrap();
        writer
            .add_file("a.txt", 4, Cursor::new(b"data"), Compression::Zstd)
            .unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn trailer_range(bytes: &[u8]) -> Range<usize> {
        bytes.len() - TRAILER_LEN..bytes.len()
    }

    fn read_trailer(bytes: &[u8]) -> crate::pack::format::Trailer {
        decode_trailer(&bytes[trailer_range(bytes)]).unwrap().0
    }

    fn write_trailer(bytes: &mut [u8], trailer: &crate::pack::format::Trailer) {
        let range = trailer_range(bytes);
        bytes[range].copy_from_slice(&crate::pack::format::encode_trailer(trailer).unwrap());
    }

    fn header_range(bytes: &[u8]) -> Range<usize> {
        let end = bytes.len() - TRAILER_LEN;
        let start = end - read_trailer(bytes).header_len as usize;
        start..end
    }

    fn read_header(bytes: &[u8]) -> Header {
        decode_header(&bytes[header_range(bytes)]).unwrap().0
    }

    fn write_header(bytes: &mut [u8], header: &Header) {
        let range = header_range(bytes);
        let encoded = crate::pack::format::encode_header(header).unwrap();
        assert_eq!(encoded.len(), range.len());
        bytes[range].copy_from_slice(&encoded);
    }

    fn write_file(bytes: &[u8]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.pak");
        fs::write(&path, bytes).unwrap();
        (dir, path)
    }

    #[test]
    fn open_rejects_every_broken_field() {
        let cases: Vec<(&str, Mutation)> = vec![
            ("trailer magic", |bytes| {
                let mut trailer = read_trailer(bytes);
                trailer.magic[0] ^= 0xff;
                write_trailer(bytes, &trailer);
            }),
            ("trailer format version", |bytes| {
                let mut trailer = read_trailer(bytes);
                trailer.format_version = 99;
                write_trailer(bytes, &trailer);
            }),
            ("trailer header length", |bytes| {
                let mut trailer = read_trailer(bytes);
                trailer.header_len = 0;
                write_trailer(bytes, &trailer);
            }),
            ("trailer index offset", |bytes| {
                let mut trailer = read_trailer(bytes);
                trailer.index_offset = 1;
                write_trailer(bytes, &trailer);
            }),
            ("trailer index size", |bytes| {
                let mut trailer = read_trailer(bytes);
                trailer.index_size = 0;
                write_trailer(bytes, &trailer);
            }),
            ("header magic", |bytes| {
                let mut header = read_header(bytes);
                header.magic[0] ^= 0xff;
                write_header(bytes, &header);
            }),
            ("header format version", |bytes| {
                let mut header = read_header(bytes);
                header.format_version = 99;
                write_header(bytes, &header);
            }),
            ("header pack version", |bytes| {
                let mut header = read_header(bytes);
                header.pack_version = 0;
                write_header(bytes, &header);
            }),
            ("header index hash", |bytes| {
                let mut header = read_header(bytes);
                header.index_hash ^= 0xff;
                write_header(bytes, &header);
            }),
            ("header index offset", |bytes| {
                let mut header = read_header(bytes);
                header.index_offset = 0;
                write_header(bytes, &header);
            }),
            ("index bytes", |bytes| {
                let offset = read_trailer(bytes).index_offset as usize;
                bytes[offset] ^= 0xff;
            }),
            ("truncated", |bytes| {
                bytes.pop();
            }),
            ("trailing byte", |bytes| bytes.push(0)),
        ];

        for (name, mutate) in cases {
            let mut bytes = sample_pack();
            mutate(&mut bytes);
            let (_dir, path) = write_file(&bytes);
            assert!(
                matches!(
                    PackageSource::open(&path),
                    Err(VfsError::CorruptPack { .. })
                ),
                "{name}"
            );
        }
    }

    #[test]
    fn read_reports_a_broken_zstd_frame_as_a_corrupt_pack() {
        let mut bytes = zstd_pack();
        let mut header = read_header(&bytes);
        let index_start = header.index_offset as usize;
        let index_end = index_start + header.index_size as usize;
        let mut index = decode_index(&bytes[index_start..index_end], &header).unwrap();

        let chunk = &index.chunks[0];
        let start = chunk.offset as usize;
        let garbage = vec![0xff_u8; chunk.stored_size as usize];
        bytes[start..start + garbage.len()].copy_from_slice(&garbage);
        index.chunks[0].checksum = Some(checksum_bytes(&garbage));

        let encoded = encode_index(&index).unwrap();
        assert_eq!(encoded.len(), index_end - index_start);
        bytes[index_start..index_end].copy_from_slice(&encoded);
        header.index_hash = hash_bytes(&encoded);
        write_header(&mut bytes, &header);

        let (_dir, path) = write_file(&bytes);
        let source = PackageSource::open(&path).unwrap();
        assert!(matches!(
            source.read(&RelPath::new("a.txt").unwrap()),
            Err(VfsError::CorruptPack {
                reason: PackError::Decode(_),
                ..
            })
        ));
    }

    #[test]
    fn open_rejects_a_file_shorter_than_the_trailer() {
        let (_dir, path) = write_file(b"DCPK");
        assert!(matches!(
            PackageSource::open(&path),
            Err(VfsError::CorruptPack {
                reason: PackError::IndexOutOfBounds,
                ..
            })
        ));
    }

    #[test]
    fn open_rejects_a_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            PackageSource::open(dir.path().join("missing.pak")),
            Err(VfsError::Io(_))
        ));
    }
}
