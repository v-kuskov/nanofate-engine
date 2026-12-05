//! The DCPK wire format.

use std::sync::Arc;

use speedy::{Context, LittleEndian, Readable, Reader, Writable, Writer};

use crate::{
    error::PackError,
    path::{MAX_PATH, RelPath},
};

/// The pack magic bytes.
pub const MAGIC: [u8; 8] = *b"DCPACK\0\0";
/// The current pack format version.
pub const FORMAT_VERSION: u16 = 2;
/// The header flag for packs that contain Zstd entries.
pub const HEADER_HAS_ZSTD: u32 = 1 << 0;
/// The header flag for packs that contain content hashes.
pub const HEADER_HAS_CONTENT_HASH: u32 = 1 << 1;
/// The entry flag mask for the compression method.
pub const ENTRY_METHOD_MASK: u32 = 0b11;
/// The stored compression method.
pub const METHOD_STORED: u8 = 0;
/// The Zstd compression method.
pub const METHOD_ZSTD: u8 = 1;
/// The chunk flag for the last chunk of an entry.
pub const CHUNK_LAST: u16 = 1 << 0;
/// The minimum raw size of a non-final Zstd chunk.
pub const MIN_ZSTD_CHUNK: u32 = 32 * 1024;
/// The default raw size of a Zstd chunk.
pub const DEFAULT_CHUNK_SIZE: u32 = 256 * 1024;
/// The default pack alignment.
pub const DEFAULT_ALIGNMENT: u32 = 4096;

/// The fixed header at the start of every pack.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
pub struct Header {
    /// The pack magic.
    pub magic: [u8; 8],
    /// The wire format version.
    pub format_version: u16,
    /// The serialized header length.
    pub header_len: u32,
    /// The content or build version.
    pub pack_version: u32,
    /// Header flags.
    pub flags: u32,
    /// The number of entries.
    pub entry_count: u32,
    /// The number of chunks.
    pub chunk_count: u32,
    /// The absolute index offset.
    pub index_offset: u64,
    /// The serialized index length.
    pub index_size: u64,
    /// The xxh3-64 hash of the index bytes.
    pub index_hash: u64,
}

/// A path string with a bounded length on decode.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct PackString(String);

