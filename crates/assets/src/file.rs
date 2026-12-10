//! The asset file: its payloads, the two tables that locate and name them, and
//! its trailer.
//!
//! A file holds one payload per entry, starting at the first byte of the file,
//! and every payload starts on a boundary of [`ALIGNMENT`] bytes. The payload
//! table follows the payloads on such a boundary, the name table follows the
//! payload table, and the fixed trailer ends the file.
//!
//! The Root Asset comes first and the members ascend by the [`AssetId`] that
//! produced them, so the layout of a file follows from its set of requests and
//! not from the order that they arrive in. The name table holds only the entries
//! that a name reaches, ascending by name, and no name appears inside a payload.
//! The file holds no timestamp, so the same requests written twice give the same
//! bytes.

use std::error::Error;
use std::fmt;
use std::io;

use uuid::Uuid;

use crate::identity::ID_LEN;
use crate::{Asset, AssetId, Compression};

/// Extension of every asset file, without the dot.
pub const EXTENSION: &str = "asset";

/// Boundary that every payload and the table start on.
const ALIGNMENT: usize = 4096;

/// First eight bytes of the trailer.
const MAGIC: [u8; 8] = *b"DCASSET\0";

/// Layout version of the file that this crate writes and reads.
const FORMAT_VERSION: u32 = 5;

/// Bytes of the trailer: magic, format version, payload table offset, payload
/// table size, entry count, name table offset, name table size, and name count.
const TRAILER_LEN: usize = 52;

/// Bytes of an entry before its storage: Asset Type Id, type version, payload
/// offset, and Asset Id.
const ENTRY_HEAD_LEN: usize = 16 + 4 + 8 + ID_LEN;

/// Writes the asset file whose Root Asset is `root` and whose members are the
/// pairs of `members`.
///
/// The writer owns the order of the payload table: the Root Asset comes first and
/// the members follow in ascending order of the [`AssetId`] that produced them,
/// so the order in which the pairs are handed over does not reach the bytes. It
/// owns the order of the name table too: the names of the parts ascend, so the
/// order of the parts does not reach that table either.
///
/// # Panics
///
/// Panics when two parts carry one Asset Id, which is a caller that holds one
/// request twice, and when two parts carry one name, which is a caller that
/// gives one name two entries.
pub fn write_asset_file(root_id: AssetId, root: &Part, members: &[(AssetId, Part)]) -> Vec<u8> {
    let mut order: Vec<(AssetId, &Part)> = members.iter().map(|(id, part)| (*id, part)).collect();
    order.sort_by_key(|(id, _)| *id);
    for pair in order.windows(2) {
        assert!(pair[0].0 < pair[1].0, "a file holds one entry per asset id");
    }
    assert!(
        order.first().is_none_or(|(id, _)| *id != root_id),
        "a file holds one entry per asset id"
    );

    let mut parts: Vec<(AssetId, &Part)> = Vec::with_capacity(order.len() + 1);
    parts.push((root_id, root));
    parts.extend(order);

    let mut names: Vec<(&str, AssetId)> = parts
        .iter()
        .filter_map(|(id, part)| part.name.as_deref().map(|name| (name, *id)))
        .collect();
    names.sort_by(|left, right| left.0.cmp(right.0));
    for pair in names.windows(2) {
        assert!(pair[0].0 < pair[1].0, "a file holds one entry per name");
    }

    let mut bytes = Vec::new();
    let mut entries = Vec::with_capacity(parts.len());
    for (id, part) in &parts {
        entries.push(place(&mut bytes, part, *id));
    }

    let table_offset = bytes.len() as u64;
    for entry in &entries {
        entry.write(&mut bytes);
    }
    let table_size = bytes.len() as u64 - table_offset;

    let names_offset = bytes.len() as u64;
    for (name, id) in &names {
        let len = u32::try_from(name.len()).expect("a name fits the name table");
        bytes.extend_from_slice(&len.to_le_bytes());
        bytes.extend_from_slice(name.as_bytes());
        bytes.extend_from_slice(&id.to_le_bytes());
    }
    let names_size = bytes.len() as u64 - names_offset;

    bytes.extend_from_slice(&MAGIC);
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(&table_offset.to_le_bytes());
    bytes.extend_from_slice(&table_size.to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&names_offset.to_le_bytes());
    bytes.extend_from_slice(&names_size.to_le_bytes());
    bytes.extend_from_slice(&(names.len() as u32).to_le_bytes());

    bytes
}

