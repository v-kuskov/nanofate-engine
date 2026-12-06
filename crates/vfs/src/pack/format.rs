//! The DCPK wire format.

use std::sync::Arc;

use speedy::{Context, LittleEndian, Readable, Reader, Writable, Writer};

use crate::{
    error::PackError,
    path::{MAX_PATH, RelPath, ancestors},
};

/// The pack magic bytes.
pub const MAGIC: [u8; 8] = *b"DCPACK\0\0";
/// The current pack format version.
pub const FORMAT_VERSION: u16 = 5;
/// The alignment of the index start.
pub const INDEX_ALIGNMENT: u64 = 4096;
/// The fixed trailer length.
pub const TRAILER_LEN: usize = 30;
/// The trailer magic bytes.
pub const TRAILER_MAGIC: [u8; 8] = *b"DCPKEND\0";
/// The number of data bytes that one checksum covers.
pub const CHECKSUM_BLOCK: u64 = 64 * 1024;

const MIN_ENTRY_BYTES: usize = 22;

/// How one entry stores its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Readable, Writable)]
#[speedy(tag_type = u8)]
pub enum Storage {
    /// The entry is stored without compression.
    Stored {
        /// The number of bytes, which is also the file length.
        len: u64,
    },
    /// The entry is one Zstd frame.
    Zstd {
        /// The uncompressed length.
        raw: u64,
        /// The number of bytes on disk.
        stored: u64,
    },
}

impl Storage {
    /// Returns the uncompressed length.
    pub fn raw(self) -> u64 {
        match self {
            Self::Stored { len } => len,
            Self::Zstd { raw, .. } => raw,
        }
    }

    /// Returns the number of bytes on disk.
    pub fn stored(self) -> u64 {
        match self {
            Self::Stored { len } => len,
            Self::Zstd { stored, .. } => stored,
        }
    }
}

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
    /// The number of entries.
    pub entry_count: u32,
    /// The length of the data region.
    pub data_len: u64,
    /// The absolute index offset.
    pub index_offset: u64,
    /// The serialized index length.
    pub index_size: u64,
    /// The xxh3-64 hash of the index bytes.
    pub index_hash: u64,
}

/// The fixed trailer at the end of every pack.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
pub struct Trailer {
    /// The serialized header length.
    pub header_len: u32,
    /// The absolute index offset.
    pub index_offset: u64,
    /// The serialized index length.
    pub index_size: u64,
    /// The wire format version.
    pub format_version: u16,
    /// The trailer magic.
    pub magic: [u8; 8],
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
    /// The absolute offset of the stored bytes.
    pub offset: u64,
    /// How the entry stores its bytes.
    pub storage: Storage,
}

