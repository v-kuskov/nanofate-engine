use speedy::{Context, Readable, Reader, Writable, Writer};
use uuid::uuid;

use crate::{Asset, ImageAssetId};

#[derive(Debug, Clone, Copy)]
#[repr(C, align(4))]
pub struct GpuPackedStaticVertexPosition {
    pub position: [i16; 3],
    _pad: i16,
}

#[derive(Debug, Clone, Copy)]
#[repr(C, align(4))]
pub struct GpuPackedStaticVertexAttributes {
    pub normal: [i16; 3],
    _pad: i16,
    pub tangent: [i16; 4],
    pub uv: [i16; 2],
}

#[derive(Debug, Clone, Copy, Readable, Writable)]
pub struct NodeAssetTransform {
    pub translate: [f32; 3],
    pub rotate: [f32; 4],
    pub scale: [f32; 3],
}

#[derive(Debug, Clone, Copy, Readable, Writable)]
pub struct CollisionVertex {
    pub position: [f32; 3],
}

#[derive(Debug, Clone, Copy, Readable, Writable)]
pub struct MeshBoundsAsset {
    pub center: [f32; 3],
    pub radius: f32,
}

#[derive(Debug, Readable, Writable)]
pub struct TextureAssetReference {
    pub id: ImageAssetId,
}

#[derive(Debug, Readable, Writable)]
pub struct MaterialAsset {
    pub base_color_map: Option<TextureAssetReference>,
    pub metallic_roughness_map: Option<TextureAssetReference>,
    pub normal_map: Option<TextureAssetReference>,
    pub occlusion_map: Option<TextureAssetReference>,
    pub emissive_map: Option<TextureAssetReference>,
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive_color: [f32; 3],
    pub emissive_power: f32,
}

#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct MeshletAsset {
    pub firts_vertex: u32,
    pub first_index: u32,
    pub triangle_count: u32,
    pub material_index: u32,
}

#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct MeshLodAsset {
    pub first_meshlet: u32,
    pub meshlet_count: u32,
    // Restore position from normalized and quanitzed value
    pub position_scale: f32,
    // Restore UV from normalized and quanitzed value
    pub uv_scale: f32,
}

#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct MeshDetailAsset {
    // [0..100]
    pub threshold: u8,
    // Mesh for given detail level if any
    pub lod: Option<MeshLodAsset>,
}

#[derive(Debug, Clone, Copy, Readable, Writable)]
pub struct CollisionMeshAsset {
    pub first_collision_vertex: u32,
    pub first_collision_index: u32,
    pub collision_triangles: u32,
}

#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct MeshAsset {
    // Index of first detail of the mesh
    pub first_detail: u32,
    // How many derail levels in mesh
    pub detail_count: u32,
    // Collision mesh index
    pub collision_index: Option<u32>,
}

#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct NodeAsset {
    pub next_sibling: u32,
    pub first_child: u32,
}

// One model, consist of it's own hierarchy and meshes
#[derive(Debug, Readable, Writable)]
pub struct ModelAsset {
    // All mode relations
    pub nodes: Vec<NodeAsset>,
    // All node transformation
    pub transformations: Vec<NodeAssetTransform>,
    // Node names
    pub node_names: Vec<String>,
    // Map node->mesh instance
    pub node_meshes: Vec<(u32, u32)>,
}

// Contains multiple model generated from single source file
// Expected scene structure:
// At root:
// ```
// <model-name>
//  |-<node>
//  |  |-meshA_<detail_id>  - (detailID 0..100), if no detail_id then 100, can be multiple detail levels for same node. Must be at origin in relation to root node
//  |  |-<subnode>
//  |    |-meshB_<detail_id> - another mesh.
//  |    |-<reference  -to same geo as meshA
//  |-meshC_<detail_id> - single mesh, seen as node "meshC" and the mesh under it
//  |-meshC_<another_dertail_id> - seen as node "meshC" with another detail level for node "meshC"
// meshD - seen as model with same name consist of node and single mesh under it
// meshE_<detailId> - same as meshD, but have detail level, object named meshE, one node and mesh under it.
// meshE_<detailId> - anotehr detail level for object meshE.
// ```
// All works recursively.
//
// Collision rules: mesh with name start with COL_ is collision geometry, must be convex. Naming: COL_<mesh-name>[_<n>]. Exist for named mesh, one for all detail levels, belongs to
#[derive(Debug, Readable, Writable)]
pub struct GeometryAsset {
    // All positions
    pub positions: Vec<GpuPackedStaticVertexPosition>,
    // All attributes
    pub attributes: Vec<GpuPackedStaticVertexAttributes>,
    // Vertices for collision geometry
    pub collision_vertices: Vec<CollisionVertex>,
    // Indices for collision geometry, triangle strips
    pub collision_indices: Vec<u16>,
    // All indices, triangle strips
    pub indices: Vec<u8>,
    // All materials
    pub materials: Vec<MaterialAsset>,
    // All meshlets
    pub meshlets: Vec<MeshletAsset>,
    // All meshes
    pub meshes: Vec<MeshAsset>,
    // All detail levels
    pub details: Vec<MeshDetailAsset>,
    // Collision meshes
    pub collision_meshes: Vec<CollisionMeshAsset>,
    // Bounds for meshes
    pub bounds: Vec<MeshBoundsAsset>,
    // All models
    pub models: Vec<ModelAsset>,
    // Model names
    pub model_names: Vec<String>,
}

impl<'a, C: Context> Readable<'a, C> for GpuPackedStaticVertexPosition {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let position = reader.read_value()?;
        Ok(Self { position, _pad: 0 })
    }
}

impl<C: Context> Writable<C> for GpuPackedStaticVertexPosition {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        writer.write_value(&self.position)
    }
}

impl<'a, C: Context> Readable<'a, C> for GpuPackedStaticVertexAttributes {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let normal = reader.read_value()?;
        let tangent = reader.read_value()?;
        let uv = reader.read_value()?;
        Ok(Self {
            normal,
            tangent,
            uv,
            _pad: 0,
        })
    }
}

impl<C: Context> Writable<C> for GpuPackedStaticVertexAttributes {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        writer.write_value(&self.normal)?;
        writer.write_value(&self.tangent)?;
        writer.write_value(&self.uv)
    }
}

impl Asset for GeometryAsset {
    const EXTENSION: &'static str = "geometry";

    const TYPE: uuid::Uuid = uuid!("30c1d9a9-da66-4078-a70e-468e95251589");

    const VERSION: u32 = 1;
}
