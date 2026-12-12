// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle: its payloads, the two tables that locate and name them, and its
//! trailer.
//!
//! A file holds one payload per entry, starting at the first byte of the file,
//! and every payload starts on a boundary of [`ALIGNMENT`] bytes. The payload
//! table follows the payloads on such a boundary, the name table follows the
//! payload table on such a boundary too, and the fixed trailer ends the file.
//!
//! The payloads ascend by the [`AssetId`] that produced them, so the layout of a
//! file follows from its set of requests and not from the order that they arrive
//! in. No entry holds a position of its own: a reader reaches an entry by its
//! Asset Id or by its name, and the table ascends so that both lookups are a
//! binary search. The name table holds only the entries that a name reaches,
//! ascending by name, and no name appears inside a payload. The file holds no
//! timestamp, so the same requests written twice give the same bytes.
//!
//! A name gives back the Asset Ref of its Member, and a ref loads the payload
//! that it names, so one name has one path to a payload and a reference stays
//! inside the Bundle that holds it.
//!
//! [`BundleLayout`] owns the two invariants of the file: one entry per Asset
//! Id, and one entry per name. Its constructor refuses a set of payloads that
//! breaks either, so the writer takes a layout that it cannot refuse.
//!
//! [`AssetFile::members`] reports what the two tables say about every Member
//! without decoding a payload, so it also answers for a file whose payloads do
//! not decode.

use std::error::Error;
use std::fmt;
use std::io;

use uuid::Uuid;

use crate::identity::ID_LEN;
use crate::{Asset, AssetId, AssetRef, Compression};

/// Extension of every Bundle, without the dot.
pub const EXTENSION: &str = "asset";

/// Boundary that every payload, the payload table, and the name table start on.
pub const ALIGNMENT: usize = 4096;

/// First eight bytes of the trailer.
pub const MAGIC: [u8; 8] = *b"DCASSET\0";

/// Layout version of the file that this crate writes and reads.
pub const FORMAT_VERSION: u32 = 6;

/// Bytes of the trailer: magic, format version, payload table offset, payload
/// table size, entry count, name table offset, name table size, and name count.
pub const TRAILER_LEN: usize = 52;

/// Most characters that a name holds.
///
/// A name is ASCII, so one character of a name takes one byte, and the length
/// that the name table records is the character count. A reader compares that
/// length with this limit and decodes no name.
pub const MAX_NAME_LEN: usize = 1024;

/// Bytes of an entry before its storage: Asset Type Id, type version, payload
/// offset, and Asset Id.
const ENTRY_HEAD_LEN: usize = 16 + 4 + 8 + ID_LEN;

/// The layout of a Bundle: one payload per Asset Id, and the name table that
/// the names of those payloads make.
///
/// The constructor owns the two invariants of the file, so the writer takes a
/// value that breaks neither and cannot fail. It owns the order of both tables
/// too: the payloads ascend by the [`AssetId`] that produced them, and the
/// name table ascends by name, so the order in which the payloads arrive does
/// not reach the bytes. The constructor builds the name table, so the writer
/// appends it as it stands and converts nothing that can fail.
#[derive(Debug)]
pub struct BundleLayout {
    /// The payloads, ascending by the Asset Id that produced them.
    data: Vec<(AssetId, CookedAssetData)>,
    /// The name table, ascending by name, which the constructor built from the
    /// names that the payloads carry.
    names: NameTable,
}

/// The name table of a Bundle: one row per named Member, ascending by name.
#[derive(Debug)]
pub(crate) struct NameTable {
    /// The rows, ascending by name.
    rows: Vec<(String, AssetId)>,
}

