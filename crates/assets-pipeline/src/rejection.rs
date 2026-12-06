//! Rules that reject source geometry.

use thiserror::Error;

/// A glTF feature the import does not support.
#[derive(Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum UnsupportedFeature {
    /// The source has a skin.
    #[error("skins")]
    Skins,
    /// The source has an animation.
    #[error("animations")]
    Animations,
    /// The source uses the `KHR_texture_transform` extension.
    #[error("KHR_texture_transform")]
    TextureTransform,
    /// The source has morph targets.
    #[error("morph targets")]
    MorphTargets,
    /// A primitive is not a triangle list.
    #[error("{0}")]
    PrimitiveMode(PrimitiveMode),
    /// A primitive has a second UV set.
    #[error("a second UV set")]
    SecondUvSet,
    /// A primitive has a normal map without UV set 0.
    #[error("a normal map without UV set 0")]
    NormalMapWithoutUvs,
    /// A node has a zero scale component.
    #[error("zero scale")]
    ZeroScale,
    /// A node matrix has shear.
    #[error("node matrix shear")]
    MatrixShear,
}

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

/// A rule that rejects source geometry.
#[derive(Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum Rejection {
    /// The file has no scene to import.
    #[error("glb has no scene")]
    NoScene,
    /// Two models of the file have one name.
    #[error("two models are named {name}")]
    DuplicateModelName {
        /// Name both models use.
        name: String,
    },
    /// A buffer declares binary data the file does not carry.
    #[error("buffer {buffer} has no binary chunk")]
    BufferMissingData {
        /// Index of the buffer.
        buffer: usize,
    },
    /// A buffer is shorter than its declared length.
    #[error("buffer {buffer} has {length} bytes and declares {declared}")]
    BufferTooShort {
        /// Index of the buffer.
        buffer: usize,
        /// Number of bytes the file carries.
        length: usize,
        /// Number of bytes the buffer declares.
        declared: usize,
    },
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
    /// A primitive has fewer UVs than vertices.
    #[error("primitive has fewer UVs than vertices")]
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
    /// An index accessor has a component type that is not `u8`, `u16`, or `u32`.
    #[error("index accessor {accessor} has component type {component}")]
    IndexComponentType {
        /// Index of the accessor.
        accessor: usize,
        /// Component type the accessor declares.
        component: String,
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
    /// A model has more nodes or meshes than a `u32` index can name.
    #[error("model has more than u32::MAX nodes or meshes")]
    IndexOverflow,
    /// Two detail objects of one mesh have one threshold.
    #[error("two detail objects of {mesh} have threshold {threshold}")]
    DuplicateDetailThreshold {
        /// Name of the mesh both objects belong to.
        mesh: String,
        /// Threshold both objects use.
        threshold: u8,
    },
    /// Two meshes of one model have one name.
    #[error("two meshes of one model are named {mesh}")]
    DuplicateMeshName {
        /// Name both meshes use.
        mesh: String,
    },
    /// A folded detail object has a different transform than its owner.
    #[error("detail object {object} does not share the transform of {mesh}")]
    DetailTransformMismatch {
        /// Name of the folded detail object.
        object: String,
        /// Name of the mesh the object folds into.
        mesh: String,
    },
    /// A folded detail object has children.
    #[error("detail object {object} has children")]
    DetailHasChildren {
        /// Name of the folded detail object.
        object: String,
    },
    /// A detail level without geometry is not the last level.
    #[error("detail level {threshold} of {mesh} has no geometry and is not the last level")]
    EmptyDetailLevel {
        /// Name of the mesh the level belongs to.
        mesh: String,
        /// Threshold of the level.
        threshold: u8,
    },
    /// A collision object names a mesh its model does not draw.
    #[error("a collision object names the mesh {mesh} that its model does not draw")]
    CollisionMeshNotDrawn {
        /// Name of the collision object.
        object: String,
        /// Name of the mesh the object names.
        mesh: String,
    },
    /// A collision object name matches no mesh of its model.
    #[error("collision object {object} names no mesh of its model")]
    CollisionNameUnmatched {
        /// Name of the collision object.
        object: String,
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
    /// Collision objects of one mesh mix the single and numbered forms.
    #[error("collision objects of {mesh} mix the single and numbered forms")]
    CollisionFormsMixed {
        /// Name of the mesh the objects belong to.
        mesh: String,
    },
    /// Collision objects of one mesh share one hull index.
    #[error("collision objects of {mesh} share hull index {index}")]
    CollisionHullIndexRepeated {
        /// Name of the mesh the objects belong to.
        mesh: String,
        /// Hull index both objects use.
        index: u32,
    },
    /// More than one single collision object names one mesh.
    #[error("{count} single collision objects name {mesh}")]
    CollisionSingleRepeated {
        /// Name of the mesh the objects belong to.
        mesh: String,
        /// Number of single collision objects.
        count: usize,
    },
    /// A collision object has a different world transform than its mesh.
    #[error("collision object {object} does not share the world transform of {mesh}")]
    CollisionTransformMismatch {
        /// Name of the collision object.
        object: String,
        /// Name of the mesh the object collides for.
        mesh: String,
    },
    /// A collision object has no mesh.
    #[error("collision object {object} has no mesh")]
    CollisionWithoutMesh {
        /// Name of the collision object.
        object: String,
    },
    /// A collision object has more vertices than a `u32` index can name.
    #[error("collision object {object} has more than u32::MAX vertices")]
    CollisionVertexOverflow {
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
