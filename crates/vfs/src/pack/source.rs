//! A pack-backed source.

use std::{path::Path, sync::Arc};

use bytes::Bytes;
use memmap2::Mmap;

use crate::{
    error::{PackError, VfsError},
    pack::PackMetadata,
    pack::format::{
        CHECKSUM_BLOCK, Entry, FORMAT_VERSION, Header, INDEX_ALIGNMENT, Index, MAGIC, Storage,
        TRAILER_LEN, TRAILER_MAGIC, decode_header, decode_index, decode_trailer, hash_bytes,
        pack_name, validate,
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
    data: Bytes,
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
            || trailer.format_version != FORMAT_VERSION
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

        if header.format_version != FORMAT_VERSION {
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
        validate(&header, &index, len)
            .map_err(|reason| VfsError::corrupt(Arc::clone(&name), reason))?;

        let data_len = usize::try_from(header.data_len)
            .map_err(|_| VfsError::corrupt(Arc::clone(&name), PackError::IndexOutOfBounds))?;
        let data = Bytes::from_owner(MmapBytes(Arc::new(MmapOwner(mmap)))).slice(0..data_len);

        Ok(Self {
            data,
            index,
            header,
            name,
        })
    }

    /// Returns pack metadata from the header.
    pub fn pack_metadata(&self) -> PackMetadata {
        PackMetadata {
            format_version: self.header.format_version,
            pack_version: self.header.pack_version,
            entry_count: self.header.entry_count,
            data_len: self.header.data_len,
        }
    }

    /// Returns the paths in pack order.
    pub fn entry_paths(&self) -> impl Iterator<Item = &str> {
        self.index.entries.iter().map(|entry| entry.path.as_str())
    }

    fn entry(&self, path: &RelPath<'_>) -> Option<&Entry> {
        self.index.entry(path)
    }

    fn read_entry(&self, entry: &Entry) -> Result<Bytes, VfsError> {
        let stored = self.checked_stored(entry)?;

        match entry.storage {
            Storage::Stored { len } => {
                let start = usize::try_from(entry.offset).expect("validated pack offset");
                let end = start + len as usize;
                Ok(self.data.slice(start..end))
            }
            Storage::Zstd { raw, .. } => {
                let data = zstd::bulk::decompress(stored, raw as usize).map_err(|error| {
                    VfsError::corrupt(Arc::clone(&self.name), PackError::Decode(error.to_string()))
                })?;
                if data.len() as u64 != raw {
                    return Err(VfsError::corrupt(
                        Arc::clone(&self.name),
                        PackError::Decode(String::from("the frame holds another length")),
                    ));
                }
                Ok(Bytes::from(data))
            }
        }
    }

    fn checked_stored(&self, entry: &Entry) -> Result<&[u8], VfsError> {
        let len = entry.storage.stored();
        let start = usize::try_from(entry.offset).expect("validated pack offset");
        let end = start + len as usize;

        if len > 0 {
            let first = entry.offset / CHECKSUM_BLOCK;
            let last = (entry.offset + len - 1) / CHECKSUM_BLOCK;
            for block in first..=last {
                if !self.block_matches(block) {
                    return Err(VfsError::corrupt(
                        Arc::clone(&self.name),
                        PackError::ChecksumMismatch,
                    ));
                }
            }
        }

        Ok(&self.data[start..end])
    }

    fn block_matches(&self, block: u64) -> bool {
        let start = block * CHECKSUM_BLOCK;
        let end = (start + CHECKSUM_BLOCK).min(self.header.data_len);
        let start = usize::try_from(start).expect("validated pack offset");
        let end = usize::try_from(end).expect("validated pack offset");
        let expected = self.index.block_checksums[block as usize];
        hash_bytes(&self.data[start..end]) == expected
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
                len: entry.storage.raw(),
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

    fn read_dir(&self, path: &RelPath<'_>) -> Result<Vec<DirEntry>, VfsError> {
        if !path.is_empty() {
            if self.entry(path).is_some() {
                return Err(VfsError::NotADirectory);
            }
            self.metadata(path)?;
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
    use std::fs;

    use super::*;
    use crate::pack::format::{Trailer, encode_header, encode_index, encode_trailer};
    use crate::pack::writer::{Compression, PackWriter};

    fn pack_bytes(entries: &[(&str, &[u8], Compression)]) -> Vec<u8> {
        let mut writer = PackWriter::new(Vec::new(), 7, 3).expect("the writer starts");
        for (path, data, compression) in entries {
            writer
                .add_file(*path, data.len() as u64, *data, *compression)
                .expect("the entry adds");
        }
        writer.finish().expect("the pack finishes")
    }

    struct Parts {
        data: Vec<u8>,
        index: Index,
        header: Header,
        trailer: Trailer,
    }

    fn parts(bytes: &[u8]) -> Parts {
        let (trailer, _) = decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).expect("trailer");
        let header_offset = bytes.len() - TRAILER_LEN - trailer.header_len as usize;
        let (header, _) = decode_header(&bytes[header_offset..]).expect("header");
        let start = trailer.index_offset as usize;
        let end = start + trailer.index_size as usize;
        let index = decode_index(&bytes[start..end], &header).expect("index");
        Parts {
            data: bytes[..start].to_vec(),
            index,
            header,
            trailer,
        }
    }

    fn resync(parts: &mut Parts) {
        let index_bytes = encode_index(&parts.index).expect("index encodes");
        parts.header.entry_count = parts.index.entries.len() as u32;
        parts.header.index_size = index_bytes.len() as u64;
        parts.header.index_hash = hash_bytes(&index_bytes);
        parts.trailer.index_size = parts.header.index_size;
    }

    fn assemble(parts: Parts) -> Vec<u8> {
        let index_bytes = encode_index(&parts.index).expect("index encodes");
        let header_bytes = encode_header(&parts.header).expect("header encodes");
        let mut trailer = parts.trailer;
        trailer.header_len = header_bytes.len() as u32;

        let mut out = parts.data;
        out.resize(trailer.index_offset as usize, 0);
        out.extend_from_slice(&index_bytes);
        out.extend_from_slice(&header_bytes);
        out.extend_from_slice(&encode_trailer(&trailer).expect("trailer encodes"));
        out
    }

    fn open(bytes: &[u8]) -> (tempfile::TempDir, Result<PackageSource, VfsError>) {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("pack.dcpk");
        fs::write(&path, bytes).expect("pack writes");
        let source = PackageSource::open(&path);
        (dir, source)
    }

    fn assert_reason(result: Result<PackageSource, VfsError>, expected: PackError) {
        match result {
            Err(VfsError::CorruptPack { reason, .. }) => assert_eq!(reason, expected),
            Err(other) => panic!("expected a corrupt pack, got {other:?}"),
            Ok(_) => panic!("expected a corrupt pack, but the pack opened"),
        }
    }

    #[test]
    fn open_accepts_a_written_pack() {
        let bytes = pack_bytes(&[("a.txt", b"abc", Compression::Stored)]);
        let (_dir, source) = open(&bytes);
        let source = source.expect("the pack opens");
        assert_eq!(source.pack_metadata().entry_count, 1);
        assert_eq!(
            source
                .read(&RelPath::new("a.txt").unwrap())
                .expect("the entry reads"),
            Bytes::from_static(b"abc")
        );
    }

    #[test]
    fn open_rejects_every_broken_field() {
        let bytes = pack_bytes(&[("a.txt", b"abc", Compression::Stored)]);

        let mut broken = parts(&bytes);
        broken.trailer.magic = *b"DCPKEND!";
        assert_reason(open(&assemble(broken)).1, PackError::BadHeader);

        let mut broken = parts(&bytes);
        broken.trailer.format_version = 99;
        assert_reason(open(&assemble(broken)).1, PackError::BadHeader);

        let mut broken = parts(&bytes);
        broken.header.magic = *b"DCPACK!?";
        assert_reason(open(&assemble(broken)).1, PackError::BadMagic);

        let mut broken = parts(&bytes);
        broken.header.format_version = 99;
        assert_reason(open(&assemble(broken)).1, PackError::UnsupportedVersion(99));

        let mut broken = parts(&bytes);
        broken.header.pack_version = 0;
        assert_reason(open(&assemble(broken)).1, PackError::BadHeader);

        let mut broken = parts(&bytes);
        broken.header.index_size += 1;
        assert_reason(open(&assemble(broken)).1, PackError::BadHeader);

        let mut broken = parts(&bytes);
        broken.trailer.index_size += 1;
        assert_reason(open(&assemble(broken)).1, PackError::IndexOutOfBounds);

        let mut broken = parts(&bytes);
        broken.header.data_len += CHECKSUM_BLOCK;
        assert_reason(open(&assemble(broken)).1, PackError::BadHeader);

        let mut broken = parts(&bytes);
        broken.header.index_offset += INDEX_ALIGNMENT;
        assert_reason(open(&assemble(broken)).1, PackError::BadHeader);

        let mut broken = parts(&bytes);
        broken.index.entries[0].offset = 4;
        resync(&mut broken);
        assert_reason(open(&assemble(broken)).1, PackError::IndexOutOfBounds);

        let mut broken = parts(&bytes);
        broken.index.block_checksums.clear();
        resync(&mut broken);
        assert_reason(open(&assemble(broken)).1, PackError::BadHeader);

        let mut flipped = assemble(parts(&bytes));
        let start = trailer_index_offset(&flipped);
        flipped[start] ^= 0xff;
        assert_reason(open(&flipped).1, PackError::BadIndexHash);
    }

    fn trailer_index_offset(bytes: &[u8]) -> usize {
        let (trailer, _) = decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).expect("trailer");
        trailer.index_offset as usize
    }

    #[test]
    fn open_rejects_a_file_shorter_than_the_trailer() {
        assert_reason(open(&[0_u8; 10]).1, PackError::IndexOutOfBounds);
    }

    #[test]
    fn open_rejects_an_unsorted_index() {
        let bytes = pack_bytes(&[
            ("a.txt", b"a", Compression::Stored),
            ("b.txt", b"b", Compression::Stored),
        ]);
        let mut broken = parts(&bytes);
        broken.index.entries.swap(0, 1);
        resync(&mut broken);
        assert_reason(open(&assemble(broken)).1, PackError::UnsortedPaths);
    }

    #[test]
    fn stored_entries_are_slices_of_the_mapping() {
        let bytes = pack_bytes(&[("a.txt", b"abcdef", Compression::Stored)]);
        let (_dir, source) = open(&bytes);
        let source = source.expect("the pack opens");
        let path = RelPath::new("a.txt").unwrap();

        let first = source.read(&path).expect("the entry reads");
        let second = source.read(&path).expect("the entry reads again");
        assert_eq!(first.as_ptr(), second.as_ptr());
        assert_eq!(first, Bytes::from_static(b"abcdef"));
    }

    #[test]
    fn a_corrupt_block_is_rejected_on_read() {
        let data = vec![9_u8; CHECKSUM_BLOCK as usize + 100];
        let bytes = pack_bytes(&[("a.bin", &data, Compression::Stored)]);

        for position in [10, CHECKSUM_BLOCK as usize + 10] {
            let mut broken = parts(&bytes);
            broken.data[position] ^= 0xff;
            let (_dir, source) = open(&assemble(broken));
            let source = source.expect("the pack opens");
            assert!(matches!(
                source.read(&RelPath::new("a.bin").unwrap()),
                Err(VfsError::CorruptPack {
                    reason: PackError::ChecksumMismatch,
                    ..
                })
            ));
        }
    }

    #[test]
    fn an_empty_stored_entry_reads_empty() {
        let bytes = pack_bytes(&[("empty.txt", b"", Compression::Stored)]);
        let (_dir, source) = open(&bytes);
        let source = source.expect("the pack opens");
        assert_eq!(
            source.read(&RelPath::new("empty.txt").unwrap()).unwrap(),
            Bytes::new()
        );
    }

    #[test]
    fn read_reports_a_broken_zstd_frame_as_a_corrupt_pack() {
        let bytes = pack_bytes(&[("a.txt", b"compress me", Compression::Zstd)]);
        let mut broken = parts(&bytes);
        let entry = broken.index.entries[0].clone();
        let start = entry.offset as usize;
        let end = start + entry.storage.stored() as usize;
        broken.data[start..end].fill(0xff);

        for block in entry.offset / CHECKSUM_BLOCK
            ..=(entry.offset + entry.storage.stored() - 1) / CHECKSUM_BLOCK
        {
            let block_start = (block * CHECKSUM_BLOCK) as usize;
            let block_end =
                (block_start + CHECKSUM_BLOCK as usize).min(broken.header.data_len as usize);
            broken.index.block_checksums[block as usize] =
                hash_bytes(&broken.data[block_start..block_end]);
        }
        resync(&mut broken);

        let (_dir, source) = open(&assemble(broken));
        let source = source.expect("the pack opens");
        assert!(matches!(
            source.read(&RelPath::new("a.txt").unwrap()),
            Err(VfsError::CorruptPack {
                reason: PackError::Decode(_),
                ..
            })
        ));
    }

    #[test]
    fn a_frame_of_another_length_is_rejected() {
        let bytes = pack_bytes(&[("a.txt", b"compress me", Compression::Zstd)]);
        let mut broken = parts(&bytes);
        broken.index.entries[0].storage = Storage::Zstd {
            raw: 4096,
            stored: broken.index.entries[0].storage.stored(),
        };
        resync(&mut broken);

        let (_dir, source) = open(&assemble(broken));
        let source = source.expect("the pack opens");
        assert!(matches!(
            source.read(&RelPath::new("a.txt").unwrap()),
            Err(VfsError::CorruptPack {
                reason: PackError::Decode(_),
                ..
            })
        ));
    }
}
