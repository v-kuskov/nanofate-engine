// SPDX-License-Identifier: GPL-3.0-or-later

//! Typed and versioned asset payloads, the Bundle that holds them, and the
//! Asset Ref that a payload stores.

#![warn(missing_docs)]

mod asset_ref;
mod audio;
mod bundle;
mod collection;
pub mod debug;
pub mod file;
mod font;
mod identity;
mod image;
mod model;
mod shader;
mod tree;

use speedy::{LittleEndian, Readable, Writable};
use uuid::Uuid;

pub use asset_ref::*;
pub use audio::*;
pub use bundle::*;
pub use collection::*;
pub use font::*;
pub use identity::*;
pub use image::*;
pub use model::*;
pub use shader::*;
pub use tree::*;

/// How a Bundle stores the payload of one asset.
///
/// An asset type names one choice for its payloads, and a caller asks for that
/// choice or for another one. One asset type therefore reaches a Bundle
/// compressed and another file as it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    /// The payload lies in the file as the serializer wrote it.
    Stored,
    /// The payload lies in the file as one zstd frame at `level`.
    ///
    /// The level is part of the constant, because the same input must give the
    /// same bytes.
    Zstd {
        /// Compression level that the writer passes to the zstd encoder.
        level: i32,
    },
}

/// A payload of the asset system.
///
/// The type identifier and the layout version name the payload, so a stored
/// file of another type or version is told apart from the payload it holds.
pub trait Asset: for<'a> Readable<'a, LittleEndian> + Writable<LittleEndian> {
    /// Unique identifier of the asset type.
    const TYPE: Uuid;
    /// Layout version of the stored payload.
    const VERSION: u32;
    /// How a Bundle stores the payload of this type.
    ///
    /// The writer uses this constant unless its caller asks for another
    /// storage. The reader takes the method from the entry, so it never
    /// compares the two and a mismatch is not an error.
    const COMPRESSION: Compression = Compression::Stored;
}

/// The name of a Member of a Bundle, or of a root of the content that it came
/// from.
///
/// The type says what the text is, so an error carries a name without carrying a
/// bare String. A name that the name table cannot record arrives as one of these
/// too, so that the error can name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetName(String);

impl AssetName {
    /// Returns a AssetName of `text`.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Returns the text of the AssetName.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for AssetName {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl PartialEq<str> for AssetName {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl From<String> for AssetName {
    fn from(text: String) -> Self {
        Self(text)
    }
}

impl From<&str> for AssetName {
    fn from(text: &str) -> Self {
        Self(text.to_owned())
    }
}