impl BundleLayout {
    /// Builds the layout of `data`.
    ///
    /// # Errors
    ///
    /// Returns [LayoutError::AssetId] when two payloads carry one Asset Id,
    /// which is a caller that holds one request twice, [LayoutError::Name] when
    /// two payloads carry one name, which is a caller that gives one name two
    /// entries, [LayoutError::NameText] when a name holds a character that is
    /// not ASCII, and [LayoutError::NameLength] when a name holds more
    /// characters than [`MAX_NAME_LEN`]. A name is refused whichever payloads
    /// carry it: the Root Asset of the Bundle is a Member like any other, so a
    /// Member that takes the name of a Root Asset is refused here too.
    pub fn new(
        data: impl IntoIterator<Item = (AssetId, CookedAssetData)>,
    ) -> Result<Self, LayoutError> {
        let mut data: Vec<(AssetId, CookedAssetData)> = data.into_iter().collect();
        data.sort_by_key(|(id, _)| *id);
        if let Some(pair) = data.windows(2).find(|pair| pair[0].0 == pair[1].0) {
            return Err(LayoutError::AssetId { id: pair[0].0 });
        }

        let names = NameTable::of(data.iter().filter_map(|(id, cooked)| {
            cooked.name.as_deref().map(|name| (String::from(name), *id))
        }))?;
        Ok(Self { data, names })
    }

    /// Returns the payloads of this layout, ascending by the Asset Id that
    /// produced them.
    pub(crate) fn data(&self) -> &[(AssetId, CookedAssetData)] {
        &self.data
    }

    /// Returns the bytes of the Bundle that holds every payload of this layout.
    ///
    /// The payload table ascends by the Asset Id that produced each payload,
    /// and the name table ascends by name, so the bytes follow from the layout
    /// and not from the order that the payloads arrived in. The file holds no
    /// timestamp, so the same layout written twice gives the same bytes.
    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut entries = Vec::with_capacity(self.data.len());
        for (id, cooked) in &self.data {
            entries.push(place(&mut bytes, cooked, *id));
        }

        let table_offset = bytes.len() as u64;
        for entry in &entries {
            entry.write(&mut bytes);
        }
        let table_size = bytes.len() as u64 - table_offset;

        pad(&mut bytes);
        let names_offset = bytes.len() as u64;
        let names = self.names.bytes();
        let names_size = names.len() as u64;
        bytes.extend_from_slice(&names);
        let name_count = self.names.rows.len() as u32;

        bytes.extend_from_slice(&MAGIC);
        bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        bytes.extend_from_slice(&table_offset.to_le_bytes());
        bytes.extend_from_slice(&table_size.to_le_bytes());
        bytes.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&names_offset.to_le_bytes());
        bytes.extend_from_slice(&names_size.to_le_bytes());
        bytes.extend_from_slice(&name_count.to_le_bytes());

        bytes
    }
}

impl NameTable {
    /// Returns the name table of `names`, ascending by name.
    ///
    /// # Errors
    ///
    /// Returns [LayoutError::Name] when two rows carry one name,
    /// [LayoutError::NameText] when a name holds a character that is not ASCII,
    /// and [LayoutError::NameLength] when a name holds more characters than
    /// [`MAX_NAME_LEN`].
    pub(crate) fn of(
        names: impl IntoIterator<Item = (String, AssetId)>,
    ) -> Result<Self, LayoutError> {
        let mut rows: Vec<(String, AssetId)> = names.into_iter().collect();
        rows.sort_by(|left, right| left.0.cmp(&right.0));
        if let Some(pair) = rows.windows(2).find(|pair| pair[0].0 == pair[1].0) {
            return Err(LayoutError::Name {
                name: pair[0].0.clone(),
                first: pair[0].1,
                second: pair[1].1,
            });
        }

        for (name, _) in &rows {
            if !name.is_ascii() {
                return Err(LayoutError::NameText { name: name.clone() });
            }
            if name.len() > MAX_NAME_LEN {
                return Err(LayoutError::NameLength {
                    len: name.len(),
                    limit: MAX_NAME_LEN,
                });
            }
        }

        Ok(Self { rows })
    }

    /// Returns the rows of this table, ascending by name.
    pub(crate) fn rows(&self) -> &[(String, AssetId)] {
        &self.rows
    }

