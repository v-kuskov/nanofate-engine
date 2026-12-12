// SPDX-License-Identifier: GPL-3.0-or-later

//! The Debug Bundle: one Debug Mode Asset per Member, and the Name Index that
//! gives every name the Asset Id of the Member that it reaches.
//!
//! A Debug Mode Asset starts with the magic, the Asset Type Id, and the payload
//! version, and the payload follows as its processor wrote it: no compression and
//! no padding. The magic is not the magic of a Bundle, so each form refuses the
//! other at its first byte.
//!
//! The Name Index holds names alone. The type of a Member comes from the header
//! of its Debug Mode Asset, so the index never repeats it.

use thiserror::Error;
use uuid::Uuid;
use vfs::{Vfs, VfsPath};

use crate::AssetId;
use crate::file::{BundleLayout, CookedAssetData, LayoutError, NameTable};

/// First eight bytes of every Debug Mode Asset.
pub const MAGIC: [u8; 8] = *b"DCDEBUG\0";

/// Bytes of the Asset Type Id that the header of a Debug Mode Asset holds.
const TYPE_ID_LEN: usize = 16;

/// Bytes of the header of a Debug Mode Asset: the magic, the Asset Type Id, and
/// the payload version.
pub const HEADER_LEN: usize = 8 + 16 + 4;

/// Name of the file that holds the Name Index of a Debug Bundle.
pub const INDEX_FILE: &str = "index.toml";

/// The files that the Debug Bundle of one Bundle Config holds: one Debug Mode
/// Asset per Member, named by its Asset Id, and the Name Index.
///
/// The constructor owns the invariants that the two forms share, because it
/// builds the [BundleLayout] of the same payloads: one payload per Asset Id,
/// one payload per name, and a name of ASCII characters. The Debug Mode Assets
/// ascend by the Asset Id of their Member, and the Name Index ascends by name,
/// so the order in which the payloads arrive does not reach the bytes.
#[derive(Debug)]
pub struct DebugBundleLayout {
    layout: BundleLayout,
    names: NameTable,
}

impl DebugBundleLayout {
    /// Builds the layout of the Debug Bundle of `data`.
    ///
    /// # Errors
    ///
    /// Returns the [LayoutError] that the same payloads give the layout of a
    /// Bundle.
    pub fn new(
        data: impl IntoIterator<Item = (AssetId, CookedAssetData)>,
    ) -> Result<Self, LayoutError> {
        Self::with_names(data, std::iter::empty())
    }

    /// Builds the layout of the Debug Bundle of `data`, whose Name Index also
    /// names the Members of `kept`.
    ///
    /// A Member that a cook kept holds no payload, because the last cook wrote
    /// its Debug Mode Asset, so `kept` gives the name that the Name Index
    /// reaches it by. A name of `kept` follows the rules of every other name,
    /// so the index names one Member once.
    ///
    /// # Errors
    ///
    /// Returns the [LayoutError] that the same payloads give the layout of a
    /// Bundle, and the one that `kept` gives it too.
    pub fn with_names(
        data: impl IntoIterator<Item = (AssetId, CookedAssetData)>,
        kept: impl IntoIterator<Item = (String, AssetId)>,
    ) -> Result<Self, LayoutError> {
        let layout = BundleLayout::new(data)?;
        let names = NameTable::of(
            layout
                .data()
                .iter()
                .filter_map(|(id, cooked)| cooked.name().map(|name| (String::from(name), *id)))
                .chain(kept),
        )?;
        Ok(Self { layout, names })
    }

    /// Returns every file of the bundle, as its name and its bytes.
    ///
    /// The Debug Mode Assets come first, ascending by the Asset Id of the Member
    /// that each holds, and the Name Index comes last.
    pub fn files(&self) -> impl Iterator<Item = (String, Vec<u8>)> + '_ {
        let members = self
            .layout
            .data()
            .iter()
            .map(|(id, cooked)| (id.to_string(), asset(cooked)));
        let index = (String::from(INDEX_FILE), self.index());
        members.chain(std::iter::once(index))
    }

    /// Returns the bytes of the Name Index: one row per name, ascending by name,
    /// which gives the Asset Id that the name reaches as 32 lowercase hex
    /// characters.
    fn index(&self) -> Vec<u8> {
        let mut text = String::new();
        for (name, id) in self.names.rows() {
            text.push_str(&key(name));
            text.push_str(" = \"");
            text.push_str(&id.to_string());
            text.push_str("\"\n");
        }
        text.into_bytes()
    }
}

