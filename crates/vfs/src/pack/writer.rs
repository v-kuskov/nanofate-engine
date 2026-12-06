//! DCPK pack writer.

use std::io::{Read, Write};

use crate::{
    error::VfsError,
    pack::format::{
        CHECKSUM_BLOCK, Entry, FORMAT_VERSION, Header, INDEX_ALIGNMENT, Index, MAGIC, PackString,
        Storage, TRAILER_LEN, TRAILER_MAGIC, Trailer, encode_header, encode_index, encode_trailer,
        hash_bytes,
    },
    path::RelPath,
};

/// A compression choice for one pack entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    /// Store the entry without compression.
    Stored,
    /// Compress the entry with Zstd.
    Zstd,
}

/// Writes a DCPK pack to an output.
#[derive(Debug)]
pub struct PackWriter<W> {
    out: W,
    zstd_level: i32,
    pack_version: u32,
    offset: u64,
    entries: Vec<Entry>,
    block_checksums: Vec<u64>,
    block: Vec<u8>,
}

impl<W: Write> PackWriter<W> {
    /// Starts a pack.
    pub fn new(out: W, pack_version: u32, zstd_level: i32) -> Result<Self, VfsError> {
        if pack_version == 0 {
            return Err(VfsError::Config("pack version must be at least 1".into()));
        }

        let levels = zstd::compression_level_range();
        if !levels.contains(&zstd_level) {
            return Err(VfsError::Config(format!(
                "zstd level must be between {} and {}",
                levels.start(),
                levels.end()
            )));
        }

        Ok(Self {
            out,
            zstd_level,
            pack_version,
            offset: 0,
            entries: Vec::new(),
            block_checksums: Vec::new(),
            block: Vec::with_capacity(CHECKSUM_BLOCK as usize),
        })
    }

    /// Adds one file from `reader`. `len` is the exact number of bytes to read.
    pub fn add_file<R: Read>(
        &mut self,
        path: impl AsRef<str>,
        len: u64,
        mut reader: R,
        compression: Compression,
    ) -> Result<(), VfsError> {
        let path = path.as_ref();
        let rel = RelPath::new(path)?;
        if rel.is_empty() {
            return Err(VfsError::InvalidPath(
                crate::path::PathError::EmptyComponent,
            ));
        }

        for entry in &self.entries {
            let other = entry.path.as_str();
            if other == path {
                return Err(VfsError::AlreadyExists);
            }

            if is_prefix(other, path) || is_prefix(path, other) {
                return Err(VfsError::Config(
                    "pack contains both a file and a directory at the same path".into(),
                ));
            }
        }

        if self.entries.len() == u32::MAX as usize {
            return Err(VfsError::Config("pack has too many entries".into()));
        }

        let offset = self.offset;
        let storage = match compression {
            Compression::Stored => {
                self.copy_stored(&mut reader, len)?;
                Storage::Stored { len }
            }
            Compression::Zstd => {
                if len == 0 {
                    return Err(VfsError::Config(
                        "an empty entry must use stored compression".into(),
                    ));
                }

                let stored = self.compress(&mut reader, len)?;
                Storage::Zstd { raw: len, stored }
            }
        };

        self.entries.push(Entry {
            path: PackString::new(path),
            offset,
            storage,
        });

        Ok(())
    }

