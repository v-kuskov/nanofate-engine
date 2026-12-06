//! Geometry content read from a glTF source.

use assets::{ImageAssetId, NodeAssetTransform};
use vfs::{Vfs, VfsPath};

use crate::AssetImportError;

/// The geometry one source file describes.
///
/// Models are the roots of the source scene, one model per root. Materials are
/// asset-global and a primitive names one by index.
#[derive(Debug, Clone)]
pub struct GeometryContent {
    /// Every model of the source, in source order.
    pub models: Vec<ModelContent>,
    /// Every material of the source, in source order.
    pub materials: Vec<MaterialContent>,
}

/// One model: its node forest and the meshes its nodes draw.
#[derive(Debug, Clone)]
pub struct ModelContent {
    /// Model name, unique in the payload.
    pub name: String,
    /// Roots of the node forest, in source order.
    pub roots: Vec<u32>,
    /// Every node of the forest, parents before children.
    pub nodes: Vec<NodeContent>,
    /// The mesh each node draws, as (node, model-local mesh).
    pub node_meshes: Vec<(u32, u32)>,
    /// Every mesh the model's nodes draw.
    pub meshes: Vec<MeshContent>,
}

/// One node of a model.
#[derive(Debug, Clone)]
pub struct NodeContent {
    /// Node name.
    pub name: String,
    /// Local transform of the node.
    pub transform: NodeAssetTransform,
    /// Children of the node, in source order.
    pub children: Vec<u32>,
}

/// One mesh, drawn by every node that names it.
#[derive(Debug, Clone)]
pub struct MeshContent {
    /// Mesh name.
    pub name: String,
    /// Authored detail levels, descending by threshold.
    pub details: Vec<DetailContent>,
    /// Collision source of the mesh.
    pub collision: Option<CollisionContent>,
}

/// One authored detail level of a mesh.
#[derive(Debug, Clone)]
pub struct DetailContent {
    /// Threshold in 0..=100 per cent of screen height.
    pub threshold: u8,
    /// Geometry of the level, or `None` when the source draws nothing.
    pub primitives: Option<Vec<PrimitiveContent>>,
}

/// One triangle primitive of a detail level.
#[derive(Debug, Clone)]
pub struct PrimitiveContent {
    /// Index into [`GeometryContent::materials`].
    pub material: u32,
    /// Vertices of the primitive.
    pub vertices: Vec<VertexContent>,
    /// Triangle list of local vertex indices.
    pub indices: Vec<u32>,
}

/// One vertex of a primitive.
#[derive(Debug, Clone)]
pub struct VertexContent {
    /// Position in asset space.
    pub position: [f32; 3],
    /// Unit normal in asset space.
    pub normal: [f32; 3],
    /// UV set 0.
    pub uv: [f32; 2],
}

/// The collision source of one mesh.
#[derive(Debug, Clone)]
pub struct CollisionContent {
    /// Convex hulls of the collider, in source order.
    pub hulls: Vec<HullContent>,
}

/// One collision hull source.
#[derive(Debug, Clone)]
pub struct HullContent {
    /// Hull vertices.
    pub vertices: Vec<[f32; 3]>,
    /// Triangle list of local vertex indices.
    pub indices: Vec<u32>,
}

/// One material of the source.
#[derive(Debug, Clone)]
pub struct MaterialContent {
    /// Material name.
    pub name: String,
    /// Base color, RGBA.
    pub base_color: [f32; 4],
    /// Metallic factor.
    pub metallic: f32,
    /// Roughness factor.
    pub roughness: f32,
    /// Emissive color, RGB.
    pub emissive_color: [f32; 3],
    /// Emissive power.
    pub emissive_power: f32,
    /// Base-color image.
    pub base_color_map: Option<ImageAssetId>,
    /// Metallic-roughness image.
    pub metallic_roughness_map: Option<ImageAssetId>,
    /// Tangent-space normal image.
    pub normal_map: Option<ImageAssetId>,
    /// Occlusion image.
    pub occlusion_map: Option<ImageAssetId>,
    /// Emissive image.
    pub emissive_map: Option<ImageAssetId>,
}

/// Loads geometry content through a [`Vfs`].
pub struct GeometryImporter<'vfs> {
    vfs: &'vfs Vfs,
}

impl<'vfs> GeometryImporter<'vfs> {
    /// Creates an importer that reads through `vfs`.
    #[must_use]
    pub fn new(vfs: &'vfs Vfs) -> Self {
        Self { vfs }
    }

    /// Loads the geometry that `source` names.
    pub async fn import(&self, source: &VfsPath) -> Result<GeometryContent, AssetImportError> {
        let bytes = self.vfs.load(source).await?;
        let _gltf = gltf::Gltf::from_slice(&bytes)?;
        Err(AssetImportError::UnsupportedFeature(String::from(
            "geometry import",
        )))
    }
}
