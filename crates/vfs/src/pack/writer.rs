//! DCPK pack writer.

use std::io::{Read, Write};

use crate::{
    error::VfsError,
    pack::format::{
        Chunk, DEFAULT_ALIGNMENT, DEFAULT_CHUNK_SIZE, Entry, FORMAT_VERSION, Header,
        INDEX_ALIGNMENT, Index, MAGIC, MAX_ALIGNMENT, MAX_ZSTD_CHUNK, MIN_ZSTD_CHUNK, PackString,
        Size, TRAILER_LEN, TRAILER_MAGIC, Trailer, checksum_bytes, encode_header, encode_index,
        encode_trailer, hash_bytes,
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

/// Pack writer options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackOptions {
    /// The raw size of one Zstd chunk. It must be between [`MIN_ZSTD_CHUNK`] and
    /// [`MAX_ZSTD_CHUNK`].
    pub chunk_size: u32,
    /// The alignment of every chunk. It must be a power of two no larger than
    /// [`MAX_ALIGNMENT`].
    pub alignment: u32,
    /// The Zstd compression level.
    pub zstd_level: i32,
    /// Whether to store an xxh3-64 content hash for each entry.
    pub content_hash: bool,
}

impl Default for PackOptions {
    fn default() -> Self {
        Self {
            chunk_size: DEFAULT_CHUNK_SIZE,
            alignment: DEFAULT_ALIGNMENT,
            zstd_level: 3,
            content_hash: true,
        }
    }
}

/// Writes a DCPK pack to an output.
#[derive(Debug)]
pub struct PackWriter<W> {
    out: W,
    options: PackOptions,
    pack_version: u32,
    offset: u64,
    entries: Vec<Entry>,
    chunks: Vec<Chunk>,
}

impl<W: Write> PackWriter<W> {
    /// Starts a pack.
    pub fn new(out: W, pack_version: u32, options: PackOptions) -> Result<Self, VfsError> {
        if pack_version == 0 {
            return Err(VfsError::Config("pack version must be at least 1".into()));
        }

        if options.chunk_size < MIN_ZSTD_CHUNK || options.chunk_size > MAX_ZSTD_CHUNK {
            return Err(VfsError::Config(format!(
                "chunk size must be between {MIN_ZSTD_CHUNK} and {MAX_ZSTD_CHUNK} bytes"
            )));
        }

        if options.alignment == 0
            || !options.alignment.is_power_of_two()
            || options.alignment > MAX_ALIGNMENT
        {
            return Err(VfsError::Config(format!(
                "pack alignment must be a power of two no larger than {MAX_ALIGNMENT}"
            )));
        }

        let levels = zstd::compression_level_range();
        if !levels.contains(&options.zstd_level) {
            return Err(VfsError::Config(format!(
                "zstd level must be between {} and {}",
                levels.start(),
                levels.end()
            )));
        }

        Ok(Self {
            out,
            options,
            pack_version,
            offset: 0,
            entries: Vec::new(),
            chunks: Vec::new(),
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

        if self.entries.iter().any(|entry| entry.path.as_str() == path) {
            return Err(VfsError::AlreadyExists);
        }

        if self.entries.iter().any(|entry| {
            is_prefix(entry.path.as_str(), path) || is_prefix(path, entry.path.as_str())
        }) {
            return Err(VfsError::Config(
                "pack contains both a file and a directory at the same path".into(),
            ));
        }

        if self.entries.len() == u32::MAX as usize || self.chunks.len() == u32::MAX as usize {
            return Err(VfsError::Config("pack has too many records".into()));
        }

        let first_chunk = self.chunks.len() as u32;
        let mut content_hash = xxhash_rust::xxh3::Xxh3::new();

        let stored_size = match compression {
            Compression::Stored => {
                if len > u32::MAX as u64 {
                    return Err(VfsError::Config(
                        "a stored entry cannot exceed u32::MAX bytes".into(),
                    ));
                }

                if len != 0 {
                    self.pad_to(self.options.alignment as u64)?;
                    let offset = self.offset;
                    let mut remaining = len;
                    let mut buffer = vec![0; 64 * 1024];
                    while remaining > 0 {
                        let count = usize::try_from(remaining.min(buffer.len() as u64))
                            .map_err(|_| VfsError::OutOfRange)?;
                        reader.read_exact(&mut buffer[..count])?;
                        self.out.write_all(&buffer[..count])?;
                        content_hash.update(&buffer[..count]);
                        self.offset += count as u64;
                        remaining -= count as u64;
                    }

                    self.chunks.push(Chunk {
                        offset,
                        stored_size: len as u32,
                        raw_size: len as u32,
                        checksum: None,
                        alignment: self.options.alignment,
                    });
                }

                len
            }
            Compression::Zstd => {
                if len == 0 {
                    return Err(VfsError::Config(
                        "an empty entry must use stored compression".into(),
                    ));
                }

                let mut remaining = len;
                let mut stored = 0_u64;
                let mut buffer = vec![0; self.options.chunk_size as usize];
                while remaining > 0 {
                    let count = usize::try_from(remaining.min(self.options.chunk_size as u64))
                        .map_err(|_| VfsError::OutOfRange)?;
                    reader.read_exact(&mut buffer[..count])?;
                    content_hash.update(&buffer[..count]);

                    let compressed =
                        zstd::bulk::compress(&buffer[..count], self.options.zstd_level)
                            .map_err(VfsError::Io)?;
                    self.pad_to(self.options.alignment as u64)?;
                    let offset = self.offset;
                    self.out.write_all(&compressed)?;
                    self.offset += compressed.len() as u64;
                    stored = stored
                        .checked_add(compressed.len() as u64)
                        .ok_or(VfsError::OutOfRange)?;
                    self.chunks.push(Chunk {
                        offset,
                        stored_size: u32::try_from(compressed.len()).map_err(|_| {
                            VfsError::Config("compressed chunk is too large".into())
                        })?,
                        raw_size: count as u32,
                        checksum: Some(checksum_bytes(&compressed)),
                        alignment: self.options.alignment,
                    });
                    remaining -= count as u64;
                }

                stored
            }
        };

        let size = match compression {
            Compression::Stored => Size::Unpacked(len),
            Compression::Zstd => Size::Zstd(len, stored_size),
        };
        let content_hash = if self.options.content_hash {
            Some(content_hash.digest())
        } else {
            None
        };

        self.entries.push(Entry {
            path: PackString::new(path),
            size,
            first_chunk,
            chunk_count: self.chunks.len() as u32 - first_chunk,
            content_hash,
        });

        Ok(())
    }

    /// Writes the index, header, and trailer.
    pub fn finish(mut self) -> Result<W, VfsError> {
        self.entries
            .sort_by(|left, right| left.path.as_str().cmp(right.path.as_str()));

        self.pad_to(INDEX_ALIGNMENT)?;
        let index_offset = self.offset;

        let index = Index {
            entries: self.entries,
            chunks: self.chunks,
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
            chunk_count: index.chunks.len() as u32,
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
    use crate::pack::format::decode_trailer;

    #[test]
    fn index_is_aligned_and_the_trailer_is_last() {
        let mut writer =
            PackWriter::new(Cursor::new(Vec::new()), 1, PackOptions::default()).unwrap();
        writer
            .add_file("a.txt", 3, Cursor::new(b"abc"), Compression::Stored)
            .unwrap();
        let bytes = writer.finish().unwrap().into_inner();

        assert_eq!(&bytes[bytes.len() - TRAILER_MAGIC.len()..], &TRAILER_MAGIC);
        let (trailer, consumed) =
            decode_trailer(&bytes[bytes.len() - TRAILER_LEN..]).expect("trailer reads");
        assert_eq!(consumed, TRAILER_LEN);
        assert_eq!(trailer.index_offset % INDEX_ALIGNMENT, 0);

        let header_offset = bytes.len() as u64 - TRAILER_LEN as u64 - trailer.header_len as u64;
        assert_eq!(trailer.index_offset + trailer.index_size, header_offset);
    }

    #[test]
    fn a_compression_level_outside_the_range_is_rejected() {
        let levels = zstd::compression_level_range();

        for level in [levels.start() - 1, levels.end() + 1] {
            let options = PackOptions {
                zstd_level: level,
                ..PackOptions::default()
            };
            assert!(matches!(
                PackWriter::new(Cursor::new(Vec::new()), 1, options),
                Err(VfsError::Config(_))
            ));
        }

        for level in [*levels.start(), *levels.end()] {
            let options = PackOptions {
                zstd_level: level,
                ..PackOptions::default()
            };
            assert!(PackWriter::new(Cursor::new(Vec::new()), 1, options).is_ok());
        }
    }
}
