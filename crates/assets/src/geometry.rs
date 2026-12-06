//! Geometry payloads.

use std::hash::{Hash, Hasher};

use speedy::{Context, Readable, Reader, Writable, Writer};
use uuid::uuid;
use vfs::VfsPath;
use xxhash_rust::xxh3;

use crate::{Asset, AssetId, ImageAssetId};

/// One position, normalized and quantized to 16 bits per component.
#[derive(Debug, Clone, Copy)]
#[repr(C, align(4))]
pub struct GpuPackedStaticVertexPosition {
    /// Position; multiply by the detail's position scale and divide by 32767.
    pub position: [i16; 3],
    _pad: i16,
}

impl GpuPackedStaticVertexPosition {
    /// Creates a record of one quantized position.
    #[must_use]
    pub fn new(position: [i16; 3]) -> Self {
        Self { position, _pad: 0 }
    }
}

/// One normal, tangent, and UV, normalized and quantized to 16 bits per
/// component.
#[derive(Debug, Clone, Copy)]
#[repr(C, align(4))]
pub struct GpuPackedStaticVertexAttributes {
    /// Unit normal in signed normalized 16-bit form.
    pub normal: [i16; 3],
    _pad: i16,
    /// Unit tangent in signed normalized 16-bit form; the fourth component is
    /// the bitangent sign.
    pub tangent: [i16; 4],
    /// UV; multiply by the detail's UV scale and divide by 32767.
    pub uv: [i16; 2],
}

impl GpuPackedStaticVertexAttributes {
    /// Creates a record of one quantized normal, tangent, and UV.
    #[must_use]
    pub fn new(normal: [i16; 3], tangent: [i16; 4], uv: [i16; 2]) -> Self {
        Self {
            normal,
            _pad: 0,
            tangent,
            uv,
        }
    }
}

/// The local transform of one node.
#[derive(Debug, Clone, Copy, Readable, Writable)]
pub struct NodeAssetTransform {
    /// Translation.
    pub translate: [f32; 3],
    /// Rotation quaternion in XYZW order.
    pub rotate: [f32; 4],
    /// Scale.
    pub scale: [f32; 3],
}

/// One vertex of a convex hull, in the owning node's space.
#[derive(Debug, Clone, Copy, Readable, Writable)]
pub struct CollisionVertex {
    /// Position.
    pub position: [f32; 3],
}

/// The bounds sphere of one mesh, in the owning node's space.
#[derive(Debug, Clone, Copy, Readable, Writable)]
pub struct MeshBoundsAsset {
    /// Center.
    pub center: [f32; 3],
    /// Radius.
    pub radius: f32,
}

/// The bounds sphere and cull cone of one meshlet.
#[derive(Debug, Clone, Copy, Readable, Writable)]
pub struct MeshletAssetBounds {
    /// Sphere center.
    pub center: [f32; 3],
    /// Sphere radius.
    pub radius: f32,
    /// Cone apex.
    pub cone_apex: [f32; 3],
    /// Cone axis, a unit vector.
    pub cone_axis: [f32; 3],
    /// Cosine of the cone half-angle; `1.0` means the cone is unused.
    pub cone_cutoff: f32,
}

/// One material, shared by every meshlet that names its index.
#[derive(Debug, Readable, Writable)]
pub struct MaterialAsset {
    /// Index into [`GeometryAsset::material_names`].
    pub name_index: u32,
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

/// One triangle strip of one detail level.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct MeshletAsset {
    /// First vertex of the meshlet's window in [`GeometryAsset::positions`].
    pub first_vertex: u32,
    /// First index byte of the strip in [`GeometryAsset::indices`].
    pub first_index: u32,
    /// Number of triangles in the strip.
    pub triangle_count: u32,
    /// Index into [`GeometryAsset::materials`].
    pub material_index: u32,
}

/// The geometry of one detail level.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct MeshLodAsset {
    /// First meshlet of the level's contiguous range.
    pub first_meshlet: u32,
    /// Number of meshlets in the level's range.
    pub meshlet_count: u32,
    /// Power-of-two position scale, at least 1.0, shared by the level's
    /// meshlets.
    pub position_scale: f32,
    /// Power-of-two UV scale, at least 1.0, shared by the level's meshlets.
    pub uv_scale: f32,
}

/// A detail-level threshold, as a percentage of screen height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Threshold(u8);

impl Threshold {
    /// The lowest threshold, used when a name carries no suffix.
    pub const ZERO: Self = Self(0);

    /// Returns the threshold of `value` per cent, or `None` above 100.
    #[must_use]
    pub fn new(value: u8) -> Option<Self> {
        (value <= 100).then_some(Self(value))
    }

    /// Returns the threshold as a percentage of screen height.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// One detail level of a mesh.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct MeshDetailAsset {
    /// Threshold in 0..=100 per cent of screen height.
    pub threshold: u8,
    /// Geometry of the level, or `None` when the level has none.
    pub lod: Option<MeshLodAsset>,
}