    /// Returns the bytes of this table, which the writer appends as they stand.
    fn bytes(&self) -> Vec<u8> {
        let mut table = Vec::new();
        for (name, id) in &self.rows {
            let len = u32::try_from(name.len())
                .expect("a name of at most MAX_NAME_LEN characters fits a u32");
            table.extend_from_slice(&len.to_le_bytes());
            table.extend_from_slice(name.as_bytes());
            table.extend_from_slice(&id.to_le_bytes());
        }
        table
    }
}

/// Why payloads do not form the layout of a Bundle.
#[derive(Debug)]
pub enum LayoutError {
    /// Two payloads carry one Asset Id, so the payload table would hold two
    /// rows for one id.
    AssetId {
        /// The Asset Id that both payloads carry.
        id: AssetId,
    },
    /// Two payloads carry one name, so the name table would hold two rows for
    /// one name.
    Name {
        /// The name that both payloads carry.
        name: String,
        /// The Asset Id of one payload of that name.
        first: AssetId,
        /// The Asset Id of the other payload of that name.
        second: AssetId,
    },
    /// A name holds a character that is not ASCII, so the name table cannot
    /// record one byte per character.
    NameText {
        /// The name that holds a character that is not ASCII.
        name: String,
    },
    /// A name holds more characters than a Bundle records, so the writer cannot
    /// record the name.
    NameLength {
        /// Characters that the name holds, which are also its bytes, because a
        /// name is ASCII.
        len: usize,
        /// Most characters that a Bundle records for a name.
        limit: usize,
    },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AssetId { id } => write!(formatter, "two entries carry the asset id {id}"),
            Self::Name { name, .. } => write!(formatter, "two entries carry the name {name}"),
            Self::NameText { name } => write!(formatter, "the name {name} is not ASCII"),
            Self::NameLength { len, limit } => write!(
                formatter,
                "a name holds {len} characters, and a Bundle records a name of at most {limit} characters"
            ),
        }
    }
}

impl Error for LayoutError {}

/// Writes the payload of `cooked` at the end of `bytes` and gives the row that
/// locates it, with `id` as the request that produced it.
fn place<'a>(
    bytes: &mut Vec<u8>,
    cooked: &'a CookedAssetData,
    id: AssetId,
) -> BundledAssetInfo<'a> {
    let offset = bytes.len() as u64;
    bytes.extend_from_slice(&cooked.bytes);
    let entry = BundledAssetInfo {
        id,
        asset_type: cooked.asset_type,
        type_version: cooked.type_version,
        offset,
        storage: cooked.storage,
        name: cooked.name.as_deref(),
    };
    pad(bytes);
    entry
}

fn pad(bytes: &mut Vec<u8>) {
    let len = bytes.len().next_multiple_of(ALIGNMENT);
    bytes.resize(len, 0);
}

/// One payload of a Bundle, with the type that it holds and the name that
/// reaches it.
///
/// A name is not part of the payload: the writer stores it in the name table, so
/// the bytes of the payload hold the asset alone.
pub struct CookedAssetData {
    asset_type: Uuid,
    type_version: u32,
    storage: Storage,
    name: Option<String>,
    bytes: Vec<u8>,
}

impl fmt::Debug for CookedAssetData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CookedAssetData")
            .field("asset_type", &self.asset_type)
            .field("type_version", &self.type_version)
            .field("storage", &self.storage)
            .field("name", &self.name)
            .field("payload_len", &self.bytes.len())
            .finish()
    }
}

impl CookedAssetData {
    /// Serializes `asset` into a payload that the file stores the way the type
    /// of the asset chooses.
    ///
    /// # Errors
    ///
    /// Returns a [PackError] when `asset` does not serialize into memory, or
    /// when the encoder does not compress the payload.
    pub fn new<A: Asset>(asset: &A) -> Result<Self, PackError> {
        Self::pack(asset, A::COMPRESSION, None)
    }

    /// Serializes `asset` into a payload that the name table reaches by `name`
    /// and that the file stores the way the type of the asset chooses.
    ///
    /// # Errors
    ///
    /// Returns a [PackError] when `asset` does not serialize into memory, or
    /// when the encoder does not compress the payload.
    pub fn named<A: Asset>(name: &str, asset: &A) -> Result<Self, PackError> {
        Self::pack(asset, A::COMPRESSION, Some(String::from(name)))
    }