    /// Writes the index, header, and trailer.
    pub fn finish(mut self) -> Result<W, VfsError> {
        self.entries
            .sort_by(|left, right| left.path.as_str().cmp(right.path.as_str()));

        if !self.block.is_empty() {
            self.block_checksums.push(hash_bytes(&self.block));
            self.block.clear();
        }

        let data_len = self.offset;
        self.pad_to(INDEX_ALIGNMENT)?;
        let index_offset = self.offset;

        let index = Index {
            entries: self.entries,
            block_checksums: self.block_checksums,
        };
        let index_bytes =
            encode_index(&index).map_err(|error| VfsError::Config(error.to_string()))?;
        let index_hash = hash_bytes(&index_bytes);
        let index_size = index_bytes.len() as u64;
        self.out.write_all(&index_bytes)?;
        self.offset += index_size;

        let header = Header {
            magic: MAGIC,
            format_version: FORMAT_VERSION,
            header_len: 0,
            pack_version: self.pack_version,
            entry_count: index.entries.len() as u32,
            data_len,
            index_offset,
            index_size,
            index_hash,
        };
        let header_len = encode_header(&header)
            .map_err(|error| VfsError::Config(error.to_string()))?
            .len();
        let header_len = u32::try_from(header_len)
            .map_err(|_| VfsError::Config("header is too large".into()))?;

        let header = Header {
            header_len,
            ..header
        };
        let header_bytes =
            encode_header(&header).map_err(|error| VfsError::Config(error.to_string()))?;
        if header_bytes.len() != header_len as usize {
            return Err(VfsError::Config("pack header length changed".into()));
        }
        self.out.write_all(&header_bytes)?;
        self.offset += header_len as u64;

        let trailer = Trailer {
            header_len,
            index_offset,
            index_size,
            format_version: FORMAT_VERSION,
            magic: TRAILER_MAGIC,
        };
        let trailer_bytes =
            encode_trailer(&trailer).map_err(|error| VfsError::Config(error.to_string()))?;
        if trailer_bytes.len() != TRAILER_LEN {
            return Err(VfsError::Config("pack trailer length changed".into()));
        }
        self.out.write_all(&trailer_bytes)?;
        self.offset += TRAILER_LEN as u64;

        self.out.flush()?;
        Ok(self.out)
    }

    fn copy_stored<R: Read>(&mut self, reader: &mut R, len: u64) -> Result<(), VfsError> {
        let mut buffer = vec![0; CHECKSUM_BLOCK as usize];
        let mut remaining = len;
        while remaining > 0 {
            let count =
                usize::try_from(remaining.min(CHECKSUM_BLOCK)).expect("a block fits in memory");
            reader.read_exact(&mut buffer[..count])?;
            self.write_data(&buffer[..count])?;
            remaining -= count as u64;
        }

        Ok(())
    }

    fn compress<R: Read>(&mut self, reader: &mut R, len: u64) -> Result<u64, VfsError> {
        let mut encoder = zstd::stream::write::Encoder::new(Vec::new(), self.zstd_level)?;
        let stored = std::io::copy(&mut reader.take(len), &mut encoder)?;
        if stored != len {
            return Err(VfsError::Io(std::io::Error::from(
                std::io::ErrorKind::UnexpectedEof,
            )));
        }

        let frame = encoder.finish()?;
        let stored = frame.len() as u64;
        self.write_data(&frame)?;
        Ok(stored)
    }

    fn write_data(&mut self, mut bytes: &[u8]) -> Result<(), VfsError> {
        while !bytes.is_empty() {
            let room = CHECKSUM_BLOCK as usize - self.block.len();
            let take = room.min(bytes.len());
            self.out.write_all(&bytes[..take])?;
            self.block.extend_from_slice(&bytes[..take]);
            self.offset += take as u64;
            bytes = &bytes[take..];

            if self.block.len() == CHECKSUM_BLOCK as usize {
                self.block_checksums.push(hash_bytes(&self.block));
                self.block.clear();
            }
        }

        Ok(())
    }

    fn pad_to(&mut self, alignment: u64) -> Result<(), VfsError> {
        let padding = (alignment - self.offset % alignment) % alignment;
        if padding > 0 {
            let zeros = [0_u8; 4096];
            let mut remaining = padding;
            while remaining > 0 {
                let count = remaining.min(zeros.len() as u64) as usize;
                self.out.write_all(&zeros[..count])?;
                remaining -= count as u64;
                self.offset += count as u64;
            }
        }

        Ok(())
    }
}

