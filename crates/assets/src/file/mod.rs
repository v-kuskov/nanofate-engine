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
//! A name gives back the Asset Ref of a Member of the asked asset type, and a
//! ref loads the payload that it names, so one name has one path to a payload
//! and a reference stays inside the Bundle that holds it.
//!
//! [`BundleLayout`] owns the two invariants of the file: one entry per Asset
//! Id, and one entry per name. Its constructor refuses a set of payloads that
//! breaks either, so the writer takes a layout that it cannot refuse.
//!
//! [`AssetFile::members`] reports what the two tables say about every Member
//! without decoding a payload, so it also answers for a file whose payloads do
//! not decode.

mod format;
mod read;
mod write;

pub use format::{
    ALIGNMENT, BundledAssetInfo, CookedAssetData, EXTENSION, FORMAT_VERSION, MAGIC, MAX_NAME_LEN,
    PackError, Storage, TRAILER_LEN,
};
pub use read::{AssetFile, DecodeError, OpenError};
pub use write::{BundleLayout, LayoutError};

pub(crate) use read::{agrees, decode_payload, payload_hash_of};
pub(crate) use write::NameTable;