    /// Serializes `asset` into a payload that the file stores as it stands,
    /// whatever storage the type of the asset names.
    ///
    /// # Errors
    ///
    /// Returns a [PackError] when `asset` does not serialize into memory.
    pub fn stored<A: Asset>(asset: &A) -> Result<Self, PackError> {
        Self::pack(asset, Compression::Stored, None)
    }

    /// Gives `self` the name that the name table reaches it by.
    ///
    /// A caller that packs a payload before it knows the name of the payload,
    /// such as a cook that names a Root Asset from its config, names the payload
    /// here.
    #[must_use]
    pub fn with_name(mut self, name: &str) -> Self {
        self.name = Some(String::from(name));
        self
    }

    /// Returns the name that the name table reaches this payload by, or `None`
    /// when no name reaches it.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the bytes of the payload as the writer stored them.
    pub(crate) fn payload(&self) -> &[u8] {
        &self.bytes
    }

    /// Returns the Asset Type Id of the payload.
    #[must_use]
    pub fn asset_type(&self) -> Uuid {
        self.asset_type
    }

    /// Returns the layout version of the payload.
    #[must_use]
    pub fn type_version(&self) -> u32 {
        self.type_version
    }

    /// Serializes `asset` into a payload stored as `compression` asks, with
    /// `name` as the name that reaches it.
    fn pack<A: Asset>(
        asset: &A,
        compression: Compression,
        name: Option<String>,
    ) -> Result<Self, PackError> {
        let payload = asset.write_to_vec().map_err(PackError::Serialize)?;
        let (storage, bytes) = match compression {
            Compression::Stored => {
                let size = payload.len() as u64;
                (Storage::Stored { size }, payload)
            }
            Compression::Zstd { level } => {
                let frame = zstd::bulk::compress(&payload, level).map_err(PackError::Compress)?;
                let storage = Storage::Zstd {
                    uncompressed: payload.len() as u64,
                    compressed: frame.len() as u64,
                };
                (storage, frame)
            }
        };

        Ok(Self {
            asset_type: A::TYPE,
            type_version: A::VERSION,
            storage,
            name,
            bytes,
        })
    }
}

/// Why an asset does not become a payload.
#[derive(Debug)]
pub enum PackError {
    /// The asset does not serialize into memory.
    Serialize(speedy::Error),
    /// The encoder does not compress the payload.
    Compress(io::Error),
}

impl fmt::Display for PackError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Serialize(error) => write!(formatter, "the payload does not serialize: {error}"),
            Self::Compress(error) => write!(formatter, "the payload does not compress: {error}"),
        }
    }
}

impl Error for PackError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Serialize(error) => Some(error),
            Self::Compress(error) => Some(error),
        }
    }
}

