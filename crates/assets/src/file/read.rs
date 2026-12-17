// SPDX-License-Identifier: GPL-3.0-or-later

//! The reader of a Bundle: validates its structure and decodes one Member at a
//! time.

use std::io;

use thiserror::Error;
use uuid::Uuid;
use vfs::VfsPath;

use super::format::{
    BundledAssetInfo, ENTRY_HEAD_LEN, MAX_NAME_LEN, Storage, TRAILER_LEN, Trailer, align_up,
    read_name,
};
use crate::identity::ID_LEN;
use crate::{Asset, AssetId, AssetRef, BlobHash, blob_hash};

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
        let trailer = Trailer::read(bytes)?;
        let table_offset = trailer.table_offset;
        let table_size = trailer.table_size;
        let count = trailer.count;
        let names_offset = trailer.names_offset;
        let names_size = trailer.names_size;
        let name_count = trailer.name_count;

        let table_end = table_offset
            .checked_add(table_size)
            .ok_or(OpenError::Truncated)?;
        if names_offset != align_up(table_end) {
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
            let (entry, used) = BundledAssetInfo::read(&table[at..], index)?;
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
            let (name, id, used) = read_name(&names[at..], index)?;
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

    /// Returns the hash of the payload of the Member `id`, as its processor
    /// wrote it and before any storage compressed it, or `None` when the file
    /// holds no Member of that Asset Id or its payload does not read.
    ///
    /// The two forms of a Bundle store one payload differently, so the hash of
    /// the bytes that the processor wrote is the one value that tells a Member
    /// that two forms agree on from one that they do not.
    #[must_use]
    pub fn payload_hash(&self, id: AssetId) -> Option<BlobHash> {
        let entry = &self.members[index_of(&self.members, id)?];
        payload_hash_of(self.bytes, entry.offset, entry.storage)
    }

    /// Returns the Asset Ref of the Member of the asset type `A` that `name`
    /// reaches, or `None` when the name table holds no such name or the Member
    /// that it holds is of another asset type.
    ///
    /// The ref carries `A`, so [`AssetFile::load`] decodes the Member that the
    /// ref names with no type argument at the call site. The lookup decodes no
    /// payload.
    #[must_use]
    pub fn find<A: Asset>(&self, name: &str) -> Option<AssetRef<A>> {
        let index = self.names.binary_search_by(|row| row.name.cmp(name)).ok()?;
        let member = &self.members[self.names[index].member];
        AssetRef::of_type(member.asset_type, member.id)
    }

    /// Decodes the Member that `reference` names.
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
    pub fn load<A: Asset>(&self, reference: AssetRef<A>) -> Result<A, DecodeError> {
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
        decode_payload(self.bytes, entry.offset, entry.storage)
    }
}

/// Returns the hash of the payload at `offset` of `bytes`, as its processor
/// wrote it and before `storage` compressed it, or `None` when a compressed
/// frame does not decode to the size that `storage` records.
pub(crate) fn payload_hash_of(bytes: &[u8], offset: u64, storage: Storage) -> Option<BlobHash> {
    let start = offset as usize;
    match storage {
        Storage::Stored { size } => Some(blob_hash(&bytes[start..start + size as usize])),
        Storage::Zstd {
            uncompressed,
            compressed,
        } => {
            let frame = &bytes[start..start + compressed as usize];
            let payload = zstd::bulk::decompress(frame, uncompressed as usize).ok()?;
            (payload.len() as u64 == uncompressed).then(|| blob_hash(&payload))
        }
    }
}