/// The pack index.
#[derive(Debug, Clone, PartialEq, Eq, Writable)]
pub struct Index {
    /// Entries sorted by path.
    pub entries: Vec<Entry>,
    /// The xxh3-64 checksum of each block of the data region.
    pub block_checksums: Vec<u64>,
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

/// Decodes a trailer and returns the number of bytes it consumed.
pub fn decode_trailer(bytes: &[u8]) -> Result<(Trailer, usize), PackError> {
    let (trailer, consumed) =
        Trailer::read_with_length_from_buffer_with_ctx(LittleEndian {}, bytes);
    let trailer = trailer.map_err(|error| PackError::Decode(error.to_string()))?;
    Ok((trailer, consumed))
}

/// Encodes a trailer.
pub fn encode_trailer(trailer: &Trailer) -> Result<Vec<u8>, PackError> {
    trailer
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
    let minimum_entries = entry_count
        .checked_mul(MIN_ENTRY_BYTES)
        .ok_or(PackError::TooLarge)?;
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

    let block_count = block_count(header.data_len);
    let declared_blocks = take_u32(bytes, &mut offset)? as usize;
    if declared_blocks != block_count {
        return Err(PackError::BadHeader);
    }

    let minimum_blocks = block_count.checked_mul(8).ok_or(PackError::TooLarge)?;
    if minimum_blocks > bytes.len().saturating_sub(offset) {
        return Err(PackError::TooLarge);
    }

    let mut block_checksums = Vec::new();
    block_checksums
        .try_reserve_exact(block_count)
        .map_err(|_| PackError::TooLarge)?;
    for _ in 0..block_count {
        block_checksums.push(take_u64(bytes, &mut offset)?);
    }

    if offset != bytes.len() {
        return Err(PackError::IndexOutOfBounds);
    }

    Ok(Index {
        entries,
        block_checksums,
    })
}

/// Returns the number of checksum blocks that cover `data_len` bytes.
pub fn block_count(data_len: u64) -> usize {
    data_len.div_ceil(CHECKSUM_BLOCK) as usize
}

fn take_u32(bytes: &[u8], offset: &mut usize) -> Result<u32, PackError> {
    let end = offset.checked_add(4).ok_or(PackError::IndexOutOfBounds)?;
    let value = bytes.get(*offset..end).ok_or(PackError::IndexOutOfBounds)?;
    *offset = end;
    Ok(u32::from_le_bytes(
        value.try_into().map_err(|_| PackError::IndexOutOfBounds)?,
    ))
}

fn take_u64(bytes: &[u8], offset: &mut usize) -> Result<u64, PackError> {
    let end = offset.checked_add(8).ok_or(PackError::IndexOutOfBounds)?;
    let value = bytes.get(*offset..end).ok_or(PackError::IndexOutOfBounds)?;
    *offset = end;
    Ok(u64::from_le_bytes(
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

    if header.pack_version == 0 || header.header_len == 0 {
        return Err(PackError::BadHeader);
    }

    if header.entry_count as usize != index.entries.len() {
        return Err(PackError::BadHeader);
    }

    if index.block_checksums.len() != block_count(header.data_len) {
        return Err(PackError::BadHeader);
    }

    if !header.index_offset.is_multiple_of(INDEX_ALIGNMENT) || header.data_len > header.index_offset
    {
        return Err(PackError::IndexOutOfBounds);
    }

    let index_end = header
        .index_offset
        .checked_add(header.index_size)
        .ok_or(PackError::IndexOutOfBounds)?;
    let trailer_start = index_end
        .checked_add(header.header_len as u64)
        .ok_or(PackError::IndexOutOfBounds)?;
    let file_end = trailer_start
        .checked_add(TRAILER_LEN as u64)
        .ok_or(PackError::IndexOutOfBounds)?;
    if file_end != file_len {
        return Err(PackError::IndexOutOfBounds);
    }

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

        if let Storage::Zstd { raw, stored } = entry.storage
            && (raw == 0 || stored == 0)
        {
            return Err(PackError::BadHeader);
        }

        let end = entry
            .offset
            .checked_add(entry.storage.stored())
            .ok_or(PackError::IndexOutOfBounds)?;
        if end > header.data_len {
            return Err(PackError::IndexOutOfBounds);
        }
    }

    for entry in &index.entries {
        let nested = ancestors(entry.path.as_str()).any(|ancestor| {
            index
                .entries
                .binary_search_by(|other| other.path.as_str().cmp(ancestor))
                .is_ok()
        });
        if nested {
            return Err(PackError::InvalidPath);
        }
    }

    Ok(())
}

/// Returns the xxh3-64 hash of `bytes`.
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    xxhash_rust::xxh3::xxh3_64(bytes)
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

    fn entry(path: &str, offset: u64, len: u64) -> Entry {
        Entry {
            path: PackString::new(path),
            offset,
            storage: Storage::Stored { len },
        }
    }

    fn valid_pack() -> (Header, Index) {
        let index = Index {
            entries: vec![entry("a", 0, 3)],
            block_checksums: vec![0],
        };
        let index_size = encode_index(&index).unwrap().len() as u64;
        let header = Header {
            magic: MAGIC,
            format_version: FORMAT_VERSION,
            header_len: 50,
            pack_version: 1,
            entry_count: 1,
            data_len: 3,
            index_offset: INDEX_ALIGNMENT,
            index_size,
            index_hash: 0,
        };
        (header, index)
    }

    fn file_len(header: &Header) -> u64 {
        header.index_offset + header.index_size + header.header_len as u64 + TRAILER_LEN as u64
    }

    #[test]
    fn validate_accepts_a_valid_pack() {
        let (header, index) = valid_pack();
        assert_eq!(validate(&header, &index, file_len(&header)), Ok(()));

        let empty = Index {
            entries: Vec::new(),
            block_checksums: Vec::new(),
        };
        let mut header = valid_pack().0;
        header.entry_count = 0;
        header.data_len = 0;
        header.index_size = encode_index(&empty).unwrap().len() as u64;
        assert_eq!(validate(&header, &empty, file_len(&header)), Ok(()));
    }

    #[test]
    fn header_and_index_round_trip() {
        let (header, index) = valid_pack();

        let bytes = encode_header(&header).unwrap();
        let (decoded, consumed) = decode_header(&bytes).unwrap();
        assert_eq!(decoded, header);
        assert_eq!(consumed, bytes.len());

        let bytes = encode_index(&index).unwrap();
        let decoded = decode_index(&bytes, &header).unwrap();
        assert_eq!(decoded, index);
    }

    #[test]
    fn storage_round_trips_both_variants() {
        for storage in [
            Storage::Stored { len: 7 },
            Storage::Zstd { raw: 7, stored: 3 },
        ] {
            let bytes = storage.write_to_vec_with_ctx(LittleEndian {}).unwrap();
            let (decoded, consumed) =
                Storage::read_with_length_from_buffer_with_ctx(LittleEndian {}, &bytes);
            assert_eq!(decoded.unwrap(), storage);
            assert_eq!(consumed, bytes.len());
            assert_eq!(storage.raw(), 7);
        }
    }

    #[test]
    fn decoders_reject_truncated_bytes() {
        assert!(decode_header(&[]).is_err());
        assert!(decode_trailer(&[]).is_err());
        assert!(decode_trailer(&[0; TRAILER_LEN - 1]).is_err());
    }

    #[test]
    fn index_entry_finds_exact_paths() {
        let (_, mut index) = valid_pack();
        index.entries.push(entry("b", 0, 0));
        index.entries.push(entry("c", 0, 0));

        assert_eq!(
            index
                .entry(&RelPath::new("a").unwrap())
                .unwrap()
                .path
                .as_str(),
            "a"
        );
        assert_eq!(
            index
                .entry(&RelPath::new("c").unwrap())
                .unwrap()
                .path
                .as_str(),
            "c"
        );
        assert!(index.entry(&RelPath::new("d").unwrap()).is_none());
    }

    #[test]
    fn decode_index_rejects_mismatched_or_truncated_bytes() {
        let (header, index) = valid_pack();
        let bytes = encode_index(&index).unwrap();

        let mut bad = header.clone();
        bad.entry_count = 2;
        assert_eq!(decode_index(&bytes, &bad), Err(PackError::BadHeader));

        assert!(decode_index(&bytes[..bytes.len() - 1], &header).is_err());
    }

    #[test]
    fn validate_rejects_bad_header_fields() {
        let (header, index) = valid_pack();

        let mut bad = header.clone();
        bad.magic[0] ^= 0xff;
        assert_eq!(
            validate(&bad, &index, file_len(&bad)),
            Err(PackError::BadMagic)
        );

        let mut bad = header.clone();
        bad.format_version = 99;
        assert_eq!(
            validate(&bad, &index, file_len(&bad)),
            Err(PackError::UnsupportedVersion(99))
        );

        let mutations: [fn(&mut Header); 5] = [
            |header| header.pack_version = 0,
            |header| header.header_len = 0,
            |header| header.entry_count = 2,
            |header| header.index_offset = 1,
            |header| header.data_len = INDEX_ALIGNMENT + 1,
        ];
        for mutate in mutations {
            let mut bad = header.clone();
            mutate(&mut bad);
            assert!(validate(&bad, &index, file_len(&bad)).is_err());
        }

        assert!(validate(&header, &index, file_len(&header) + 1).is_err());
    }

    #[test]
    fn validate_rejects_bad_entries() {
        let (header, mut index) = valid_pack();
        index.entries[0].path = PackString::new("A");
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::InvalidPath)
        );