/// A Bundle whose structure [`AssetFile::open`] accepted.
///
/// The file decodes one entry at a time, so the two tables are known before any
/// payload is decoded. [`AssetFile::members`] reports what they hold without
/// decoding a payload.
#[derive(Debug, Clone)]
pub struct AssetFile<'a> {
    bytes: &'a [u8],
    members: Vec<BundledAssetInfo<'a>>,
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
    /// the names, the characters of a name, or the entry that a name reaches
    /// does not hold.
    ///
    /// The name table follows the payload table on the boundary after it, so a
    /// trailer whose name table starts anywhere else describes a file that the
    /// writer does not produce.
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
        if names_offset != table_end.next_multiple_of(ALIGNMENT as u64) {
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
        let mut members: Vec<BundledAssetInfo<'a>> = Vec::with_capacity(capacity);
        let mut data_end = 0u64;
        let mut at = 0usize;
        for index in 0..count {
            let (entry, used) =
                BundledAssetInfo::read(&table[at..]).map_err(|error| match error {
                    EntryError::Truncated => OpenError::TableSize,
                    EntryError::Storage(tag) => OpenError::Storage { index, tag },
                })?;
            at += used;
            let payload_end = entry
                .offset
                .checked_add(entry.storage.stored_size())
                .ok_or(OpenError::PayloadRange { index })?;
            if payload_end > table_offset {
                return Err(OpenError::PayloadRange { index });
            }
            if entry.offset < data_end {
                return Err(OpenError::Overlap { index });
            }
            data_end = payload_end;
            if members.last().is_some_and(|before| entry.id <= before.id) {
                return Err(OpenError::Order { index });
            }
            members.push(entry);
        }
        if at != table.len() {
            return Err(OpenError::TableSize);
        }

        let names = &bytes[names_offset as usize..names_end as usize];
        let capacity = (name_count as usize).min(names.len() / (4 + ID_LEN));
        let mut named: Vec<Named<'a>> = Vec::with_capacity(capacity);
        let mut at = 0usize;
        for index in 0..name_count {
            let (name, id, used) = read_name(&names[at..]).map_err(|error| match error {
                NameError::Truncated => OpenError::TableSize,
                NameError::Text => OpenError::NameText { index },
                NameError::Length(len) => OpenError::NameLength { index, len },
            })?;
            at += used;
            if named.last().is_some_and(|before| before.name >= name) {
                return Err(OpenError::NameOrder { index });
            }
            let member = index_of(&members, id).ok_or(OpenError::NameEntry { index })?;
            members[member].name = Some(name);
            named.push(Named { name, member });
        }
        if at != names.len() {
            return Err(OpenError::TableSize);
        }

        Ok(Self {
            bytes,
            members,
            names: named,
        })
    }

    /// Gives every Member that the file holds, in the order of the payload
    /// table, and decodes no payload.
    ///
    /// The rows ascend by Asset Id, and each one reports what the two tables
    /// record, so inspection works on a file whose payloads do not decode.
    pub fn members(&self) -> impl Iterator<Item = BundledAssetInfo<'a>> + '_ {
        self.members.iter().copied()
    }

    /// Number of entries in the table.
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Returns `true` when the file holds no entry.
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// Returns the Asset Ref of the Member that `name` reaches, or `None` when
    /// the name table holds no such name.
    ///
    /// The ref carries the Asset Type Id and the Asset Id that the payload table
    /// records for that Member, so a caller names no asset type to ask for a
    /// name, and [`AssetFile::load`] decodes the Member that the ref names. The
    /// lookup decodes no payload.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<AssetRef> {
        let index = self.names.binary_search_by(|row| row.name.cmp(name)).ok()?;
        let member = &self.members[self.names[index].member];
        Some(AssetRef::recorded(member.asset_type, member.id))
    }

    /// Decodes the Member that `reference` names as the asset type `A`.
    ///
    /// The Bundle owns the bytes, so it owns the read: a ref carries no
    /// behaviour and no caller hands it a file, which keeps a reference inside
    /// the Bundle that holds it.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when the Asset Type Id of `reference` differs
    /// from the one of `A`, when the file holds no Member with the Asset Id of
    /// the ref, when that Member holds another type than the ref or another
    /// version of it, or when its payload does not decode as `A`.
    pub fn load<A: Asset>(&self, reference: AssetRef) -> Result<A, DecodeError> {
        let index = index_of(&self.members, reference.id())
            .ok_or(DecodeError::Id { id: reference.id() })?;
        let entry = &self.members[index];
        agrees::<A>(reference, entry.asset_type, entry.type_version)?;
        self.decode(entry)
    }

    /// Decodes `entry` as the asset type `A`.
    ///
    /// The caller passes the entry that [agrees] accepted, so this function
    /// reads the payload and trusts nothing else about the entry.
    ///
    /// A stored payload decodes straight out of the bytes that the file was
    /// opened with, so no buffer holds a second copy of it and the decode
    /// copies only the values that the asset owns. A compressed payload decodes
    /// out of the buffer that holds the decompressed frame.
    ///
    /// # Errors
    ///
    /// Returns a [`DecodeError`] when the payload does not decode as `A`, or
    /// when the frame of a compressed payload does not hold the size that the
    /// entry records.
    fn decode<A: Asset>(&self, entry: &BundledAssetInfo<'_>) -> Result<A, DecodeError> {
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

/// Checks the Asset Type Id and the version that an entry records against the
/// ref that names it and the asset type `A`.
///
/// The ref carries the Asset Type Id, so a reader refuses a ref of another type
/// before it decodes one byte, refuses an entry of another type than the ref,
/// and refuses an entry of another version of `A`. Every form of a Bundle
/// records those two facts for a Member, so both readers make this check here.
///
/// # Errors
///
/// Returns [`DecodeError::RefType`] when the ref holds another type than `A`,
/// [`DecodeError::RefEntry`] when the entry holds another type than the ref, and
/// [`DecodeError::TypeVersion`] when the entry holds another version of `A`.
pub(crate) fn agrees<A: Asset>(
    reference: AssetRef,
    asset_type: Uuid,
    version: u32,
) -> Result<(), DecodeError> {
    if reference.asset_type() != A::TYPE {
        return Err(DecodeError::RefType {
            expected: A::TYPE,
            found: reference.asset_type(),
        });
    }
    if asset_type != reference.asset_type() {
        return Err(DecodeError::RefEntry {
            reference: reference.asset_type(),
            entry: asset_type,
        });
    }
    if version != A::VERSION {
        return Err(DecodeError::TypeVersion {
            expected: A::VERSION,
            found: version,
        });
    }
    Ok(())
}

fn field<const N: usize>(bytes: &[u8]) -> [u8; N] {
    bytes.try_into().expect("a field of its own width")
}

/// Returns the index of the entry that `id` names.
///
/// The payload table ascends by Asset Id, so the search is a binary search over
/// every entry of it and no entry holds a position of its own.
fn index_of(entries: &[BundledAssetInfo<'_>], id: AssetId) -> Option<usize> {
    entries.binary_search_by_key(&id, |entry| entry.id).ok()
}

/// One row of the payload table: the Member that the file holds, the type that
/// its payload carries, where the payload lies, how it is stored, and the name
/// that reaches it.
///
/// The row holds no position of its own: a caller reaches a Member by its Asset
/// Id or by its name, and inspection reports every row in the order of the
/// table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundledAssetInfo<'a> {
    id: AssetId,
    asset_type: Uuid,
    type_version: u32,
    offset: u64,
    storage: Storage,
    name: Option<&'a str>,
}

impl<'a> BundledAssetInfo<'a> {
    /// Returns the Asset Id that the file reaches this Member by.
    #[must_use]
    pub fn id(&self) -> AssetId {
        self.id
    }

    /// Returns the Asset Type Id that the payload of this Member carries.
    #[must_use]
    pub fn asset_type(&self) -> Uuid {
        self.asset_type
    }

    /// Returns the layout version of the payload of this Member.
    #[must_use]
    pub fn type_version(&self) -> u32 {
        self.type_version
    }

    /// Returns the name that the name table reaches this Member by, or `None`
    /// when no name reaches it.
    #[must_use]
    pub fn name(&self) -> Option<&'a str> {
        self.name
    }

    /// Returns how the payload of this Member lies in the file.
    #[must_use]
    pub fn storage(&self) -> Storage {
        self.storage
    }

    /// Returns the offset of the payload of this Member from the first byte of
    /// the file.
    #[must_use]
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Writes the row into the payload table.
    ///
    /// The name does not reach the payload table: the writer stores it in the
    /// name table.
    fn write(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(self.asset_type.as_bytes());
        bytes.extend_from_slice(&self.type_version.to_le_bytes());
        bytes.extend_from_slice(&self.offset.to_le_bytes());
        bytes.extend_from_slice(&self.id.to_le_bytes());
        self.storage.write(bytes);
    }

    /// Reads the row at the start of `bytes` and gives it with the bytes that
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
            name: None,
        };

        Ok((entry, ENTRY_HEAD_LEN + 1 + storage_len))
    }
}