/// The collider hulls of one mesh, shared by every detail level of the mesh.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct CollisionMeshAsset {
    /// First vertex of the hull range in [`GeometryAsset::collision_vertices`].
    pub first_collision_vertex: u32,
    /// First index of the hull range in [`GeometryAsset::collision_indices`].
    pub first_collision_index: u32,
    /// Number of triangles in the hull range.
    pub collision_triangles: u32,
}

/// One mesh, shared by every node that draws it.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct MeshAsset {
    /// First detail level of the mesh's contiguous range.
    pub first_detail: u32,
    /// Number of detail levels in the mesh's range.
    pub detail_count: u32,
    /// First hull of the mesh's collider in
    /// [`GeometryAsset::collision_meshes`], or `None` when the mesh has no
    /// collider.
    pub collision_index: Option<u32>,
    /// Number of hulls in the mesh's collider.
    pub collision_count: u32,
    /// Index into [`GeometryAsset::mesh_names`].
    pub name_index: u32,
}

/// One node of a model hierarchy.
///
/// Siblings and children are links in [`GeometryAsset`] node arrays; a link
/// that is [`NodeAsset::NONE`] is absent.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct NodeAsset {
    /// Next sibling of the node.
    pub next_sibling: u32,
    /// First child of the node.
    pub first_child: u32,
}

impl NodeAsset {
    /// Marks an absent [`NodeAsset::next_sibling`] or
    /// [`NodeAsset::first_child`].
    pub const NONE: u32 = u32::MAX;
}

/// One model of a source file: its node forest and its range of meshes.
#[derive(Debug, Readable, Writable)]
pub struct ModelAsset {
    /// Roots of the node forest.
    pub roots: Vec<u32>,
    /// Every node of the forest.
    pub nodes: Vec<NodeAsset>,
    /// Local transform of each node, parallel to `nodes`.
    pub transformations: Vec<NodeAssetTransform>,
    /// Name of each node, parallel to `nodes`.
    pub node_names: Vec<String>,
    /// The mesh each node draws, as (node, index into
    /// [`GeometryAsset::meshes`]).
    pub node_meshes: Vec<(u32, u32)>,
    /// First mesh of the model's contiguous range.
    pub first_mesh: u32,
    /// Number of meshes in the model's range.
    pub mesh_count: u32,
}

/// The geometry of one source file.
///
/// A payload holds several models. Each scene root becomes one model, and each
/// visual node owns one mesh with one detail level per authored source object.
/// Collision objects are named `COL-<mesh>` for one hull or `COL-<mesh>-<nn>`
/// for a compound collider and belong to the mesh of that name in their model.
///
/// Names are stored once per table: model names, node names, mesh names, and
/// material names. [`GeometryAsset::bounds`] is parallel to
/// [`GeometryAsset::meshes`] and [`GeometryAsset::meshlet_bounds`] is parallel
/// to [`GeometryAsset::meshlets`]. The payload is written by the importer and
/// read without validation.
#[derive(Debug, Readable, Writable)]
pub struct GeometryAsset {
    /// Every position.
    pub positions: Vec<GpuPackedStaticVertexPosition>,
    /// Every normal, tangent, and UV.
    pub attributes: Vec<GpuPackedStaticVertexAttributes>,
    /// Every hull vertex.
    pub collision_vertices: Vec<CollisionVertex>,
    /// Every hull index, a triangle list of local indices.
    pub collision_indices: Vec<u16>,
    /// Every meshlet strip index.
    pub indices: Vec<u8>,
    /// Every material.
    pub materials: Vec<MaterialAsset>,
    /// Every material name.
    pub material_names: Vec<String>,
    /// Bounds of each meshlet, parallel to `meshlets`.
    pub meshlet_bounds: Vec<MeshletAssetBounds>,
    /// Every meshlet.
    pub meshlets: Vec<MeshletAsset>,
    /// Every detail level.
    pub details: Vec<MeshDetailAsset>,
    /// Every mesh.
    pub meshes: Vec<MeshAsset>,
    /// Every mesh name.
    pub mesh_names: Vec<String>,
    /// Bounds of each mesh, parallel to `meshes`.
    pub bounds: Vec<MeshBoundsAsset>,
    /// Every collider.
    pub collision_meshes: Vec<CollisionMeshAsset>,
    /// Every model.
    pub models: Vec<ModelAsset>,
    /// Every model name.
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

/// Identifies the payload one source file and one settings value produce.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GeometryAssetId {
    source: VfsPath,
    settings: u64,
}

impl GeometryAssetId {
    /// Names the payload that `source` imported with `settings` produces.
    #[must_use]
    pub fn new(source: VfsPath, settings: &impl Hash) -> Self {
        let mut hasher = xxh3::Xxh3Default::new();
        settings.hash(&mut hasher);
        Self {
            source,
            settings: hasher.finish(),
        }
    }

    /// Returns the imported source file.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        &self.source
    }

    /// Returns the fingerprint of the import settings.
    #[must_use]
    pub fn settings(&self) -> u64 {
        self.settings
    }
}

impl AssetId<GeometryAsset> for GeometryAssetId {}