/// Writes the payload of `part` at the end of `bytes` and gives the row that
/// locates it, with `id` as the request that produced it.
fn place(bytes: &mut Vec<u8>, part: &Part, id: AssetId) -> Entry {
    let offset = bytes.len() as u64;
    bytes.extend_from_slice(&part.bytes);
    let entry = Entry {
        id,
        asset_type: part.asset_type,
        type_version: part.type_version,
        offset,
        storage: part.storage,
    };
    pad(bytes);
    entry
}

fn pad(bytes: &mut Vec<u8>) {
    let len = bytes.len().next_multiple_of(ALIGNMENT);
    bytes.resize(len, 0);
}

/// One payload of an asset file, with the type that it holds and the name that
/// reaches it.
///
/// A name is not part of the payload: the writer stores it in the name table, so
/// the bytes of the payload hold the asset alone.
pub struct Part {
    asset_type: Uuid,
    type_version: u32,
    storage: Storage,
    name: Option<String>,
    bytes: Vec<u8>,
}

impl fmt::Debug for Part {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Part")
            .field("asset_type", &self.asset_type)
            .field("type_version", &self.type_version)
            .field("storage", &self.storage)
            .field("name", &self.name)
            .field("payload_len", &self.bytes.len())
            .finish()
    }
}

impl Part {
    /// Serializes `asset` into a payload that the file stores the way the type
    /// of the asset chooses.
    ///
    /// # Panics
    ///
    /// Panics when `asset` does not serialize into memory, or when the
    /// compression level of its type is not one that zstd accepts.
    pub fn new<A: Asset>(asset: &A) -> Self {
        Self::pack(asset, None)
    }

    /// Serializes `asset` into a payload that the name table reaches by `name`.
    ///
    /// # Panics
    ///
    /// Panics when `asset` does not serialize into memory, or when the
    /// compression level of its type is not one that zstd accepts.
    pub fn named<A: Asset>(name: &str, asset: &A) -> Self {
        Self::pack(asset, Some(String::from(name)))
    }

    /// Gives `self` the name that the name table reaches it by.
    ///
    /// A caller that packs a payload before it knows the name of the payload,
    /// such as a cook that names a Root Asset from its config, names the part
    /// here.
    #[must_use]
    pub fn with_name(mut self, name: &str) -> Self {
        self.name = Some(String::from(name));
        self
    }

    /// Returns the name that the name table reaches this part by, or `None`
    /// when no name reaches it.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Serializes `asset` into a payload, with `name` as the name that reaches
    /// it.
    fn pack<A: Asset>(asset: &A, name: Option<String>) -> Self {
        let payload = asset
            .write_to_vec()
            .expect("an asset serializes into memory");
        let (storage, bytes) = match A::COMPRESSION {
            Compression::Stored => {
                let size = payload.len() as u64;
                (Storage::Stored { size }, payload)
            }
            Compression::Zstd { level } => {
                let frame = zstd::bulk::compress(&payload, level)
                    .expect("the compression level of an asset type is one that zstd accepts");
                let storage = Storage::Zstd {
                    uncompressed: payload.len() as u64,
                    compressed: frame.len() as u64,
                };
                (storage, frame)
            }
        };

        Self {
            asset_type: A::TYPE,
            type_version: A::VERSION,
            storage,
            name,
            bytes,
        }
    }
}

/// An asset file whose structure [`AssetFile::open`] accepted.
///
/// The file decodes one entry at a time, so the two tables are known before any
/// payload is decoded.
#[derive(Debug, Clone)]
pub struct AssetFile<'a> {
    bytes: &'a [u8],
    entries: Vec<Entry>,
    names: Vec<Named<'a>>,
}

