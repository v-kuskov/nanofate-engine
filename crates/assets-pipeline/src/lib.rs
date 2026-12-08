//! Imports source content and processes it into runtime assets.

pub mod content;
pub mod processor;

use thiserror::Error;

/// A reason source content could not be loaded.
#[derive(Debug, Error)]
pub enum AssetImportError {
    /// The virtual file system rejected a read.
    #[error(transparent)]
    Vfs(#[from] vfs::VfsError),
    /// A path from the source data is not a valid virtual path.
    #[error(transparent)]
    Path(#[from] vfs::PathError),
    /// The source bytes are not in a format the importer reads.
    #[error("the source is not in a format the importer reads")]
    Unreadable,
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
    /// A value in the content is not finite.
    #[error("a value in the content is not finite")]
    NotFinite,
    /// A count exceeds what the asset can address.
    #[error("a count exceeds what the asset can address")]
    Overflow,
    /// The content asks for something the asset cannot represent.
    #[error("the content asks for something the asset cannot represent")]
    Unsupported,
    /// The content does not satisfy the rules the asset requires.
    #[error("the content does not satisfy the rules the asset requires")]
    InvalidContent,
    /// The asset writer rejected the output.
    #[error("the asset writer rejected the output")]
    Unwritable,
}