/// One row of the name table: the name that reaches an entry, and the position
/// of that entry in the payload table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Named<'a> {
    name: &'a str,
    member: usize,
}

/// Reads the row at the start of `bytes` and gives the name that it holds, the
/// Asset Id that the name reaches, and the bytes that the row occupies.
///
/// The row records the length of the name in bytes, and a name is ASCII, so
/// that length is the character count. The row is refused on that length before
/// its text is read.
fn read_name(bytes: &[u8]) -> Result<(&str, AssetId, usize), NameError> {
    let len = read_u32(bytes).ok_or(NameError::Truncated)? as usize;
    if len > MAX_NAME_LEN {
        return Err(NameError::Length(len));
    }
    let text_end = 4 + len;
    let text = bytes.get(4..text_end).ok_or(NameError::Truncated)?;
    if !text.is_ascii() {
        return Err(NameError::Text);
    }
    let name = std::str::from_utf8(text).expect("ASCII text is UTF-8");
    let id_end = text_end + ID_LEN;
    let id = bytes.get(text_end..id_end).ok_or(NameError::Truncated)?;

    Ok((name, AssetId::from_le_bytes(field(id)), id_end))
}

/// How the payload of one Member lies in the file.
///
/// The tag comes first, so the width of a storage follows from it and the rows
/// of a table do not all have the same width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    /// The payload lies in the file as the writer serialized it.
    Stored {
        /// Bytes that the payload occupies in the file, which are also the bytes
        /// that it holds before its storage.
        size: u64,
    },
    /// The payload lies in the file as one zstd frame.
    Zstd {
        /// Bytes that the payload holds before it was compressed.
        uncompressed: u64,
        /// Bytes that the frame occupies in the file.
        compressed: u64,
    },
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
    #[must_use]
    pub fn stored_size(&self) -> u64 {
        match self {
            Self::Stored { size } => *size,
            Self::Zstd { compressed, .. } => *compressed,
        }
    }

    /// Bytes that the payload holds before its storage.
    #[must_use]
    pub fn uncompressed_size(&self) -> u64 {
        match self {
            Self::Stored { size } => *size,
            Self::Zstd { uncompressed, .. } => *uncompressed,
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
    /// The name of the row is not ASCII.
    Text,
    /// The row declares a name of more characters than a Bundle records.
    Length(usize),
}

fn read_u32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))
}