impl<'a> AssetFile<'a> {
    /// Validates the structure of `bytes` and decodes no payload.
    ///
    /// Each table holds at most one row per row of it, so a count that does not
    /// match its table asks for no more memory than the table holds.
    ///
    /// # Errors
    ///
    /// Returns an [`OpenError`] when the magic, the format version, the trailer,
    /// the tables, the range of an entry, the order of the entries, the order of
    /// the names, or the entry that a name reaches does not hold.
    pub fn open(bytes: &'a [u8]) -> Result<Self, OpenError> {
        if bytes.len() < TRAILER_LEN {
            return Err(OpenError::Truncated);
        }
        let trailer = &bytes[bytes.len() - TRAILER_LEN..];
        if trailer[..8] != MAGIC {
            return Err(OpenError::BadMagic);
        }
        let format_version = u32::from_le_bytes(field(&trailer[8..12]));
        if format_version != FORMAT_VERSION {
            return Err(OpenError::FormatVersion {
                found: format_version,
            });
        }
        let table_offset = u64::from_le_bytes(field(&trailer[12..20]));
        let table_size = u64::from_le_bytes(field(&trailer[20..28]));
        let count = u32::from_le_bytes(field(&trailer[28..32]));
        let names_offset = u64::from_le_bytes(field(&trailer[32..40]));
        let names_size = u64::from_le_bytes(field(&trailer[40..48]));
        let name_count = u32::from_le_bytes(field(&trailer[48..52]));

        let table_end = table_offset
            .checked_add(table_size)
            .ok_or(OpenError::Truncated)?;
        if table_end != names_offset {
            return Err(OpenError::Truncated);
        }
        let names_end = names_offset
            .checked_add(names_size)
            .ok_or(OpenError::Truncated)?;
        if names_end != (bytes.len() - TRAILER_LEN) as u64 {
            return Err(OpenError::Truncated);
        }
        let table = &bytes[table_offset as usize..table_end as usize];
        let capacity = (count as usize).min(table.len() / ENTRY_HEAD_LEN);
        let mut entries: Vec<Entry> = Vec::with_capacity(capacity);
        let mut data_end = 0u64;
        let mut at = 0usize;
        for index in 0..count {
            let (entry, used) = Entry::read(&table[at..]).map_err(|error| match error {
                EntryError::Truncated => OpenError::TableSize,
                EntryError::Storage(tag) => OpenError::Storage { index, tag },
            })?;
            at += used;
            let payload_end = entry
                .offset
                .checked_add(entry.storage.size())
                .ok_or(OpenError::PayloadRange { index })?;
            if payload_end > table_offset {
                return Err(OpenError::PayloadRange { index });
            }
            if entry.offset < data_end {
                return Err(OpenError::Overlap { index });
            }
            data_end = payload_end;
            let out_of_order = match entries.len() {
                // No entry comes before this one.
                0 => false,
                // The Root Asset comes first, and no member repeats its id.
                1 => entry.id == entries[0].id,
                // The members ascend by Asset Id.
                count => entry.id <= entries[count - 1].id,
            };
            if out_of_order {
                return Err(OpenError::Order { index });
            }
            entries.push(entry);
        }
        if at != table.len() {
            return Err(OpenError::TableSize);
        }

        let names = &bytes[names_offset as usize..names_end as usize];
        let capacity = (name_count as usize).min(names.len() / (4 + ID_LEN));
        let mut named: Vec<Named<'a>> = Vec::with_capacity(capacity);
        let mut at = 0usize;
        for index in 0..name_count {
            let (row, used) = Named::read(&names[at..]).map_err(|error| match error {
                NameError::Truncated => OpenError::TableSize,
                NameError::Text => OpenError::NameText { index },
            })?;
            at += used;
            if named.last().is_some_and(|before| before.name >= row.name) {
                return Err(OpenError::NameOrder { index });
            }
            if index_of(&entries, row.id).is_none() {
                return Err(OpenError::NameEntry { index });
            }
            named.push(row);
        }
        if at != names.len() {
            return Err(OpenError::TableSize);
        }

        Ok(Self {
            bytes,
            entries,
            names: named,
        })
    }

    /// Number of entries in the table.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the file holds no entry.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Decodes the entry that `id` names as the asset type `A`.
    ///
    /// The members of the table ascend by Asset Id, so the lookup is a binary
    /// search over them and no map is built when the file opens. The Root Asset
    /// comes first, so the search covers it apart from the members.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when no entry answers to `id`, when that entry
    /// holds another type or another version of it, or when its payload does not
    /// decode as `A`.
    pub fn decode_id<A: Asset>(&self, id: AssetId) -> Result<A, DecodeError> {
        let index = index_of(&self.entries, id).ok_or(DecodeError::Id { id })?;
        self.decode(index)
    }

    /// Decodes the entry that `name` reaches as the asset type `A`.
    ///
    /// The name table ascends by name, so the lookup is a binary search over it
    /// and no map is built when the file opens.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when no entry answers to `name`, or when the
    /// entry that the name reaches does not decode as `A`.
    pub fn decode_name<A: Asset>(&self, name: &str) -> Result<A, DecodeError> {
        let index = self
            .names
            .binary_search_by(|row| row.name.cmp(name))
            .map_err(|_| DecodeError::Name)?;
        self.decode_id(self.names[index].id)
    }

