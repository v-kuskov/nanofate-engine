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
}

impl From<processor::SettingsError> for AssetProcessingError {
    fn from(source: processor::SettingsError) -> Self {
        Self::Settings(Box::new(source))
    }
}
