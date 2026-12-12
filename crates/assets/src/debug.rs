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

use crate::AssetId;
use crate::file::{BundleLayout, LayoutError, Part};

/// First eight bytes of every Debug Mode Asset.
pub const MAGIC: [u8; 8] = *b"DCDEBUG\0";

/// Bytes of the header of a Debug Mode Asset: the magic, the Asset Type Id, and
/// the payload version.
pub const HEADER_LEN: usize = 8 + 16 + 4;

/// Name of the file that holds the Name Index of a Debug Bundle.
pub const INDEX_FILE: &str = "index.toml";

/// The files that the Debug Bundle of one Bundle Config holds: one Debug Mode
/// Asset per Member, named by its Asset Id, and the Name Index.
///
/// The constructor owns the invariants that the two forms share, because it
/// builds the [BundleLayout] of the same parts: one part per Asset Id, one part
/// per name, and a name of ASCII characters. The Debug Mode Assets ascend by the
/// Asset Id of their Member, and the Name Index ascends by name, so the order in
/// which the parts arrive does not reach the bytes.
#[derive(Debug)]
pub struct DebugBundleLayout {
    layout: BundleLayout,
}

impl DebugBundleLayout {
    /// Builds the layout of the Debug Bundle of `parts`.
    ///
    /// # Errors
    ///
    /// Returns the [LayoutError] that the same parts give the layout of a
    /// Bundle.
    pub fn new(parts: impl IntoIterator<Item = (AssetId, Part)>) -> Result<Self, LayoutError> {
        Ok(Self {
            layout: BundleLayout::new(parts)?,
        })
    }

    /// Returns every file of the bundle, as its name and its bytes.
    ///
    /// The Debug Mode Assets come first, ascending by the Asset Id of the Member
    /// that each holds, and the Name Index comes last.
    pub fn files(&self) -> impl Iterator<Item = (String, Vec<u8>)> + '_ {
        let members = self
            .layout
            .parts()
            .iter()
            .map(|(id, part)| (id.to_string(), asset(part)));
        let index = (String::from(INDEX_FILE), self.index());
        members.chain(std::iter::once(index))
    }

    /// Returns the bytes of the Name Index: one row per name, ascending by name,
    /// which gives the Asset Id that the name reaches as 32 lowercase hex
    /// characters.
    fn index(&self) -> Vec<u8> {
        let mut names: Vec<(&str, AssetId)> = self
            .layout
            .parts()
            .iter()
            .filter_map(|(id, part)| part.name().map(|name| (name, *id)))
            .collect();
        names.sort_by(|left, right| left.0.cmp(right.0));

        let mut text = String::new();
        for (name, id) in names {
            text.push_str(&key(name));
            text.push_str(" = \"");
            text.push_str(&id.to_string());
            text.push_str("\"\n");
        }
        text.into_bytes()
    }
}

/// Returns the bytes of the Debug Mode Asset that holds `part`.
fn asset(part: &Part) -> Vec<u8> {
    let payload = part.payload();
    let mut bytes = Vec::with_capacity(HEADER_LEN + payload.len());
    bytes.extend_from_slice(&MAGIC);
    bytes.extend_from_slice(part.asset_type().as_bytes());
    bytes.extend_from_slice(&part.type_version().to_le_bytes());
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