impl PackString {
    pub(crate) fn new(path: impl Into<String>) -> Self {
        Self(path.into())
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::ops::Deref for PackString {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<C: Context> Writable<C> for PackString {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        let len = u32::try_from(self.0.len())
            .map_err(|_| C::Error::from(speedy::Error::custom("pack path is too long")))?;
        len.write_to(writer)?;
        writer.write_bytes(self.0.as_bytes())
    }
}

impl<'a, C: Context> Readable<'a, C> for PackString {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let len: u32 = Readable::read_from(reader)?;
        if len == 0 || len as usize > MAX_PATH {
            return Err(C::Error::from(speedy::Error::custom(
                "pack path length is out of range",
            )));
        }

        let mut bytes = vec![0; len as usize];
        reader.read_bytes(&mut bytes)?;
        let path = String::from_utf8(bytes)
            .map_err(|_| C::Error::from(speedy::Error::custom("pack path is not UTF-8")))?;
        Ok(Self(path))
    }
}

/// One file entry in the pack index.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
pub struct Entry {
    /// The relative path.
    pub path: PackString,
    /// Entry flags. Bits 0..1 hold the compression method.
    pub flags: u32,
    /// The first chunk index.
    pub first_chunk: u32,
    /// The number of chunks.
    pub chunk_count: u32,
    /// The uncompressed size.
    pub raw_size: u64,
    /// The optional xxh3-64 content hash.
    pub content_hash: u64,
}

impl Entry {
    /// Returns the compression method.
    pub fn method(&self) -> u8 {
        (self.flags & ENTRY_METHOD_MASK) as u8
    }
}

/// One data chunk in the pack.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
pub struct Chunk {
    /// The absolute offset in the pack.
    pub offset: u64,
    /// The number of bytes on disk.
    pub stored_size: u32,
    /// The number of uncompressed bytes.
    pub raw_size: u32,
    /// The xxh32 checksum of the stored bytes, or zero for stored entries.
    pub checksum: u32,
    /// The alignment exponent. Zero means one byte.
    pub alignment_log2: u8,
    /// Chunk flags.
    pub flags: u16,
}

/// The pack index.
#[derive(Debug, Clone, PartialEq, Eq, Writable)]
pub struct Index {
    /// Entries sorted by path.
    pub entries: Vec<Entry>,
    /// Chunks in pack order.
    pub chunks: Vec<Chunk>,
}

impl Index {
    /// Returns the entry for `path`, if it exists.
    pub fn entry(&self, path: &RelPath<'_>) -> Option<&Entry> {
        self.entries
            .binary_search_by(|entry| entry.path.as_str().cmp(path.as_str()))
            .ok()
            .map(|index| &self.entries[index])
    }
}

/// Decodes a header and returns the number of bytes it consumed.
pub fn decode_header(bytes: &[u8]) -> Result<(Header, usize), PackError> {
    let (header, consumed) = Header::read_with_length_from_buffer_with_ctx(LittleEndian {}, bytes);
    let header = header.map_err(|error| PackError::Decode(error.to_string()))?;
    Ok((header, consumed))
}

/// Encodes a header.
pub fn encode_header(header: &Header) -> Result<Vec<u8>, PackError> {
    header
        .write_to_vec_with_ctx(LittleEndian {})
        .map_err(|error| PackError::Decode(error.to_string()))
}

/// Encodes an index.
pub fn encode_index(index: &Index) -> Result<Vec<u8>, PackError> {
    index
        .write_to_vec_with_ctx(LittleEndian {})
        .map_err(|error| PackError::Decode(error.to_string()))
}

/// Decodes an index with the header counts as allocation limits.
pub fn decode_index(bytes: &[u8], header: &Header) -> Result<Index, PackError> {
    let mut offset = 0;
    let entry_count = take_u32(bytes, &mut offset)?;

    if entry_count != header.entry_count {
        return Err(PackError::BadHeader);
    }

    let entry_count = entry_count as usize;
    let minimum_entries = entry_count.checked_mul(33).ok_or(PackError::TooLarge)?;
    if minimum_entries > bytes.len() {
        return Err(PackError::TooLarge);
    }

    let mut entries = Vec::new();
    entries
        .try_reserve_exact(entry_count)
        .map_err(|_| PackError::TooLarge)?;
    for _ in 0..entry_count {
        let (entry, consumed) =
            Entry::read_with_length_from_buffer_with_ctx(LittleEndian {}, &bytes[offset..]);
        let entry = entry.map_err(|error| PackError::Decode(error.to_string()))?;
        RelPath::new(entry.path.as_str()).map_err(|_| PackError::InvalidPath)?;
        offset = offset
            .checked_add(consumed)
            .ok_or(PackError::IndexOutOfBounds)?;
        entries.push(entry);
    }

    let chunk_count = take_u32(bytes, &mut offset)?;
    if chunk_count != header.chunk_count {
        return Err(PackError::BadHeader);
    }

    let chunk_count = chunk_count as usize;
    let minimum_chunks = chunk_count.checked_mul(23).ok_or(PackError::TooLarge)?;
    if minimum_chunks > bytes.len() {
        return Err(PackError::TooLarge);
    }

    let mut chunks = Vec::new();
    chunks
        .try_reserve_exact(chunk_count)
        .map_err(|_| PackError::TooLarge)?;
    for _ in 0..chunk_count {
        let (chunk, consumed) =
            Chunk::read_with_length_from_buffer_with_ctx(LittleEndian {}, &bytes[offset..]);
        let chunk = chunk.map_err(|error| PackError::Decode(error.to_string()))?;
        offset = offset
            .checked_add(consumed)
            .ok_or(PackError::IndexOutOfBounds)?;
        chunks.push(chunk);
    }

    if offset != bytes.len() {
        return Err(PackError::IndexOutOfBounds);
    }

    Ok(Index { entries, chunks })
}

fn take_u32(bytes: &[u8], offset: &mut usize) -> Result<u32, PackError> {
    let end = offset.checked_add(4).ok_or(PackError::IndexOutOfBounds)?;
    let value = bytes.get(*offset..end).ok_or(PackError::IndexOutOfBounds)?;
    *offset = end;
    Ok(u32::from_le_bytes(
        value.try_into().map_err(|_| PackError::IndexOutOfBounds)?,
    ))
}

/// Validates a decoded header and index against the pack length.
pub fn validate(header: &Header, index: &Index, file_len: u64) -> Result<(), PackError> {
    if header.magic != MAGIC {
        return Err(PackError::BadMagic);
    }

    if header.format_version != FORMAT_VERSION {
        return Err(PackError::UnsupportedVersion(header.format_version));
    }

    if header.pack_version == 0 {
        return Err(PackError::BadHeader);
    }

    if header.flags & !(HEADER_HAS_ZSTD | HEADER_HAS_CONTENT_HASH) != 0 {
        return Err(PackError::BadHeader);
    }

    if header.entry_count as usize != index.entries.len()
        || header.chunk_count as usize != index.chunks.len()
    {
        return Err(PackError::BadHeader);
    }

    let index_end = header
        .index_offset
        .checked_add(header.index_size)
        .ok_or(PackError::IndexOutOfBounds)?;
    if index_end != file_len {
        return Err(PackError::IndexOutOfBounds);
    }

    if header.header_len as u64 > header.index_offset {
        return Err(PackError::IndexOutOfBounds);
    }

    let mut has_zstd = false;
    let mut has_content_hash = false;
    let mut previous_path: Option<&str> = None;

    for entry in &index.entries {
        if entry.path.is_empty() {
            return Err(PackError::InvalidPath);
        }

        if let Some(previous) = previous_path
            && previous >= entry.path.as_str()
        {
            return Err(PackError::UnsortedPaths);
        }
        previous_path = Some(entry.path.as_str());
        RelPath::new(entry.path.as_str()).map_err(|_| PackError::InvalidPath)?;

        let method = entry.method();
        if method > METHOD_ZSTD {
            return Err(PackError::UnsupportedMethod(method));
        }

        if entry.flags & !ENTRY_METHOD_MASK != 0 {
            return Err(PackError::BadHeader);
        }

        if method == METHOD_ZSTD {
            has_zstd = true;
        }

        if entry.content_hash != 0 {
            has_content_hash = true;
        }

        let first = entry.first_chunk as usize;
        let count = entry.chunk_count as usize;
        let end = first.checked_add(count).ok_or(PackError::InvalidChunk)?;
        let chunks = index
            .chunks
            .get(first..end)
            .ok_or(PackError::InvalidChunk)?;

        let mut raw_sum = 0_u64;
        for (index, chunk) in chunks.iter().enumerate() {
            let is_last = index + 1 == chunks.len();
            validate_chunk(chunk, is_last, header, method)?;
            raw_sum = raw_sum
                .checked_add(chunk.raw_size as u64)
                .ok_or(PackError::InvalidChunk)?;
        }

        if raw_sum != entry.raw_size {
            return Err(PackError::InvalidChunk);
        }

        match method {
            METHOD_STORED => {
                if entry.raw_size > u32::MAX as u64 {
                    return Err(PackError::InvalidChunk);
                }

                if entry.raw_size == 0 {
                    if !chunks.is_empty() {
                        return Err(PackError::InvalidChunk);
                    }
                } else {
                    let [chunk] = chunks else {
                        return Err(PackError::InvalidChunk);
                    };
                    if chunk.raw_size as u64 != entry.raw_size
                        || chunk.stored_size != chunk.raw_size
                        || chunk.checksum != 0
                    {
                        return Err(PackError::InvalidChunk);
                    }
                }
            }
            METHOD_ZSTD => {
                if chunks.is_empty() {
                    return Err(PackError::InvalidChunk);
                }

                for (index, chunk) in chunks.iter().enumerate() {
                    let is_last = index + 1 == chunks.len();
                    if !is_last && chunk.raw_size < MIN_ZSTD_CHUNK {
                        return Err(PackError::InvalidChunk);
                    }
                    if is_last && chunk.raw_size == 0 {
                        return Err(PackError::InvalidChunk);
                    }
                }
            }
            _ => unreachable!(),
        }
    }

    for pair in index.entries.windows(2) {
        if pair[1]
            .path
            .as_str()
            .strip_prefix(pair[0].path.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
        {
            return Err(PackError::InvalidPath);
        }
    }

    if has_zstd != (header.flags & HEADER_HAS_ZSTD != 0) {
        return Err(PackError::BadHeader);
    }

    if has_content_hash != (header.flags & HEADER_HAS_CONTENT_HASH != 0) {
        return Err(PackError::BadHeader);
    }

    let mut previous_end = header.header_len as u64;
    for chunk in &index.chunks {
        if chunk.offset < previous_end {
            return Err(PackError::InvalidChunk);
        }

        let end = chunk
            .offset
            .checked_add(chunk.stored_size as u64)
            .ok_or(PackError::InvalidChunk)?;
        if end > header.index_offset {
            return Err(PackError::InvalidChunk);
        }
        previous_end = end;
    }

    Ok(())
}

fn validate_chunk(
    chunk: &Chunk,
    is_last: bool,
    header: &Header,
    method: u8,
) -> Result<(), PackError> {
    if chunk.alignment_log2 > 30 {
        return Err(PackError::InvalidChunk);
    }

    let alignment = 1_u64 << chunk.alignment_log2;
    if !chunk.offset.is_multiple_of(alignment) {
        return Err(PackError::InvalidChunk);
    }

    if chunk.stored_size == 0 || chunk.raw_size == 0 {
        return Err(PackError::InvalidChunk);
    }

    if chunk.flags & !CHUNK_LAST != 0 {
        return Err(PackError::InvalidChunk);
    }

    if (chunk.flags & CHUNK_LAST != 0) != is_last {
        return Err(PackError::InvalidChunk);
    }

    if chunk.offset < header.header_len as u64 {
        return Err(PackError::InvalidChunk);
    }

    if method == METHOD_STORED && chunk.checksum != 0 {
        return Err(PackError::InvalidChunk);
    }

    Ok(())
}

/// Returns the xxh3-64 hash of `bytes`.
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    xxhash_rust::xxh3::xxh3_64(bytes)
}

/// Returns the xxh32 checksum of `bytes`.
pub fn checksum_bytes(bytes: &[u8]) -> u32 {
    xxhash_rust::xxh32::xxh32(bytes, 0)
}

/// Returns the pack name for errors.
pub(crate) fn pack_name(path: &std::path::Path) -> Arc<str> {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("pack")
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_round_trips_through_the_shared_wire_type() {
        let entry = Entry {
            path: PackString::new("a/b.txt"),
            flags: METHOD_ZSTD as u32,
            first_chunk: 3,
            chunk_count: 2,
            raw_size: 1234,
            content_hash: 5678,
        };
        let bytes = entry
            .write_to_vec_with_ctx(LittleEndian {})
            .expect("entry writes");
        let (decoded, consumed) =
            Entry::read_with_length_from_buffer_with_ctx(LittleEndian {}, &bytes);
        assert_eq!(consumed, bytes.len());
        assert_eq!(decoded.expect("entry reads"), entry);
    }

    #[test]
    fn entry_rejects_an_oversized_path_before_allocation() {
        let mut bytes = (MAX_PATH as u32 + 1)
            .write_to_vec_with_ctx(LittleEndian {})
            .expect("length writes");
        bytes.resize(bytes.len() + MAX_PATH + 1, b'a');
        assert!(
            Entry::read_with_length_from_buffer_with_ctx(LittleEndian {}, &bytes)
                .0
                .is_err()
        );
    }
}