        let (header, mut index) = valid_pack();
        index.entries[0].storage = Storage::Zstd { raw: 0, stored: 3 };
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::BadHeader)
        );

        let (header, mut index) = valid_pack();
        index.entries[0].storage = Storage::Zstd { raw: 3, stored: 0 };
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::BadHeader)
        );

        let (header, mut index) = valid_pack();
        index.entries[0].offset = 1;
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::IndexOutOfBounds)
        );

        let (header, mut index) = valid_pack();
        index.entries[0].storage = Storage::Stored { len: u64::MAX };
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::IndexOutOfBounds)
        );
    }

    #[test]
    fn validate_rejects_a_wrong_block_count() {
        let (header, mut index) = valid_pack();
        index.block_checksums.push(0);
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::BadHeader)
        );

        let (mut header, mut index) = valid_pack();
        index.block_checksums.clear();
        header.data_len = CHECKSUM_BLOCK + 1;
        header.index_size = encode_index(&index).unwrap().len() as u64;
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::BadHeader)
        );
    }

    #[test]
    fn validate_rejects_unsorted_or_nested_paths() {
        let mut index = Index {
            entries: vec![entry("b", 0, 0), entry("a", 0, 0)],
            block_checksums: Vec::new(),
        };
        let mut header = valid_pack().0;
        header.entry_count = 2;
        header.data_len = 0;
        header.index_size = encode_index(&index).unwrap().len() as u64;
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::UnsortedPaths)
        );

        index.entries[0].path = PackString::new("a");
        index.entries[1].path = PackString::new("a/b");
        header.index_size = encode_index(&index).unwrap().len() as u64;
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::InvalidPath)
        );

        index.entries[0].path = PackString::new("a");
        index.entries[1].path = PackString::new("a.b");
        index.entries.push(entry("a/b", 0, 0));
        header.entry_count = 3;
        header.index_size = encode_index(&index).unwrap().len() as u64;
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::InvalidPath)
        );

        index.entries[0].path = PackString::new("a");
        index.entries[1].path = PackString::new("a/b/c");
        index.entries.pop();
        header.entry_count = 2;
        header.index_size = encode_index(&index).unwrap().len() as u64;
        assert_eq!(
            validate(&header, &index, file_len(&header)),
            Err(PackError::InvalidPath)
        );
    }

    #[test]
    fn decode_index_rejects_an_invalid_path() {
        let (header, mut index) = valid_pack();
        index.entries[0].path = PackString::new("A");
        let bytes = encode_index(&index).unwrap();
        assert_eq!(decode_index(&bytes, &header), Err(PackError::InvalidPath));
    }

    #[test]
    fn decode_index_rejects_a_count_that_cannot_fit() {
        let (mut header, _) = valid_pack();
        header.entry_count = 1_000_000;
        let bytes = 1_000_000_u32
            .write_to_vec_with_ctx(LittleEndian {})
            .expect("count writes");
        assert_eq!(decode_index(&bytes, &header), Err(PackError::TooLarge));
    }

    #[test]
    fn decode_index_rejects_a_block_count_that_cannot_fit() {
        let (mut header, index) = valid_pack();
        let mut bytes = encode_index(&index).unwrap();
        bytes.truncate(4);
        header.data_len = CHECKSUM_BLOCK * 1_000_000;
        assert_eq!(decode_index(&bytes, &header), Err(PackError::TooLarge));
    }

    #[test]
    fn trailer_is_fixed_length_and_ends_with_magic() {
        let trailer = Trailer {
            header_len: 50,
            index_offset: 4096,
            index_size: 100,
            format_version: FORMAT_VERSION,
            magic: TRAILER_MAGIC,
        };
        let bytes = encode_trailer(&trailer).expect("trailer writes");
        assert_eq!(bytes.len(), TRAILER_LEN);
        assert_eq!(&bytes[bytes.len() - TRAILER_MAGIC.len()..], &TRAILER_MAGIC);

        let (decoded, consumed) = decode_trailer(&bytes).expect("trailer reads");
        assert_eq!(consumed, TRAILER_LEN);
        assert_eq!(decoded, trailer);
    }

    #[test]
    fn block_count_rounds_up() {
        assert_eq!(block_count(0), 0);
        assert_eq!(block_count(1), 1);
        assert_eq!(block_count(CHECKSUM_BLOCK), 1);
        assert_eq!(block_count(CHECKSUM_BLOCK + 1), 2);
    }

    #[test]
    fn pack_string_rejects_non_utf8_bytes() {
        let mut bytes = 2_u32
            .write_to_vec_with_ctx(LittleEndian {})
            .expect("length writes");
        bytes.extend_from_slice(&[0xff, 0xfe]);
        assert!(
            PackString::read_with_length_from_buffer_with_ctx(LittleEndian {}, &bytes)
                .0
                .is_err()
        );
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

    #[test]
    fn entry_rejects_an_empty_path() {
        let bytes = 0_u32
            .write_to_vec_with_ctx(LittleEndian {})
            .expect("length writes");
        assert!(
            Entry::read_with_length_from_buffer_with_ctx(LittleEndian {}, &bytes)
                .0
                .is_err()
        );
    }
}
