// SPDX-License-Identifier: GPL-3.0-or-later

//! The layout of a Bundle and the writer that turns it into bytes.

use thiserror::Error;

use super::format::{
    BundledAssetInfo, CookedAssetData, MAX_NAME_LEN, Trailer, align_up, write_name,
};
use crate::{AssetId, AssetName};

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

        let trailer = Trailer {
            table_offset,
            table_size,
            count: entries.len() as u32,
            names_offset,
            names_size,
            name_count,
        };
        trailer.write(&mut bytes);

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
                return Err(LayoutError::NameText {
                    name: AssetName::new(name.clone()),
                });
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
            write_name(&mut table, name, *id);
        }
        table
    }
}

/// Why payloads do not form the layout of a Bundle.
#[derive(Debug, Error)]
pub enum LayoutError {
    /// Two payloads carry one Asset Id, so the payload table would hold two
    /// rows for one id.
    #[error("two entries carry the asset id {id}")]
    AssetId {
        /// The Asset Id that both payloads carry.
        id: AssetId,
    },
    /// Two payloads carry one name, so the name table would hold two rows for
    /// one name.
    #[error("two entries carry the name {name}")]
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
    #[error("the name {name} is not ASCII")]
    NameText {
        /// The name that holds a character that is not ASCII.
        name: AssetName,
    },
    /// A name holds more characters than a Bundle records, so the writer cannot
    /// record the name.
    #[error(
        "a name holds {len} characters, and a Bundle records a name of at most {limit} characters"
    )]
    NameLength {
        /// Characters that the name holds, which are also its bytes, because a
        /// name is ASCII.
        len: usize,
        /// Most characters that a Bundle records for a name.
        limit: usize,
    },
}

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
    let len = align_up(bytes.len() as u64) as usize;
    bytes.resize(len, 0);
}