/// Returns the path of the Name Index of the Debug Bundle at `directory`.
///
/// # Errors
///
/// Returns a [vfs::PathError] when the path does not name a virtual path.
pub fn index_path(directory: &VfsPath) -> Result<VfsPath, vfs::PathError> {
    entry(directory, INDEX_FILE)
}

/// Returns whether `directory` holds a Debug Bundle, which it does when its Name
/// Index reads.
///
/// A cook writes the Name Index after every Debug Mode Asset of the bundle, so a
/// directory that a sweep left empty holds no Debug Bundle that a reader serves.
#[must_use]
pub fn holds(vfs: &Vfs, directory: &VfsPath) -> bool {
    index_path(directory).is_ok_and(|index| vfs.load(&index).is_ok())
}

/// Returns whether `name` is the name of a Debug Mode Asset, which is the
/// Asset Id of its Member as 32 lowercase hex characters.
///
/// The Name Index and the Bundle Record lie beside the Debug Mode Assets, and
/// neither is named by an Asset Id, so this rule tells a Debug Mode Asset from
/// every other file of a Debug Bundle.
#[must_use]
pub fn names_member(name: &str) -> bool {
    AssetId::from_hex(name).is_some()
}

/// Returns the path of the file that `name` gives inside the Debug Bundle at
/// `directory`.
///
/// # Errors
///
/// Returns a [vfs::PathError] when the path does not name a virtual path.
pub(crate) fn entry(directory: &VfsPath, name: &str) -> Result<VfsPath, vfs::PathError> {
    let path = if directory.as_str() == "/" {
        format!("/{name}")
    } else {
        format!("{directory}/{name}")
    };
    VfsPath::new(path)
}

/// Returns the Asset Type Id and the payload version that the header of a Debug
/// Mode Asset names.
///
/// # Errors
///
/// Returns a [HeaderError] when `bytes` end before the header does, or when they
/// do not start with the magic of a Debug Mode Asset.
pub(crate) fn header(bytes: &[u8]) -> Result<(Uuid, u32), HeaderError> {
    let magic = bytes.get(..MAGIC.len()).ok_or(HeaderError::Truncated)?;
    if magic != MAGIC {
        return Err(HeaderError::BadMagic);
    }

    let asset_type = bytes
        .get(MAGIC.len()..MAGIC.len() + TYPE_ID_LEN)
        .ok_or(HeaderError::Truncated)?;
    let version = bytes
        .get(MAGIC.len() + TYPE_ID_LEN..HEADER_LEN)
        .ok_or(HeaderError::Truncated)?;
    Ok((
        Uuid::from_bytes(
            asset_type
                .try_into()
                .expect("the slice holds the bytes of an Asset Type Id"),
        ),
        u32::from_le_bytes(
            version
                .try_into()
                .expect("the slice holds the bytes of a payload version"),
        ),
    ))
}

/// Why the bytes of a file hold no header of a Debug Mode Asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum HeaderError {
    /// The file ends before its header does.
    #[error("the file ends before its header does")]
    Truncated,
    /// The first bytes of the file are not the magic of a Debug Mode Asset.
    #[error("the first bytes of the file are not the magic of a Debug Mode Asset")]
    BadMagic,
}

/// Returns the bytes of the Debug Mode Asset that holds `cooked`.
fn asset(cooked: &CookedAssetData) -> Vec<u8> {
    let payload = cooked.payload();
    let mut bytes = Vec::with_capacity(HEADER_LEN + payload.len());
    bytes.extend_from_slice(&MAGIC);
    bytes.extend_from_slice(cooked.asset_type().as_bytes());
    bytes.extend_from_slice(&cooked.type_version().to_le_bytes());
    bytes.extend_from_slice(payload);
    bytes
}

/// Returns `name` as a key of the Name Index, which is a basic string of TOML.
fn key(name: &str) -> String {
    let mut key = String::with_capacity(name.len() + 2);
    key.push('"');
    for character in name.chars() {
        match character {
            '"' => key.push_str("\\\""),
            '\\' => key.push_str("\\\\"),
            '\n' => key.push_str("\\n"),
            '\r' => key.push_str("\\r"),
            '\t' => key.push_str("\\t"),
            character if character.is_ascii_control() => {
                key.push_str(&format!("\\u{:04X}", u32::from(character)));
            }
            character => key.push(character),
        }
    }
    key.push('"');
    key
}