/// Decodes the payload at `offset` of `bytes` as the asset type `A`.
///
/// The caller passes the storage of an entry that [agrees] accepted, so this
/// function reads the payload and trusts nothing else about the entry. A stored
/// payload decodes straight out of `bytes`, so no buffer holds a second copy of
/// it. A compressed payload decodes out of the buffer that holds the
/// decompressed frame.
///
/// # Errors
///
/// Returns a [DecodeError] when the payload does not decode as `A`, or when the
/// frame of a compressed payload does not hold the size that the storage
/// records.
pub(crate) fn decode_payload<A: Asset>(
    bytes: &[u8],
    offset: u64,
    storage: Storage,
) -> Result<A, DecodeError> {
    let start = offset as usize;
    match storage {
        Storage::Stored { size } => {
            let payload = &bytes[start..start + size as usize];
            A::read_from_buffer_copying_data(payload).map_err(DecodeError::Payload)
        }
        Storage::Zstd {
            uncompressed,
            compressed,
        } => {
            let frame = &bytes[start..start + compressed as usize];
            let payload =
                zstd::bulk::decompress(frame, uncompressed as usize).map_err(DecodeError::Frame)?;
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
    reference: AssetRef<A>,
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

/// Returns the index of the entry that `id` names.
///
/// The payload table ascends by Asset Id, so the search is a binary search over
/// every entry of it and no entry holds a position of its own.
fn index_of(entries: &[BundledAssetInfo<'_>], id: AssetId) -> Option<usize> {
    entries.binary_search_by_key(&id, |entry| entry.id).ok()
}

/// One row of the name table: the name that reaches an entry, and the position
/// of that entry in the payload table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Named<'a> {
    name: &'a str,
    member: usize,
}

/// Why a file is not a Bundle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OpenError {
    /// The file ends before its trailer, or the tables that its trailer gives do
    /// not follow one another on the boundaries that the format gives, or they
    /// do not end at the trailer.
    #[error("the file ends before its trailer and table")]
    Truncated,
    /// The file does not end with the magic of a Bundle.
    #[error("the file does not end with the magic of a Bundle")]
    BadMagic,
    /// The file holds a format version that this crate does not read.
    #[error("the file holds asset format version {found}")]
    FormatVersion {
        /// Format version that the file records.
        found: u32,
    },
    /// The table does not hold exactly the entry count that the trailer gives.
    #[error("the table does not hold the entry count")]
    TableSize,
    /// The payload of the entry at `index` leaves the data region.
    #[error("the payload of entry {index} leaves the data region")]
    PayloadRange {
        /// Entry whose payload leaves the data region.
        index: u32,
    },
    /// The payload of the entry at `index` starts before the payload before it
    /// ends.
    #[error("the payload of entry {index} overlaps the payload before it")]
    Overlap {
        /// Entry whose payload starts before the payload before it ends.
        index: u32,
    },
    /// The entry at `index` names a storage that this crate does not know.
    #[error("entry {index} names unknown storage tag {tag}")]
    Storage {
        /// Entry that names the storage.
        index: u32,
        /// Storage tag that the entry names.
        tag: u8,
    },
    /// The entry at `index` does not ascend by Asset Id above the entry before
    /// it, so the table does not hold the order that the writer produces.
    #[error("entry {index} does not ascend by asset id above the entry before it")]
    Order {
        /// Entry that does not ascend.
        index: u32,
    },
    /// The name at `index` does not ascend by name above the name before it, so
    /// the table does not hold the order that the writer produces.
    #[error("name {index} does not ascend by name above the name before it")]
    NameOrder {
        /// Name that does not ascend.
        index: u32,
    },
    /// The name at `index` is not ASCII.
    #[error("name {index} is not ASCII")]
    NameText {
        /// Name that is not ASCII.
        index: u32,
    },
    /// The name at `index` records more characters than a Bundle records.
    #[error(
        "name {index} holds {len} characters, and a Bundle records a name of at most {MAX_NAME_LEN} characters"
    )]
    NameLength {
        /// Name that records more characters than a Bundle records.
        index: u32,
        /// Characters that the name records, which are also its bytes, because
        /// a name is ASCII.
        len: usize,
    },
    /// The name at `index` reaches an Asset Id that the payload table does not
    /// hold.
    #[error("name {index} reaches an asset id that the payload table does not hold")]
    NameEntry {
        /// Name that reaches no entry.
        index: u32,
    },
}

/// Why an entry did not decode.
#[derive(Debug, Error)]
pub enum DecodeError {
    /// The file holds no entry that answers to the Asset Id.
    #[error("the file holds no entry with asset id {id}")]
    Id {
        /// Asset Id that the file does not hold.
        id: AssetId,
    },
    /// The Asset Ref holds another Asset Type Id than the one of the asset
    /// asked for.
    #[error("the ref holds asset type {found}, and it was read as asset type {expected}")]
    RefType {
        /// Asset Type Id of the asset that the ref was read as.
        expected: Uuid,
        /// Asset Type Id that the ref holds.
        found: Uuid,
    },
    /// The Asset Ref and the entry that it reaches hold different Asset Type
    /// Ids.
    #[error(
        "the ref holds asset type {reference}, and the entry that it reaches holds asset type {entry}"
    )]
    RefEntry {
        /// Asset Type Id that the ref holds.
        reference: Uuid,
        /// Asset Type Id that the entry that the ref reaches holds.
        entry: Uuid,
    },
    /// The entry that the ref reaches holds another version of the type than
    /// the one asked for.
    #[error("the read asks for type version {expected}, and the entry holds type version {found}")]
    TypeVersion {
        /// Type version that the read asked for.
        expected: u32,
        /// Type version that the entry holds.
        found: u32,
    },
    /// The payload is not one zstd frame that decodes.
    #[error("the payload is not a zstd frame: {0}")]
    Frame(#[source] io::Error),
    /// The zstd frame decodes to another size than the entry records.
    #[error("the zstd frame decodes to {decoded} bytes, not the {recorded} that the entry records")]
    UncompressedSize {
        /// Uncompressed size that the entry records.
        recorded: u64,
        /// Size that the frame decodes to.
        decoded: u64,
    },
    /// The payload does not decode as the type asked for.
    #[error("the payload does not decode: {0}")]
    Payload(#[source] speedy::Error),
    /// The VFS gave no bytes for the Debug Mode Asset that holds the Member.
    #[error("the Debug Mode Asset {path} does not read: {source}")]
    Read {
        /// The path of the Debug Mode Asset.
        path: VfsPath,
        /// The reason that the VFS gave no bytes.
        #[source]
        source: io::Error,
    },
    /// The bytes of the Debug Mode Asset hold no header of a Debug Mode Asset.
    #[error("the file {path} is not a Debug Mode Asset: {reason}")]
    Header {
        /// The path of the file.
        path: VfsPath,
        /// The reason that the bytes hold no header of a Debug Mode Asset.
        #[source]
        reason: crate::debug::HeaderError,
    },
}
