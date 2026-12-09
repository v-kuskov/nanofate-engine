//! A pack-backed source.

use std::{io, path::Path, sync::Arc};

use bytes::Bytes;
use memmap2::Mmap;

use crate::{
    error::PackError,
    pack::PackMetadata,
    pack::format::{
        Entry, FORMAT_VERSION, Header, INDEX_ALIGNMENT, Index, MAGIC, TRAILER_LEN, TRAILER_MAGIC,
        decode_header, decode_index, decode_trailer, validate,
    },
    path::RelPath,
    source::{DirEntry, Source},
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
}

impl PackageSource {
    /// Opens and validates a pack.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let file = std::fs::File::open(path)?;
        let mmap = unsafe { Mmap::map(&file)? };
        let len = mmap.len() as u64;
        let trailer_start = len
            .checked_sub(TRAILER_LEN as u64)
            .ok_or(PackError::IndexOutOfBounds)?;
        let trailer_start =
            usize::try_from(trailer_start).map_err(|_| PackError::IndexOutOfBounds)?;
        let trailer_bytes = mmap
            .get(trailer_start..)
            .ok_or(PackError::IndexOutOfBounds)?;
        let (trailer, consumed) = decode_trailer(trailer_bytes)?;

        if consumed != TRAILER_LEN || trailer.magic != TRAILER_MAGIC || trailer.header_len == 0 {
            return Err(PackError::BadHeader.into());
        }

        if trailer.format_version != FORMAT_VERSION {
            return Err(PackError::UnsupportedVersion(trailer.format_version).into());
        }

        if !trailer.index_offset.is_multiple_of(INDEX_ALIGNMENT) {
            return Err(PackError::IndexOutOfBounds.into());
        }

        let header_offset = len
            .checked_sub(TRAILER_LEN as u64)
            .and_then(|offset| offset.checked_sub(trailer.header_len as u64))
            .ok_or(PackError::IndexOutOfBounds)?;
        let index_end = trailer
            .index_offset
            .checked_add(trailer.index_size)
            .ok_or(PackError::IndexOutOfBounds)?;
        if index_end != header_offset {
            return Err(PackError::IndexOutOfBounds.into());
        }

        let header_start =
            usize::try_from(header_offset).map_err(|_| PackError::IndexOutOfBounds)?;
        let (header, consumed) = decode_header(&mmap[header_start..])?;

        if consumed != trailer.header_len as usize {
            return Err(PackError::BadHeader.into());
        }

        if header.magic != MAGIC {
            return Err(PackError::BadMagic.into());
        }

        if header.format_version != FORMAT_VERSION {
            return Err(PackError::UnsupportedVersion(header.format_version).into());
        }

        if header.pack_version == 0
            || header.header_len != trailer.header_len
            || header.index_offset != trailer.index_offset
            || header.index_size != trailer.index_size
        {
            return Err(PackError::BadHeader.into());
        }

        let index_start =
            usize::try_from(trailer.index_offset).map_err(|_| PackError::IndexOutOfBounds)?;
        let index_end = usize::try_from(index_end).map_err(|_| PackError::IndexOutOfBounds)?;
        let index_bytes = mmap
            .get(index_start..index_end)
            .ok_or(PackError::IndexOutOfBounds)?;

        let index = decode_index(index_bytes, &header)?;
        validate(&header, &index, len)?;

        let data_len = usize::try_from(header.data_len).map_err(|_| PackError::IndexOutOfBounds)?;
        let data = Bytes::from_owner(MmapBytes(Arc::new(MmapOwner(mmap)))).slice(0..data_len);