fn is_prefix(parent: &str, child: &str) -> bool {
    child
        .strip_prefix(parent)
        .is_some_and(|rest| rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::pack::format::{Storage, decode_header, decode_index, decode_trailer};

    fn write(entries: &[(&str, &[u8], Compression)]) -> Vec<u8> {
        let mut writer = PackWriter::new(Cursor::new(Vec::new()), 1, 3).unwrap();
        for (path, data, compression) in entries {
            writer
                .add_file(*path, data.len() as u64, *data, *compression)
                .unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn index_is_aligned_and_the_trailer_is_last() {
        let bytes = write(&[("a.txt", b"abc", Compression::Stored)]);

        assert_eq!(&bytes[bytes.len() - TRAILER_MAGIC.len()..], &TRAILER_MAGIC);
        let (trailer, consumed) =
            decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).expect("trailer reads");
        assert_eq!(consumed, TRAILER_LEN);
        assert_eq!(trailer.index_offset % INDEX_ALIGNMENT, 0);

        let header_offset = bytes.len() as u64 - TRAILER_LEN as u64 - trailer.header_len as u64;
        assert_eq!(trailer.index_offset + trailer.index_size, header_offset);
    }

    #[test]
    fn block_checksums_cover_the_data_region() {
        let data = vec![7_u8; 100_000];
        let bytes = write(&[("a.bin", &data, Compression::Stored)]);

        let (trailer, _) = decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).unwrap();
        let header_offset = bytes.len() as u64 - TRAILER_LEN as u64 - trailer.header_len as u64;
        let header = decode_header(&bytes[header_offset as usize..]).unwrap().0;
        assert_eq!(header.data_len, data.len() as u64);

        let index_start = trailer.index_offset as usize;
        let index = decode_index(
            &bytes[index_start..index_start + trailer.index_size as usize],
            &header,
        )
        .unwrap();
        assert_eq!(index.block_checksums.len(), 2);
        assert_eq!(
            index.block_checksums[0],
            hash_bytes(&bytes[..CHECKSUM_BLOCK as usize])
        );
        assert_eq!(
            index.block_checksums[1],
            hash_bytes(&bytes[CHECKSUM_BLOCK as usize..data.len()])
        );
    }

    #[test]
    fn stored_entries_sit_back_to_back() {
        let bytes = write(&[
            ("a.txt", b"abc", Compression::Stored),
            ("b.txt", b"de", Compression::Stored),
        ]);

        let (trailer, _) = decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).unwrap();
        let header_offset = bytes.len() as u64 - TRAILER_LEN as u64 - trailer.header_len as u64;
        let header = decode_header(&bytes[header_offset as usize..]).unwrap().0;
        let index_start = trailer.index_offset as usize;
        let index = decode_index(
            &bytes[index_start..index_start + trailer.index_size as usize],
            &header,
        )
        .unwrap();

        assert_eq!(
            index.entries[0].storage,
            Storage::Stored { len: 3 },
            "entries sort by path"
        );
        assert_eq!(index.entries[0].offset, 0);
        assert_eq!(index.entries[1].offset, 3);
        assert_eq!(&bytes[..5], b"abcde");
    }

    #[test]
    fn a_compression_level_outside_the_range_is_rejected() {
        let levels = zstd::compression_level_range();

        for level in [levels.start() - 1, levels.end() + 1] {
            assert!(matches!(
                PackWriter::new(Cursor::new(Vec::new()), 1, level),
                Err(VfsError::Config(_))
            ));
        }

        for level in [*levels.start(), *levels.end()] {
            assert!(PackWriter::new(Cursor::new(Vec::new()), 1, level).is_ok());
        }
    }

    #[test]
    fn a_compressed_entry_is_one_frame() {
        let data = b"compress me, compress me".to_vec();
        let bytes = write(&[("a.txt", &data, Compression::Zstd)]);

        let (trailer, _) = decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).unwrap();
        let header_offset = bytes.len() as u64 - TRAILER_LEN as u64 - trailer.header_len as u64;
        let header = decode_header(&bytes[header_offset as usize..]).unwrap().0;
        let index_start = trailer.index_offset as usize;
        let index = decode_index(
            &bytes[index_start..index_start + trailer.index_size as usize],
            &header,
        )
        .unwrap();

        let entry = &index.entries[0];
        let start = entry.offset as usize;
        let stored = &bytes[start..start + entry.storage.stored() as usize];
        assert_eq!(&stored[..4], &[0x28, 0xb5, 0x2f, 0xfd]);
        assert_eq!(zstd::bulk::decompress(stored, data.len()).unwrap(), data);
    }

    #[test]
    fn a_zero_content_version_is_rejected() {
        assert!(matches!(
            PackWriter::new(Cursor::new(Vec::new()), 0, 3),
            Err(VfsError::Config(_))
        ));
    }
}