fn read_u64(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?))
}

/// Why a file is not a Bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenError {
    /// The file ends before its trailer, or the tables that its trailer gives do
    /// not follow one another on the boundaries that the format gives, or they
    /// do not end at the trailer.
    Truncated,
    /// The file does not end with the magic of a Bundle.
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
    /// The entry at `index` does not ascend by Asset Id above the entry before
    /// it, so the table does not hold the order that the writer produces.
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
    /// The name at `index` is not ASCII.
    NameText {
        /// Name that is not ASCII.
        index: u32,
    },
    /// The name at `index` records more characters than a Bundle records.
    NameLength {
        /// Name that records more characters than a Bundle records.
        index: u32,
        /// Characters that the name records, which are also its bytes, because
        /// a name is ASCII.
        len: usize,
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
                formatter.write_str("the file does not end with the magic of a Bundle")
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
            Self::NameText { index } => write!(formatter, "name {index} is not ASCII"),
            Self::NameLength { index, len } => write!(
                formatter,
                "name {index} holds {len} characters, and a Bundle records a name of at most {MAX_NAME_LEN} characters"
            ),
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
    /// The file holds no entry that answers to the Asset Id.
    Id {
        /// Asset Id that the file does not hold.
        id: AssetId,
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
    /// The entry that the ref reaches holds another version of the type than
    /// the one asked for.
    TypeVersion {
        /// Type version that the read asked for.
        expected: u32,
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
            Self::Id { id } => write!(formatter, "the file holds no entry with asset id {id}"),
            Self::RefType { expected, found } => write!(
                formatter,
                "the ref holds asset type {found}, and it was read as asset type {expected}"
            ),
            Self::RefEntry { reference, entry } => write!(
                formatter,
                "the ref holds asset type {reference}, and the entry that it reaches holds asset type {entry}"
            ),
            Self::TypeVersion { expected, found } => write!(
                formatter,
                "the read asks for type version {expected}, and the entry holds type version {found}"
            ),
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
