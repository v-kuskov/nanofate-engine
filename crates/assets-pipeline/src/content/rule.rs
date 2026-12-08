//! The concrete reasons a source could not be read into content.
//!
//! These rules are private: a caller sees one of the generic
//! [`AssetImportError`](crate::AssetImportError) kinds, and the sentence that
//! names the offending data goes to the log.

use gltf::{self, mesh::Mode};
use thiserror::Error;

#[derive(Debug, Error)]
pub(crate) enum ImportRule {
    #[error("failed to read glb: {0}")]
    Glb(gltf::Error),
    #[error("failed to decode image: {0}")]
    Decode(image::ImageError),
    #[error("glb has no scene")]
    NoScene,
    #[error("data URI is not base64-encoded data")]
    InvalidDataUri,
    #[error("buffer {buffer} has no data")]
    BufferMissingData { buffer: usize },
    #[error("buffer {buffer} has {length} bytes and declares {declared}")]
    BufferTooShort {
        buffer: usize,
        length: usize,
        declared: usize,
    },
    #[error("accessor {accessor} has no buffer view and no sparse data")]
    AccessorWithoutData { accessor: usize },
    #[error("accessor {accessor} has an unexpected layout")]
    AccessorLayout { accessor: usize },
    #[error("accessor {accessor} cannot be read")]
    AccessorUnreadable { accessor: usize },
    #[error("accessor {accessor} has {values} values and declares {declared}")]
    AccessorCountMismatch {
        accessor: usize,
        values: usize,
        declared: usize,
    },
    #[error("index accessor {accessor} has component type {component}")]
    IndexComponentType { accessor: usize, component: String },
    #[error("content has more than u32::MAX items")]
    IndexOverflow,
    #[error("primitive has no positions")]
    PrimitiveWithoutPositions,
    #[error("primitive has {normals} normals and {positions} positions")]
    NormalCountMismatch { normals: usize, positions: usize },
    #[error("primitive has a UV set number {set} above 255")]
    UvSetOverflow { set: u32 },
    #[error("primitive has a UV set with a different number of values than positions")]
    UvCountMismatch,
    #[error("primitive has {count} indices and that is not a multiple of three")]
    IndexCountNotTriangles { count: usize },
    #[error("primitive index {index} is outside its {vertices} vertices")]
    IndexOutOfRange { index: u32, vertices: usize },
    #[error("primitive mode {mode:?} is not a triangle list")]
    NonTrianglePrimitive { mode: Mode },
    #[error("glb has no image {selector}")]
    ImageNotFound { selector: String },
}
