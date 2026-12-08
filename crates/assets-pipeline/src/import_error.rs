use thiserror::Error;

use crate::content::GeometryContentError;

/// A primitive mode the import does not support.
#[derive(Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum PrimitiveMode {
    /// Point primitives.
    #[error("points")]
    Points,
    /// Line-list primitives.
    #[error("lines")]
    Lines,
    /// Line-loop primitives.
    #[error("line loops")]
    LineLoops,
    /// Line-strip primitives.
    #[error("line strips")]
    LineStrips,
    /// Triangle-strip primitives.
    #[error("triangle strips")]
    TriangleStrips,
    /// Triangle-fan primitives.
    #[error("triangle fans")]
    TriangleFans,
}

/// A reason a source file could not be read into content.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ImportError {
    /// The virtual file system rejected a read.
    #[error(transparent)]
    Vfs(#[from] vfs::VfsError),
    /// A path from the source data is not a valid virtual path.
    #[error(transparent)]
    Path(#[from] vfs::PathError),
    /// The source file is malformed.
    #[error("failed to read glb: {0}")]
    Glb(#[from] gltf::Error),
    /// A data URI is not base64-encoded data.
    #[error("data URI is not base64-encoded data")]
    InvalidDataUri,
    /// The source file has no scene.
    #[error("glb has no scene")]
    NoScene,
    /// A buffer the source declares cannot be read.
    #[error("buffer {buffer} has no data")]
    BufferMissingData {
        /// Index of the buffer.
        buffer: usize,
    },
    /// A buffer is shorter than its declared length.
    #[error("buffer {buffer} has {length} bytes and declares {declared}")]
    BufferTooShort {
        /// Index of the buffer.
        buffer: usize,
        /// Number of bytes the source carries.
        length: usize,
        /// Number of bytes the buffer declares.
        declared: usize,
    },
    /// An accessor has neither a buffer view nor sparse data.
    #[error("accessor {accessor} has no buffer view and no sparse data")]
    AccessorWithoutData {
        /// Index of the accessor.
        accessor: usize,
    },
    /// An accessor item size differs from the requested type.
    #[error("accessor {accessor} has an unexpected layout")]
    AccessorLayout {
        /// Index of the accessor.
        accessor: usize,
    },
    /// An accessor cannot be read through its buffer view.
    #[error("accessor {accessor} cannot be read")]
    AccessorUnreadable {
        /// Index of the accessor.
        accessor: usize,
    },
    /// An accessor holds a different number of values than it declares.
    #[error("accessor {accessor} has {values} values and declares {declared}")]
    AccessorCountMismatch {
        /// Index of the accessor.
        accessor: usize,
        /// Number of values the accessor holds.
        values: usize,
        /// Number of values the accessor declares.
        declared: usize,
    },
    /// An index accessor has a component type that is not `u8`, `u16`, or `u32`.
    #[error("index accessor {accessor} has component type {component}")]
    IndexComponentType {
        /// Index of the accessor.
        accessor: usize,
        /// Component type the accessor declares.
        component: String,
    },
    /// The content has more items than a `u32` index can name.
    #[error("content has more than u32::MAX items")]
    IndexOverflow,
    /// A primitive has no positions.
    #[error("primitive has no positions")]
    PrimitiveWithoutPositions,
    /// A primitive has a different number of normals than positions.
    #[error("primitive has {normals} normals and {positions} positions")]
    NormalCountMismatch {
        /// Number of normals the primitive has.
        normals: usize,
        /// Number of positions the primitive has.
        positions: usize,
    },
    /// A primitive has a UV set number above `u8::MAX`.
    #[error("primitive has a UV set number {set} above 255")]
    UvSetOverflow {
        /// Set number the source declares.
        set: u32,
    },
    /// A primitive has a different number of UVs than positions.
    #[error("primitive has a UV set with a different number of values than positions")]
    UvCountMismatch,
    /// A primitive index count is not a multiple of three.
    #[error("primitive has {count} indices and that is not a multiple of three")]
    IndexCountNotTriangles {
        /// Number of indices the primitive has.
        count: usize,
    },
    /// A primitive index names a vertex the primitive does not have.
    #[error("primitive index {index} is outside its {vertices} vertices")]
    IndexOutOfRange {
        /// Index the primitive names.
        index: u32,
        /// Number of vertices the primitive has.
        vertices: usize,
    },
    /// A primitive is not a triangle list.
    #[error("primitive mode {0} is not a triangle list")]
    NonTrianglePrimitive(PrimitiveMode),
    /// The content does not satisfy its laws.
    #[error("invalid content: {0}")]
    GeometryContent(#[from] GeometryContentError),
}
