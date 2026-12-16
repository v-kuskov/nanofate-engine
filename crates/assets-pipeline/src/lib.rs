// SPDX-License-Identifier: GPL-3.0-or-later

//! Imports source content and processes it into runtime assets.

#![warn(missing_docs)]

pub mod bundle;
pub mod content;
pub mod cook;
pub mod dependency;
pub mod processor;
pub mod script;
pub mod validation;

mod slang;
mod tool;

use std::io;

use thiserror::Error;

/// A reason source content could not be loaded.
#[derive(Debug, Error)]
pub enum AssetImportError {
    /// A read failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// A path from the source data is not a valid virtual path.
    #[error(transparent)]
    Path(#[from] vfs::PathError),
    /// The source bytes are not in a format the importer reads.
    #[error("the source is not in a format the importer reads")]
    Unreadable,
    /// The source file has an extension the importer does not accept.
    #[error("the source {path} has an extension the importer does not accept")]
    UnsupportedExtension {
        /// The source file that the importer refused.
        path: vfs::VfsPath,
    },
    /// The external tool the importer needs is not present.
    #[error("the media tool is not present")]
    ToolNotPresent,
    /// The source names data it does not carry.
    #[error("the source names data it does not carry")]
    MissingData,
    /// A reference or range lies outside the data it points into.
    #[error("a reference lies outside the data it points into")]
    OutOfBounds,
    /// A value has a shape, size, or type the importer does not accept.
    #[error("a value has a layout the importer does not accept")]
    UnexpectedLayout,
    /// The source uses a feature the importer does not support.
    #[error("the source uses a feature the importer does not support")]
    Unsupported,
    /// The source holds more items than the asset can address.
    #[error("the source holds more items than the asset can address")]
    Overflow,
    /// The assembled content does not satisfy its laws.
    #[error("the content does not satisfy its laws")]
    InvalidContent,
}

/// A reason content could not be packed into an asset.
#[derive(Debug, Error)]
pub enum AssetProcessingError {
    /// The content carries nothing to pack.
    #[error("the content carries nothing to pack")]
    Empty,
    /// No child of the unnamed root of the content carries the base name of the
    /// root to cook.
    #[error("the content has no root that carries the base name {name}")]
    UnknownRoot {
        /// The base name that no root of the content carries.
        name: assets::AssetName,
    },
    /// Two children of the unnamed root of the content carry one base name, so
    /// the name does not select one of them.
    #[error("two roots of the content carry the base name {name}")]
    AmbiguousRoot {
        /// The base name that two roots of the content carry.
        name: assets::AssetName,
    },
    /// A count exceeds what the asset can address.
    #[error("a count exceeds what the asset can address")]
    Overflow,
    /// The compiler rejected the content.
    #[error("the compiler rejected the content")]
    InvalidContent,
    /// The compiler could not start.
    #[error("the compiler is not present")]
    ToolNotPresent,
    /// A value of the content does not decode.
    #[error("a value of the content does not decode")]
    Unreadable,
    /// The settings of a request do not build the processor that owns them.
    #[error(transparent)]
    Settings(Box<processor::SettingsError>),
    /// A Zone of the font processor holds a range text that names no codepoint
    /// and no range of codepoints.
    #[error(
        "the Zone {zone} of the font processor holds the range text {text:?}, which names no codepoint and no range"
    )]
    ZoneRange {
        /// The name of the Zone that the table gives.
        zone: processor::ZoneName,
        /// The range text that the Zone holds.
        text: String,
    },
    /// A Zone of the font processor holds no range text, because the table
    /// gives it the value true.
    #[error("the Zone {zone} of the font processor holds no range text")]
    ZoneMissing {
        /// The name of the Zone that the table gives.
        zone: processor::ZoneName,
    },
    /// The Distance Range of a Glyph falls below two texels.
    #[error(
        "the Glyph U+{codepoint:04X} does not fit the 48 texel cell at size {size}, so its Distance Range is below 2; lower the size"
    )]
    DistanceRange {
        /// The codepoint of the Glyph that does not fit.
        codepoint: u32,
        /// The size in pixels per em that the settings give.
        size: u32,
    },
    /// The Glyphs of the font processor need more Atlas Pages than the 256 array
    /// layers of an Image Asset.
    #[error(
        "the Glyphs of the font need {layers} Atlas Pages, more than the 256 array layers of an Image Asset"
    )]
    LayerLimit {
        /// The number of Atlas Pages that the Glyphs need.
        layers: u32,
    },
    /// The Glyph of the font processor has a field rect larger than an Atlas Page.
    #[error(
        "the Glyph U+{codepoint:04X} has a field rect of {w} by {h} texels, larger than the 1024 texel Atlas Page"
    )]
    RectTooLarge {
        /// The codepoint of the Glyph whose field rect does not fit a page.
        codepoint: u32,
        /// The width of the field rect in texels.
        w: u32,
        /// The height of the field rect in texels.
        h: u32,
    },
}

impl From<processor::SettingsError> for AssetProcessingError {
    fn from(source: processor::SettingsError) -> Self {
        Self::Settings(Box::new(source))
    }
}
