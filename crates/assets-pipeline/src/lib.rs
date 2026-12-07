//! Imports source content and processes it into runtime assets.

mod import_error;
mod rejection;

pub mod content;
pub mod processor;
pub mod slang;

pub use import_error::{ImportError, PrimitiveMode};
pub use rejection::Rejection;

use thiserror::Error;

use crate::slang::SlangError;

/// A reason source content could not be loaded.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum AssetImportError {
    /// The virtual file system rejected a read.
    #[error(transparent)]
    Vfs(#[from] vfs::VfsError),
    /// A path from the source data is not a valid virtual path.
    #[error(transparent)]
    Path(#[from] vfs::PathError),
    /// The image bytes are not a supported image.
    #[error("failed to decode image: {0}")]
    Decode(#[from] image::ImageError),
    /// The glTF file is malformed.
    #[error("failed to read glb: {0}")]
    Glb(#[from] gltf::Error),
    /// The glTF file has no image the selector names.
    #[error("glb has no image {0}")]
    ImageNotFound(String),
    /// The image data the glTF file names is not in the file.
    #[error("glb image {0} has no data")]
    ImageDataMissing(String),
    /// A glTF buffer view reaches outside its buffer.
    #[error("glb data is out of bounds")]
    DataOutOfBounds,
    /// A data URI is not base64-encoded image data.
    #[error("glb data URI is not base64 image data")]
    InvalidDataUri,
    /// A data URI carries malformed base64.
    #[error("failed to decode glb data URI: {0}")]
    Base64(#[from] base64::DecodeError),
    /// A shader source name does not resolve to a file in the source root.
    #[error("{0}")]
    Shader(String),
}

/// A reason source content could not be processed into an asset.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum AssetPipelineError {
    /// The source image has a zero width or height.
    #[error("image has a zero extent")]
    EmptyImage,
    /// The DDS header could not describe the processed image.
    #[error(transparent)]
    Dds(#[from] ddsfile::Error),
    /// The geometry content is not valid asset geometry.
    #[error("invalid geometry content: {0}")]
    Geometry(#[from] Rejection),
    /// The shader compiler produced no module.
    #[error(transparent)]
    Slang(#[from] SlangError),
}