    /// Decodes the entry at `index` as the asset type `A`.
    ///
    /// A stored payload decodes straight out of the bytes that the file was
    /// opened with, so no buffer holds a second copy of it and the decode
    /// copies only the values that the asset owns. A compressed payload decodes
    /// out of the buffer that holds the decompressed frame.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when the file has no entry at `index`, when the
    /// entry holds another type or another version of it, or when the payload
    /// does not decode as `A`.
    pub fn decode<A: Asset>(&self, index: usize) -> Result<A, DecodeError> {
        let entry = self
            .entries
            .get(index)
            .ok_or(DecodeError::Index { index })?;
        if entry.asset_type != A::TYPE {
            return Err(DecodeError::Type {
                found: entry.asset_type,
            });
        }
        if entry.type_version != A::VERSION {
            return Err(DecodeError::TypeVersion {
                found: entry.type_version,
            });
        }

        let start = entry.offset as usize;
        match entry.storage {
            Storage::Stored { size } => {
                let payload = &self.bytes[start..start + size as usize];
                A::read_from_buffer_copying_data(payload).map_err(DecodeError::Payload)
            }
            Storage::Zstd {
                uncompressed,
                compressed,
            } => {
                let frame = &self.bytes[start..start + compressed as usize];
                let payload = zstd::bulk::decompress(frame, uncompressed as usize)
                    .map_err(DecodeError::Frame)?;
                if payload.len() as u64 != uncompressed {
                    return Err(DecodeError::UncompressedSize {
                        recorded: uncompressed,
                        decoded: payload.len() as u64,
                    });
                }
                A::read_from_buffer_copying_data(&payload).map_err(DecodeError::Payload)
            }
        }
    }
}

fn field<const N: usize>(bytes: &[u8]) -> [u8; N] {
    bytes.try_into().expect("a field of its own width")
}

/// Returns the index of the entry that `id` names.
///
/// The Root Asset comes first and the members ascend by Asset Id after it, so
/// the search covers the Root Asset apart from the members.
fn index_of(entries: &[Entry], id: AssetId) -> Option<usize> {
    match entries.split_first() {
        Some((root, _)) if root.id == id => Some(0),
        Some((_, members)) => members
            .binary_search_by_key(&id, |entry| entry.id)
            .ok()
            .map(|index| index + 1),
        None => None,
    }
}

/// One row of the table: the request that produced the entry, what its payload
/// is, where it lies, and how it is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    id: AssetId,
    asset_type: Uuid,
    type_version: u32,
    offset: u64,
    storage: Storage,
}

impl Entry {
    fn write(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(self.asset_type.as_bytes());
        bytes.extend_from_slice(&self.type_version.to_le_bytes());
        bytes.extend_from_slice(&self.offset.to_le_bytes());
        bytes.extend_from_slice(&self.id.to_le_bytes());
        self.storage.write(bytes);
    }

    /// Reads the entry at the start of `bytes` and gives it with the bytes that
    /// it occupies.
    fn read(bytes: &[u8]) -> Result<(Self, usize), EntryError> {
        let head = bytes.get(..ENTRY_HEAD_LEN).ok_or(EntryError::Truncated)?;
        let tag = *bytes.get(ENTRY_HEAD_LEN).ok_or(EntryError::Truncated)?;
        let (storage, storage_len) = Storage::read(tag, &bytes[ENTRY_HEAD_LEN + 1..])?;

        let entry = Self {
            asset_type: Uuid::from_bytes(
                head[..16]
                    .try_into()
                    .expect("an asset type id of sixteen bytes"),
            ),
            type_version: u32::from_le_bytes(field(&head[16..20])),
            offset: u64::from_le_bytes(field(&head[20..28])),
            id: AssetId::from_le_bytes(field(&head[28..44])),
            storage,
        };

        Ok((entry, ENTRY_HEAD_LEN + 1 + storage_len))
    }
}

/// One row of the name table: the name that reaches an entry, and the Asset Id
/// of that entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Named<'a> {
    name: &'a str,
    id: AssetId,
}

