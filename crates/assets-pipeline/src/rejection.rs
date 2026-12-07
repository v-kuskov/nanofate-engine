use thiserror::Error;

/// A rule that rejects source geometry.
#[derive(Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum Rejection {
    /// Two models of the content have one name.
    #[error("two models are named {name}")]
    DuplicateModelName {
        /// Name both models use.
        name: String,
    },
    /// A model has more meshes or collision groups than a `u32` index can name.
    #[error("model has more than u32::MAX meshes or collision groups")]
    IndexOverflow,
    /// Two detail objects of one node group have one threshold.
    #[error("two detail objects of node group {mesh} have threshold {threshold}")]
    DuplicateDetailThreshold {
        /// Name of the node group both objects belong to.
        mesh: String,
        /// Threshold both objects use.
        threshold: u8,
    },
    /// A folded detail object has a different transform than its owner.
    #[error("detail object {object} does not share the transform of node group {mesh}")]
    DetailTransformMismatch {
        /// Name of the folded detail object.
        object: String,
        /// Name of the node group the object folds into.
        mesh: String,
    },
    /// A folded detail object has children.
    #[error("detail object {object} has children")]
    DetailHasChildren {
        /// Name of the folded detail object.
        object: String,
    },
    /// A detail level without geometry is not the last level.
    #[error(
        "detail level {threshold} of node group {mesh} has no geometry and is not the last level"
    )]
    EmptyDetailLevel {
        /// Name of the node group the level belongs to.
        mesh: String,
        /// Threshold of the level.
        threshold: u8,
    },
    /// A collision object is a model root.
    #[error("collision object {object} is a model root")]
    CollisionIsRoot {
        /// Name of the collision object.
        object: String,
    },
    /// A collision object has children.
    #[error("collision object {object} has children")]
    CollisionHasChildren {
        /// Name of the collision object.
        object: String,
    },
    /// A collision object has no mesh.
    #[error("collision object {object} has no mesh")]
    CollisionWithoutMesh {
        /// Name of the collision object.
        object: String,
    },
    /// A collision object has no triangles.
    #[error("collision object {object} has no triangles")]
    CollisionWithoutTriangles {
        /// Name of the collision object.
        object: String,
    },
    /// A visible detail level has no triangles.
    #[error("a visible detail level has no triangles")]
    DetailWithoutTriangles,
    /// A primitive names a material the content does not have.
    #[error("a primitive names material {material} and the content has {materials} materials")]
    MaterialIndexOutOfRange {
        /// Material index the primitive names.
        material: u32,
        /// Number of materials the content has.
        materials: usize,
    },
    /// A material names an image the content does not have.
    #[error("a material names image {image} and the content has {images} images")]
    ImageIndexOutOfRange {
        /// Image index the material names.
        image: u32,
        /// Number of images the content has.
        images: usize,
    },
    /// A detail level has a vertex component that is not finite.
    #[error("a detail level has a non-finite vertex component")]
    NonFiniteVertex,
    /// The mesh optimizer rejected the geometry.
    #[error("{0}")]
    Meshopt(String),
    /// The collision hull is not convex.
    #[error("a collision hull is not convex: {0}")]
    HullNotConvex(String),
    /// A collision hull has fewer than four non-coplanar vertices.
    #[error("a collision hull has fewer than four non-coplanar vertices")]
    HullTooFewVertices,
    /// A collision hull has a vertex component that is not finite.
    #[error("a collision hull has a non-finite vertex")]
    HullNonFiniteVertex,
    /// A collision hull has more vertices than a `u16` index can name.
    #[error("a collision hull has more than 65535 vertices")]
    HullVertexOverflow,
    /// A collision hull has more local indices than a `u16` index can name.
    #[error("a collision hull has more than 65535 local indices")]
    HullIndexOverflow,
}
