//! DCPK pack writer.

use std::io::{Read, Seek, SeekFrom, Write};

use crate::{
    error::VfsError,
    pack::format::{
        CHUNK_LAST, DEFAULT_ALIGNMENT, DEFAULT_CHUNK_SIZE, ENTRY_METHOD_MASK, FORMAT_VERSION,
        HEADER_HAS_CONTENT_HASH, HEADER_HAS_ZSTD, Header, Index, MAGIC, METHOD_STORED, METHOD_ZSTD,
        MIN_ZSTD_CHUNK, checksum_bytes, encode_header, encode_index, hash_bytes,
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
    /// The raw size of one Zstd chunk.
    pub chunk_size: u32,
    /// The alignment of every chunk.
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

/// Writes a DCPK pack to a seekable output.
#[derive(Debug)]
pub struct PackWriter<W> {
    out: W,
    options: PackOptions,
    pack_version: u32,
    header_len: u32,
    offset: u64,
    entries: Vec<super::format::Entry>,
    chunks: Vec<super::format::Chunk>,
    flags: u32,
}

impl<W: Write + Seek> PackWriter<W> {
    /// Starts a pack with a placeholder header.
    pub fn new(mut out: W, pack_version: u32, options: PackOptions) -> Result<Self, VfsError> {
        if pack_version == 0 {
            return Err(VfsError::Config("pack version must be at least 1".into()));
        }

        if options.chunk_size < MIN_ZSTD_CHUNK {
            return Err(VfsError::Config(format!(
                "chunk size must be at least {MIN_ZSTD_CHUNK} bytes"
            )));
        }

        if options.alignment == 0 || !options.alignment.is_power_of_two() {
            return Err(VfsError::Config(
                "pack alignment must be a nonzero power of two".into(),
            ));
        }

        let header = Header {
            magic: MAGIC,
            format_version: FORMAT_VERSION,
            header_len: 0,
            pack_version,
            flags: 0,
            entry_count: 0,
            chunk_count: 0,
            index_offset: 0,
            index_size: 0,
            index_hash: 0,
        };
        let bytes = encode_header(&header).map_err(|error| VfsError::Config(error.to_string()))?;
        let header_len = u32::try_from(bytes.len())
            .map_err(|_| VfsError::Config("pack header is too large".into()))?;
        out.write_all(&bytes)?;
        let offset = out.stream_position()?;

        Ok(Self {
            out,
            options,
            pack_version,
            header_len,
            offset,
            entries: Vec::new(),
            chunks: Vec::new(),
            flags: 0,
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

        match compression {
            Compression::Stored => {
                if len > u32::MAX as u64 {
                    return Err(VfsError::Config(
                        "a stored entry cannot exceed u32::MAX bytes".into(),
                    ));
                }

                if len != 0 {
                    self.pad_to_alignment()?;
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

                    self.chunks.push(super::format::Chunk {
                        offset,
                        stored_size: len as u32,
                        raw_size: len as u32,
                        checksum: 0,
                        alignment_log2: self.alignment_log2(),
                        flags: CHUNK_LAST,
                    });
                }
            }
            Compression::Zstd => {
                if len == 0 {
                    return Err(VfsError::Config(
                        "an empty entry must use stored compression".into(),
                    ));
                }

                let mut remaining = len;
                let mut buffer = vec![0; self.options.chunk_size as usize];
                while remaining > 0 {
                    let count = usize::try_from(remaining.min(self.options.chunk_size as u64))
                        .map_err(|_| VfsError::OutOfRange)?;
                    reader.read_exact(&mut buffer[..count])?;
                    content_hash.update(&buffer[..count]);

                    let compressed =
                        zstd::bulk::compress(&buffer[..count], self.options.zstd_level)
                            .map_err(VfsError::Io)?;
                    self.pad_to_alignment()?;
                    let offset = self.offset;
                    self.out.write_all(&compressed)?;
                    self.offset += compressed.len() as u64;
                    let is_last = remaining == count as u64;
                    self.chunks.push(super::format::Chunk {
                        offset,
                        stored_size: u32::try_from(compressed.len()).map_err(|_| {
                            VfsError::Config("compressed chunk is too large".into())
                        })?,
                        raw_size: count as u32,
                        checksum: checksum_bytes(&compressed),
                        alignment_log2: self.alignment_log2(),
                        flags: if is_last { CHUNK_LAST } else { 0 },
                    });
                    remaining -= count as u64;
                }

                self.flags |= HEADER_HAS_ZSTD;
            }
        }

        let method = match compression {
            Compression::Stored => METHOD_STORED,
            Compression::Zstd => METHOD_ZSTD,
        };
        let content_hash = if self.options.content_hash {
            let hash = content_hash.digest();
            if hash != 0 {
                self.flags |= HEADER_HAS_CONTENT_HASH;
            }
            hash
        } else {
            0
        };

        self.entries.push(super::format::Entry {
            path: super::format::PackString::new(path),
            flags: u32::from(method) & ENTRY_METHOD_MASK,
            first_chunk,
            chunk_count: self.chunks.len() as u32 - first_chunk,
            raw_size: len,
            content_hash,
        });

        Ok(())
    }

    /// Writes the index and the final header.
    pub fn finish(mut self) -> Result<W, VfsError> {
        self.entries
            .sort_by(|left, right| left.path.as_str().cmp(right.path.as_str()));

        let index = Index {
            entries: self.entries,
            chunks: self.chunks,
        };
        let index_bytes =
            encode_index(&index).map_err(|error| VfsError::Config(error.to_string()))?;
        let index_hash = hash_bytes(&index_bytes);
        let index_offset = self.offset;
        let index_size = index_bytes.len() as u64;
        self.out.write_all(&index_bytes)?;
        self.offset += index_size;

        let header = Header {
            magic: MAGIC,
            format_version: FORMAT_VERSION,
            header_len: self.header_len,
            pack_version: self.pack_version,
            flags: self.flags,
            entry_count: index.entries.len() as u32,
            chunk_count: index.chunks.len() as u32,
            index_offset,
            index_size,
            index_hash,
        };
        let header_bytes =
            encode_header(&header).map_err(|error| VfsError::Config(error.to_string()))?;
        if header_bytes.len() != self.header_len as usize {
            return Err(VfsError::Config("pack header length changed".into()));
        }

        self.out.seek(SeekFrom::Start(0))?;
        self.out.write_all(&header_bytes)?;
        self.out.flush()?;
        Ok(self.out)
    }

    fn pad_to_alignment(&mut self) -> Result<(), VfsError> {
        let alignment = self.options.alignment as u64;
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

    fn alignment_log2(&self) -> u8 {
        self.options.alignment.trailing_zeros() as u8
    }
}

fn is_prefix(parent: &str, child: &str) -> bool {
    child
        .strip_prefix(parent)
        .is_some_and(|rest| rest.starts_with('/'))
}