impl<'a> Named<'a> {
    /// Reads the row at the start of `bytes` and gives it with the bytes that it
    /// occupies.
    fn read(bytes: &'a [u8]) -> Result<(Self, usize), NameError> {
        let len = read_u32(bytes).ok_or(NameError::Truncated)? as usize;
        let text_end = 4usize.checked_add(len).ok_or(NameError::Truncated)?;
        let text = bytes.get(4..text_end).ok_or(NameError::Truncated)?;
        let name = std::str::from_utf8(text).map_err(|_| NameError::Text)?;
        let id_end = text_end.checked_add(ID_LEN).ok_or(NameError::Truncated)?;
        let id = bytes.get(text_end..id_end).ok_or(NameError::Truncated)?;

        Ok((
            Self {
                name,
                id: AssetId::from_le_bytes(field(id)),
            },
            id_end,
        ))
    }
}

/// How the payload of one entry lies in the file.
///
/// The tag comes first, so the width of a storage follows from it and the
/// entries of a table do not all have the same width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Storage {
    /// The payload lies in the file as the writer serialized it.
    Stored { size: u64 },
    /// The payload lies in the file as one zstd frame.
    Zstd { uncompressed: u64, compressed: u64 },
}

impl Storage {
    /// Tag of the stored variant.
    const STORED: u8 = 0;

    /// Tag of the compressed variant.
    const ZSTD: u8 = 1;

    fn write(&self, bytes: &mut Vec<u8>) {
        match self {
            Self::Stored { size } => {
                bytes.push(Self::STORED);
                bytes.extend_from_slice(&size.to_le_bytes());
            }
            Self::Zstd {
                uncompressed,
                compressed,
            } => {
                bytes.push(Self::ZSTD);
                bytes.extend_from_slice(&uncompressed.to_le_bytes());
                bytes.extend_from_slice(&compressed.to_le_bytes());
            }
        }
    }

    /// Reads the storage with the tag `tag` and gives it with the bytes that it
    /// occupies after the tag.
    fn read(tag: u8, bytes: &[u8]) -> Result<(Self, usize), EntryError> {
        match tag {
            Self::STORED => {
                let size = read_u64(bytes).ok_or(EntryError::Truncated)?;
                Ok((Self::Stored { size }, 8))
            }
            Self::ZSTD => {
                let uncompressed = read_u64(bytes).ok_or(EntryError::Truncated)?;
                let rest = bytes.get(8..).ok_or(EntryError::Truncated)?;
                let compressed = read_u64(rest).ok_or(EntryError::Truncated)?;
                Ok((
                    Self::Zstd {
                        uncompressed,
                        compressed,
                    },
                    16,
                ))
            }
            tag => Err(EntryError::Storage(tag)),
        }
    }

    /// Bytes that the payload occupies in the file.
    fn size(&self) -> u64 {
        match self {
            Self::Stored { size } => *size,
            Self::Zstd { compressed, .. } => *compressed,
        }
    }
}

/// Why the table does not hold another entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryError {
    /// The table ends before the entry does.
    Truncated,
    /// The entry names a storage that this crate does not know.
    Storage(u8),
}

/// Why the name table does not hold another row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameError {
    /// The table ends before the row does.
    Truncated,
    /// The name of the row is not text.
    Text,
}

fn read_u32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))
}

fn read_u64(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?))
}

/// Why a file is not an asset file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenError {
    /// The file ends before its trailer, or the tables that its trailer gives do
    /// not meet and do not end at the trailer.
    Truncated,
    /// The file does not end with the asset file magic.
    BadMagic,
    /// The file holds a format version that this crate does not read.
    FormatVersion {
        /// Format version that the file records.
        found: u32,
    },
    /// The table does not hold exactly the entry count that the trailer gives.
    TableSize,
    /// The payload of the entry at `index` leaves the data region.
    PayloadRange {
        /// Entry whose payload leaves the data region.
        index: u32,
    },
    /// The payload of the entry at `index` starts before the payload before it
    /// ends.
    Overlap {
        /// Entry whose payload starts before the payload before it ends.
        index: u32,
    },
    /// The entry at `index` names a storage that this crate does not know.
    Storage {
        /// Entry that names the storage.
        index: u32,
        /// Storage tag that the entry names.
        tag: u8,
    },
    /// The entry at `index` does not ascend by Asset Id above the member before
    /// it, or it repeats the id of the Root Asset, so the table does not hold the
    /// order that the writer produces.
    Order {
        /// Entry that does not ascend.
        index: u32,
    },
    /// The name at `index` does not ascend by name above the name before it, so
    /// the table does not hold the order that the writer produces.
    NameOrder {
        /// Name that does not ascend.
        index: u32,
    },
    /// The name at `index` is not text.
    NameText {
        /// Name that is not text.
        index: u32,
    },
    /// The name at `index` reaches an Asset Id that the payload table does not
    /// hold.
    NameEntry {
        /// Name that reaches no entry.
        index: u32,
    },
}

