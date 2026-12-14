// SPDX-License-Identifier: GPL-3.0-or-later

//! The wire format of a Bundle: its constants, the rows of its two tables, the
//! storage of a payload, and its trailer.
//!
//! This module is the one place where the writer and the reader agree on the
//! bytes. Every payload, the payload table and the name table start on a
//! boundary of [`ALIGNMENT`] bytes. The payload table ascends by the [`AssetId`]
//! that produced each row and the name table ascends by name, so both lookups
//! are a binary search and the order in which the writer receives the payloads
//! does not reach the bytes. The fixed [`Trailer`] ends the file.

use std::fmt;
use std::io;

use thiserror::Error;
use uuid::Uuid;

use crate::identity::ID_LEN;
use crate::{Asset, AssetId, Compression};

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
pub(crate) const ENTRY_HEAD_LEN: usize = 16 + 4 + 8 + ID_LEN;

/// Returns the first boundary of [`ALIGNMENT`] at or after `offset`.
pub(crate) fn align_up(offset: u64) -> u64 {
    offset.next_multiple_of(ALIGNMENT as u64)
}

/// The fixed trailer that ends a Bundle file.
///
/// The writer appends it after the name table and the reader reads it from the
/// last [`TRAILER_LEN`] bytes, so its field order is part of the format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Trailer {
    /// Offset of the payload table from the first byte of the file.
    pub(crate) table_offset: u64,
    /// Bytes of the payload table.
    pub(crate) table_size: u64,
    /// Rows of the payload table.
    pub(crate) count: u32,
    /// Offset of the name table from the first byte of the file.
    pub(crate) names_offset: u64,
    /// Bytes of the name table.
    pub(crate) names_size: u64,
    /// Rows of the name table.
    pub(crate) name_count: u32,
}

impl Trailer {
    /// Appends the trailer to `bytes`.
    pub(crate) fn write(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(&MAGIC);
        bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.table_offset.to_le_bytes());
        bytes.extend_from_slice(&self.table_size.to_le_bytes());
        bytes.extend_from_slice(&self.count.to_le_bytes());
        bytes.extend_from_slice(&self.names_offset.to_le_bytes());
        bytes.extend_from_slice(&self.names_size.to_le_bytes());
        bytes.extend_from_slice(&self.name_count.to_le_bytes());
    }

    /// Reads the trailer at the end of `bytes`.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, TrailerError> {
        if bytes.len() < TRAILER_LEN {
            return Err(TrailerError::Truncated);
        }
        let trailer = &bytes[bytes.len() - TRAILER_LEN..];
        if trailer[..8] != MAGIC {
            return Err(TrailerError::BadMagic);
        }
        let format_version = u32::from_le_bytes(field(&trailer[8..12]));
        if format_version != FORMAT_VERSION {
            return Err(TrailerError::FormatVersion {
                found: format_version,
            });
        }
        Ok(Self {
            table_offset: u64::from_le_bytes(field(&trailer[12..20])),
            table_size: u64::from_le_bytes(field(&trailer[20..28])),
            count: u32::from_le_bytes(field(&trailer[28..32])),
            names_offset: u64::from_le_bytes(field(&trailer[32..40])),
            names_size: u64::from_le_bytes(field(&trailer[40..48])),
            name_count: u32::from_le_bytes(field(&trailer[48..52])),
        })
    }
}

/// Why the trailer at the end of the bytes is not the trailer of a Bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(crate) enum TrailerError {
    /// The bytes end before the trailer.
    #[error("the file ends before its trailer and table")]
    Truncated,
    /// The trailer does not start with the magic of a Bundle.
    #[error("the file does not end with the magic of a Bundle")]
    BadMagic,
    /// The trailer holds a format version that this crate does not read.
    #[error("the file holds asset format version {found}")]
    FormatVersion {
        /// Format version that the trailer records.
        found: u32,
    },
}

