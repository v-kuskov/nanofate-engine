//! The concrete reasons geometry content could not be packed.
//!
//! These rules are private: a caller sees one of the generic
//! [`AssetProcessingError`](crate::AssetProcessingError) kinds, and the
//! sentence that names the offending entry goes to the log.

use thiserror::Error;

#[derive(Debug, Error)]
pub(super) enum ProcessingRule {
    #[error("two models are named {name}")]
    DuplicateModelName { name: String },
    #[error("two detail objects of node group {mesh} have threshold {threshold}")]
    DuplicateDetailThreshold { mesh: String, threshold: u8 },
    #[error("detail object {object} does not share the transform of node group {mesh}")]
    DetailTransformMismatch { object: String, mesh: String },
    #[error("detail object {object} has children")]
    DetailHasChildren { object: String },
    #[error(
        "detail level {threshold} of node group {mesh} has no geometry and is not the last level"
    )]
    EmptyDetailLevel { mesh: String, threshold: u8 },
    #[error("collision object {object} is a model root")]
    CollisionIsRoot { object: String },
    #[error("collision object {object} has children")]
    CollisionHasChildren { object: String },
    #[error("collision object {object} has no mesh")]
    CollisionWithoutMesh { object: String },
    #[error("collision object {object} has no triangles")]
    CollisionWithoutTriangles { object: String },
    #[error("a detail level has a non-finite vertex component")]
    NonFiniteVertex,
    #[error("{0}")]
    Meshopt(String),
    #[error("a collision hull is not convex: {0}")]
    HullNotConvex(String),
    #[error("a collision hull has fewer than four non-coplanar vertices")]
    HullTooFewVertices,
    #[error("a collision hull has a non-finite vertex")]
    HullNonFiniteVertex,
    #[error("a collision hull has more than 65535 vertices")]
    HullVertexOverflow,
    #[error("a collision hull has more than 65535 local indices")]
    HullIndexOverflow,
    #[error("a stream index {value} does not fit in u32")]
    StreamOverflow { value: usize },
}