impl fmt::Display for OpenError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => formatter.write_str("the file ends before its trailer and table"),
            Self::BadMagic => {
                formatter.write_str("the file does not end with the asset file magic")
            }
            Self::FormatVersion { found } => {
                write!(formatter, "the file holds asset format version {found}")
            }
            Self::TableSize => formatter.write_str("the table does not hold the entry count"),
            Self::PayloadRange { index } => {
                write!(
                    formatter,
                    "the payload of entry {index} leaves the data region"
                )
            }
            Self::Overlap { index } => {
                write!(
                    formatter,
                    "the payload of entry {index} overlaps the payload before it"
                )
            }
            Self::Storage { index, tag } => {
                write!(formatter, "entry {index} names unknown storage tag {tag}")
            }
            Self::Order { index } => write!(
                formatter,
                "entry {index} does not ascend by asset id above the entry before it"
            ),
            Self::NameOrder { index } => write!(
                formatter,
                "name {index} does not ascend by name above the name before it"
            ),
            Self::NameText { index } => write!(formatter, "name {index} is not text"),
            Self::NameEntry { index } => write!(
                formatter,
                "name {index} reaches an asset id that the payload table does not hold"
            ),
        }
    }
}

impl Error for OpenError {}

/// Why an entry did not decode.
#[derive(Debug)]
pub enum DecodeError {
    /// The file holds no entry at `index`.
    Index {
        /// Entry index that the file does not hold.
        index: usize,
    },
    /// The file holds no entry that answers to the Asset Id.
    Id {
        /// Asset Id that the file does not hold.
        id: AssetId,
    },
    /// The file holds no entry that answers to the name asked for.
    Name,
    /// The entry holds another asset type than the one asked for.
    Type {
        /// Asset Type Id that the entry holds.
        found: Uuid,
    },
    /// The Asset Ref holds another Asset Type Id than the one of the asset
    /// asked for.
    RefType {
        /// Asset Type Id of the asset that the ref was read as.
        expected: Uuid,
        /// Asset Type Id that the ref holds.
        found: Uuid,
    },
    /// The Asset Ref and the entry that it reaches hold different Asset Type
    /// Ids.
    RefEntry {
        /// Asset Type Id that the ref holds.
        reference: Uuid,
        /// Asset Type Id that the entry that the ref reaches holds.
        entry: Uuid,
    },
    /// The entry holds another version of the type than the one asked for.
    TypeVersion {
        /// Type version that the entry holds.
        found: u32,
    },
    /// The payload is not one zstd frame that decodes.
    Frame(io::Error),
    /// The zstd frame decodes to another size than the entry records.
    UncompressedSize {
        /// Uncompressed size that the entry records.
        recorded: u64,
        /// Size that the frame decodes to.
        decoded: u64,
    },
    /// The payload does not decode as the type asked for.
    Payload(speedy::Error),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Index { index } => write!(formatter, "the file holds no entry at index {index}"),
            Self::Id { id } => write!(formatter, "the file holds no entry with asset id {id}"),
            Self::Name => formatter.write_str("the name reaches no entry of the file"),
            Self::Type { found } => write!(formatter, "the entry holds asset type {found}"),
            Self::RefType { expected, found } => write!(
                formatter,
                "the ref holds asset type {found}, and it was read as asset type {expected}"
            ),
            Self::RefEntry { reference, entry } => write!(
                formatter,
                "the ref holds asset type {reference}, and the entry that it reaches holds asset type {entry}"
            ),
            Self::TypeVersion { found } => {
                write!(formatter, "the entry holds type version {found}")
            }
            Self::Frame(error) => {
                write!(formatter, "the payload is not a zstd frame: {error}")
            }
            Self::UncompressedSize { recorded, decoded } => write!(
                formatter,
                "the zstd frame decodes to {decoded} bytes, not the {recorded} that the entry records"
            ),
            Self::Payload(error) => write!(formatter, "the payload does not decode: {error}"),
        }
    }
}

impl Error for DecodeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Frame(error) => Some(error),
            Self::Payload(error) => Some(error),
            _ => None,
        }
    }
}