fn field<const N: usize>(bytes: &[u8]) -> [u8; N] {
    bytes.try_into().expect("a field of its own width")
}

fn read_u32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))
}

fn read_u64(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?))
}

/// One payload of a Bundle, with the type that it holds and the name that
/// reaches it.
///
/// A name is not part of the payload: the writer stores it in the name table, so
/// the bytes of the payload hold the asset alone.
pub struct CookedAssetData {
    pub(crate) asset_type: Uuid,
    pub(crate) type_version: u32,
    pub(crate) storage: Storage,
    pub(crate) name: Option<String>,
    pub(crate) bytes: Vec<u8>,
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
#[derive(Debug, Error)]
pub enum PackError {
    /// The asset does not serialize into memory.
    #[error("the payload does not serialize: {0}")]
    Serialize(#[source] speedy::Error),
    /// The encoder does not compress the payload.
    #[error("the payload does not compress: {0}")]
    Compress(#[source] io::Error),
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

impl fmt::Display for Storage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Stored { .. } => "stored",
            Self::Zstd { .. } => "zstd",
        })
    }
}

/// Why the table does not hold another entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(crate) enum EntryError {
    /// The table ends before the entry does.
    #[error("the table ends before the entry does")]
    Truncated,
    /// The entry names a storage that this crate does not know.
    #[error("the entry names unknown storage tag {0}")]
    Storage(u8),
}

/// Why the name table does not hold another row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(crate) enum NameError {
    /// The table ends before the row does.
    #[error("the name table ends before the row does")]
    Truncated,
    /// The name of the row is not ASCII.
    #[error("the name of the row is not ASCII")]
    Text,
    /// The row declares a name of more characters than a Bundle records.
    #[error("the row declares a name of {0} characters")]
    Length(usize),
}

/// One row of the payload table: the Member that the file holds, the type that
/// its payload carries, where the payload lies, how it is stored, and the name
/// that reaches it.
///
/// The rows of the table ascend by Asset Id, which the writer produces and the
/// reader checks, so a reader reaches a Member by a binary search over the
/// table. The row holds no position of its own: inspection reports every row in
/// the order of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BundledAssetInfo<'a> {
    pub(crate) id: AssetId,
    pub(crate) asset_type: Uuid,
    pub(crate) type_version: u32,
    pub(crate) offset: u64,
    pub(crate) storage: Storage,
    pub(crate) name: Option<&'a str>,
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
    pub(crate) fn write(&self, bytes: &mut Vec<u8>) {
        bytes.extend_from_slice(self.asset_type.as_bytes());
        bytes.extend_from_slice(&self.type_version.to_le_bytes());
        bytes.extend_from_slice(&self.offset.to_le_bytes());
        bytes.extend_from_slice(&self.id.to_le_bytes());
        self.storage.write(bytes);
    }

    /// Reads the row at the start of `bytes` and gives it with the bytes that
    /// it occupies.
    pub(crate) fn read(bytes: &[u8]) -> Result<(Self, usize), EntryError> {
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

/// Appends one row of the name table to `bytes`.
///
/// The row records the length of the name in bytes before its text, and a name
/// is ASCII, so that length is the character count.
pub(crate) fn write_name(bytes: &mut Vec<u8>, name: &str, id: AssetId) {
    let len =
        u32::try_from(name.len()).expect("a name of at most MAX_NAME_LEN characters fits a u32");
    bytes.extend_from_slice(&len.to_le_bytes());
    bytes.extend_from_slice(name.as_bytes());
    bytes.extend_from_slice(&id.to_le_bytes());
}

/// Reads the row at the start of `bytes` and gives the name that it holds, the
/// Asset Id that the name reaches, and the bytes that the row occupies.
///
/// The row records the length of the name in bytes, and a name is ASCII, so
/// that length is the character count. The row is refused on that length before
/// its text is read.
pub(crate) fn read_name(bytes: &[u8]) -> Result<(&str, AssetId, usize), NameError> {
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