        Ok(Self {
            data,
            index,
            header,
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

    fn read_entry(&self, entry: &Entry) -> Bytes {
        let start = usize::try_from(entry.offset).expect("validated pack offset");
        let end = start + entry.len as usize;
        self.data.slice(start..end)
    }

    fn is_directory(&self, path: &RelPath<'_>) -> bool {
        let prefix = self.directory_prefix(path);
        self.index
            .entries
            .iter()
            .any(|entry| entry.path.starts_with(&prefix))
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
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        if path.is_empty() {
            return Err(io::ErrorKind::IsADirectory.into());
        }

        if let Some(entry) = self.entry(path) {
            return Ok(self.read_entry(entry));
        }

        if self.is_directory(path) {
            Err(io::ErrorKind::IsADirectory.into())
        } else {
            Err(io::ErrorKind::NotFound.into())
        }
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        if !path.is_empty() {
            if self.entry(path).is_some() {
                return Err(io::ErrorKind::NotADirectory.into());
            }
            if !self.is_directory(path) {
                return Err(io::ErrorKind::NotFound.into());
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
    use std::fs;

    use super::*;
    use crate::pack::format::{Trailer, encode_header, encode_index, encode_trailer};
    use crate::pack::writer::PackWriter;

    fn pack_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = PackWriter::new(Vec::new(), 7).expect("the writer starts");
        for (path, data) in entries {
            writer
                .add_file(*path, data.len() as u64, *data)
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

    fn open(bytes: &[u8]) -> (tempfile::TempDir, io::Result<PackageSource>) {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("pack.dcpk");
        fs::write(&path, bytes).expect("pack writes");
        let source = PackageSource::open(&path);
        (dir, source)
    }

    fn reason(error: &io::Error) -> &PackError {
        error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<PackError>())
            .expect("a corrupt pack carries its reason")
    }

    fn assert_reason(result: io::Result<PackageSource>, expected: PackError) {
        let error = result.expect_err("the pack is rejected");
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(reason(&error), &expected);
    }

    #[test]
    fn open_accepts_a_written_pack() {
        let bytes = pack_bytes(&[("a.txt", b"abc")]);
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
        let bytes = pack_bytes(&[("a.txt", b"abc")]);

        let mut broken = parts(&bytes);
        broken.trailer.magic = *b"DCPKEND!";
        assert_reason(open(&assemble(broken)).1, PackError::BadHeader);

        let mut broken = parts(&bytes);
        broken.trailer.format_version = 99;
        assert_reason(open(&assemble(broken)).1, PackError::UnsupportedVersion(99));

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
        broken.header.data_len = INDEX_ALIGNMENT + 1;
        assert_reason(open(&assemble(broken)).1, PackError::IndexOutOfBounds);

        let mut broken = parts(&bytes);
        broken.header.index_offset += INDEX_ALIGNMENT;
        assert_reason(open(&assemble(broken)).1, PackError::BadHeader);

        let mut broken = parts(&bytes);
        broken.index.entries[0].offset = 4;
        resync(&mut broken);
        assert_reason(open(&assemble(broken)).1, PackError::IndexOutOfBounds);

        let mut broken = parts(&bytes);
        broken.index.entries[0].len = u64::MAX;
        resync(&mut broken);
        assert_reason(open(&assemble(broken)).1, PackError::IndexOutOfBounds);

        let mut flipped = assemble(parts(&bytes));
        let start = trailer_index_offset(&flipped);
        flipped[start] ^= 0xff;
        assert_reason(open(&flipped).1, PackError::BadHeader);
    }

    fn trailer_index_offset(bytes: &[u8]) -> usize {
        let (trailer, _) = decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).expect("trailer");
        trailer.index_offset as usize
    }

    #[test]
    fn open_rejects_a_version_5_pack() {
        let bytes = pack_bytes(&[("a.txt", b"abc")]);

        let mut broken = parts(&bytes);
        broken.header.format_version = 5;
        broken.trailer.format_version = 5;
        assert_reason(open(&assemble(broken)).1, PackError::UnsupportedVersion(5));
    }

    #[test]
    fn open_rejects_a_file_shorter_than_the_trailer() {
        assert_reason(open(&[0_u8; 10]).1, PackError::IndexOutOfBounds);
    }

    #[test]
    fn open_rejects_an_unsorted_index() {
        let bytes = pack_bytes(&[("a.txt", b"a"), ("b.txt", b"b")]);
        let mut broken = parts(&bytes);
        broken.index.entries.swap(0, 1);
        resync(&mut broken);
        assert_reason(open(&assemble(broken)).1, PackError::UnsortedPaths);
    }

    #[test]
    fn entry_reads_are_slices_of_the_mapping() {
        let bytes = pack_bytes(&[("a.txt", b"abcdef")]);
        let (_dir, source) = open(&bytes);
        let source = source.expect("the pack opens");
        let path = RelPath::new("a.txt").unwrap();

        let first = source.read(&path).expect("the entry reads");
        let second = source.read(&path).expect("the entry reads again");
        assert_eq!(first.as_ptr(), second.as_ptr());
        assert_eq!(first, Bytes::from_static(b"abcdef"));
    }

    #[test]
    fn an_empty_entry_reads_empty() {
        let bytes = pack_bytes(&[("empty.txt", b"")]);
        let (_dir, source) = open(&bytes);
        let source = source.expect("the pack opens");
        assert_eq!(
            source.read(&RelPath::new("empty.txt").unwrap()).unwrap(),
            Bytes::new()
        );
    }
}
