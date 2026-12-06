//! Geometry payloads.

mod builder;
mod threshold;

use glam::Vec3;
use speedy::{Context, Readable, Reader, Writable, Writer};
use uuid::uuid;
use vfs::VfsPath;

use crate::{Asset, AssetId, ImageAssetId};

pub use builder::{
    CollisionWriter, DetailRecord, DetailWriter, GeometryAssetBuilder, HullRecord, LodWriter,
    MaterialRecord, MeshRecord, MeshWriter, MeshletRecord, ModelRecord, ModelWriter,
};
pub use threshold::Threshold;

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

/// One normal, tangent, sign, and UV, normalized and quantized.
///
/// The normal and the tangent are octahedral 16-bit pairs: [`oct_encode`]
/// projects a unit vector onto the octahedron by the L1 norm, folds the half
/// with a negative Z into the four corner triangles, and quantizes each axis
/// to `[-32767, 32767]` with rounding; [`oct_decode`] inverts it and
/// renormalizes. The bitangent sign is a flag, not a normalized value: it is
/// `-1` or `1` and restores as `f32::from(bitangent_sign)`.
#[derive(Debug, Clone, Copy)]
#[repr(C, align(4))]
pub struct GpuPackedStaticVertexAttributes {
    /// Unit normal, octahedral 16-bit.
    pub normal: [i16; 2],
    /// Unit tangent, octahedral 16-bit.
    pub tangent: [i16; 2],
    /// Sign of the bitangent: `-1` or `1`.
    pub bitangent_sign: i8,
    _pad: [u8; 3],
    /// UV; multiply by the detail's UV scale and divide by 32767.
    pub uv: [i16; 2],
}

impl GpuPackedStaticVertexAttributes {
    /// Creates a record of one encoded normal, tangent, sign, and UV.
    #[must_use]
    pub fn new(normal: [i16; 2], tangent: [i16; 2], bitangent_sign: i8, uv: [i16; 2]) -> Self {
        Self {
            normal,
            tangent,
            bitangent_sign,
            _pad: [0; 3],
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

impl MeshBoundsAsset {
    /// Returns the unit of the meshlet bounds packed against this sphere: one
    /// step of their offsets and radius.
    #[must_use]
    pub fn unit(&self) -> f32 {
        self.radius.max(1.0) / 32767.0
    }
}

/// The bounds sphere and cull cone of one meshlet, packed against the bounds
/// sphere of the owning mesh.
///
/// One unit is `u = max(mesh.bounds.radius, 1.0) / 32767`: the centre and the
/// apex are offsets from the mesh sphere centre in units of `u`, and the
/// radius is in units of `u`. Decoding adds the mesh sphere centre back and
/// multiplies by `u`.
///
/// Packing never shrinks a bound: the radius rounds up and gains two units to
/// absorb the centre error, and the cutoff loses `4/32767` before it rounds
/// down. A meshlet sphere larger than twice the mesh radius cannot be stored
/// and panics at import; that bound keeps the packed radius below
/// `2 * 32767`, inside `u16`.
#[derive(Debug, Clone, Copy, Readable, Writable)]
#[repr(C)]
pub struct MeshletAssetBounds {
    /// Sphere centre, relative to the mesh sphere centre, in units of `u`.
    pub center: [i16; 3],
    /// Sphere radius, in units of `u`.
    pub radius: u16,
    /// Cone apex, relative to the mesh sphere centre, in units of `u`.
    pub cone_apex: [i16; 3],
    /// Cone axis, octahedral 16-bit.
    pub cone_axis: [i16; 2],
    /// Cosine of the cone half-angle, snorm; `32767` means the cone is unused.
    pub cone_cutoff: i16,
}

/// The sphere and cull cone of one meshlet, in the space of its mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshletBounds {
    /// Center of the bounds sphere.
    pub center: [f32; 3],
    /// Radius of the bounds sphere.
    pub radius: f32,
    /// Apex of the cull cone.
    pub cone_apex: [f32; 3],
    /// Unit axis of the cull cone.
    pub cone_axis: [f32; 3],
    /// Cosine of the cull cone's half-angle; `1.0` marks a cone that culls nothing.
    pub cone_cutoff: f32,
}

impl MeshletBounds {
    /// Packs the sphere and cone against the bounds sphere of the owning mesh.
    ///
    /// A meshlet without a surface has no sphere of its own: its radius is `0`,
    /// and it takes the mesh sphere with an unused cone.
    #[must_use]
    pub fn pack(self, mesh_bounds: MeshBoundsAsset) -> MeshletAssetBounds {
        let unit = mesh_bounds.unit();
        if self.radius == 0.0 {
            return MeshletAssetBounds {
                center: [0; 3],
                radius: packed_radius(mesh_bounds.radius, unit),
                cone_apex: [0; 3],
                cone_axis: oct_encode([0.0, 0.0, 1.0]),
                cone_cutoff: 32767,
            };
        }
        MeshletAssetBounds {
            center: pack_offset(self.center, mesh_bounds.center, unit),
            radius: packed_radius(self.radius, unit),
            cone_apex: pack_offset(self.cone_apex, mesh_bounds.center, unit),
            cone_axis: oct_encode(self.cone_axis),
            cone_cutoff: pack_cutoff(self.cone_cutoff),
        }
    }
}

impl MeshletAssetBounds {
    /// Decodes the sphere and cone into the space of the mesh whose bounds
    /// sphere is `mesh_bounds`.
    #[must_use]
    pub fn decode(&self, mesh_bounds: MeshBoundsAsset) -> MeshletBounds {
        let unit = mesh_bounds.unit();
        MeshletBounds {
            center: unpack_offset(mesh_bounds.center, self.center, unit),
            radius: f32::from(self.radius) * unit,
            cone_apex: unpack_offset(mesh_bounds.center, self.cone_apex, unit),
            cone_axis: oct_decode(self.cone_axis),
            cone_cutoff: f32::from(self.cone_cutoff) / 32767.0,
        }
    }
}

fn unpack_offset(center: [f32; 3], packed: [i16; 3], unit: f32) -> [f32; 3] {
    [0, 1, 2].map(|axis| center[axis] + f32::from(packed[axis]) * unit)
}

fn pack_offset(point: [f32; 3], center: [f32; 3], unit: f32) -> [i16; 3] {
    [0, 1, 2].map(|axis| {
        let offset = (point[axis] - center[axis]) / unit;
        offset.clamp(-32767.0, 32767.0).round() as i16
    })
}

fn packed_radius(radius: f32, unit: f32) -> u16 {
    let radius = (radius / unit).ceil() + 2.0;
    assert!(
        radius <= 2.0 * 32767.0,
        "a meshlet sphere is larger than twice the radius of its mesh"
    );
    radius as u16
}

fn pack_cutoff(cutoff: f32) -> i16 {
    if cutoff >= 1.0 {
        return 32767;
    }
    (((cutoff - 4.0 / 32767.0) * 32767.0).floor().max(-32767.0)) as i16
}

/// One material, shared by every meshlet that names its index.
#[derive(Debug, Readable, Writable)]
pub struct MaterialAsset {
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
#[repr(C)]
pub struct MeshletAsset {
    /// First vertex of the meshlet's window in [`GeometryAsset::positions`].
    pub first_vertex: u32,
    /// First index byte of the strip in [`GeometryAsset::indices`].
    pub first_index: u32,
    /// Number of triangles in the strip.
    pub triangle_count: u16,
    /// Number of vertices in the meshlet's window.
    pub vertex_count: u16,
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

/// One detail level of a mesh.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct MeshDetailAsset {
    /// Threshold in 0..=100 per cent of screen height.
    pub threshold: u8,
    /// Geometry of the level, or `None` when the level has none.
    pub lod: Option<MeshLodAsset>,
}

/// One convex hull of one node's collision group.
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
    /// Index into [`GeometryAsset::mesh_names`].
    pub name_index: u32,
}

/// The collision group of one node: a contiguous range of hulls.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct CollisionAssetGroup {
    /// First hull of the group's contiguous range in
    /// [`GeometryAsset::collision_meshes`].
    pub first_collision_mesh: u32,
    /// Number of hulls in the group's range.
    pub collision_mesh_count: u32,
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
    /// The collision group each node carries, as (node, index into
    /// [`GeometryAsset::collision_groups`]).
    pub node_colliders: Vec<(u32, u32)>,
    /// First mesh of the model's contiguous range.
    pub first_mesh: u32,
    /// Number of meshes in the model's range.
    pub mesh_count: u32,
    /// First collision group of the model's contiguous range.
    pub first_collision_group: u32,
    /// Number of collision groups in the model's range.
    pub collision_group_count: u32,
}

/// The geometry of one source file.
///
/// A payload holds several models. Each scene root becomes one model, and each
/// visual node owns one mesh with one detail level per authored source object.
/// A collision object is a node of the forest that carries one collision group
/// of one hull per primitive of its mesh, and it need not draw a mesh itself.
///
/// Names are stored once per table: model names, node names, mesh names, and
/// material names. [`GeometryAsset::bounds`] is parallel to
/// [`GeometryAsset::meshes`], [`GeometryAsset::meshlet_bounds`] is parallel to
/// [`GeometryAsset::meshlets`], and [`GeometryAsset::material_names`] is
/// parallel to [`GeometryAsset::materials`]. The payload is written by the
/// importer and read without validation.
#[derive(Debug, Readable, Writable)]
pub struct GeometryAsset {
    /// Every position.
    pub positions: Vec<GpuPackedStaticVertexPosition>,
    /// Every normal, tangent, sign, and UV.
    pub attributes: Vec<GpuPackedStaticVertexAttributes>,
    /// Every hull vertex.
    pub collision_vertices: Vec<CollisionVertex>,
    /// Every hull index, a triangle list of local indices.
    pub collision_indices: Vec<u16>,
    /// Every meshlet strip index.
    pub indices: Vec<u8>,
    /// Every material.
    pub materials: Vec<MaterialAsset>,
    /// Every material name, parallel to `materials`.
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
    /// Every collision group.
    pub collision_groups: Vec<CollisionAssetGroup>,
    /// Every hull.
    pub collision_meshes: Vec<CollisionMeshAsset>,
    /// Every model.
    pub models: Vec<ModelAsset>,
    /// Every model name.
    pub model_names: Vec<String>,
}

/// Encodes a unit vector as an octahedral pair of 16-bit components.
///
/// The vector is projected onto the octahedron by the L1 norm, the half with a
/// negative Z is folded into the four corner triangles, and each axis is
/// quantized with rounding and clamped to `[-32767, 32767]`. A unit vector
/// restores through [`oct_decode`] within `2/32767` of its source per
/// component.
#[must_use]
pub fn oct_encode(vector: [f32; 3]) -> [i16; 2] {
    let vector = Vec3::from_array(vector).normalize();
    let projected = vector / vector.abs().element_sum();
    let folded = match projected.z < 0.0 {
        true => Vec3::new(
            (1.0 - projected.y.abs()) * projected.x.signum(),
            (1.0 - projected.x.abs()) * projected.y.signum(),
            projected.z,
        ),
        false => projected,
    };
    [snorm(folded.x), snorm(folded.y)]
}

/// Decodes an octahedral pair into a unit vector.
///
/// The axes are scaled back from `[-32767, 32767]`, the corner triangles are
/// unfolded when the Z axis is negative, and the result is renormalized.
#[must_use]
pub fn oct_decode(encoded: [i16; 2]) -> [f32; 3] {
    let x = f32::from(encoded[0]) / 32767.0;
    let y = f32::from(encoded[1]) / 32767.0;
    let z = 1.0 - x.abs() - y.abs();
    let folded = match z < 0.0 {
        true => Vec3::new(
            (1.0 - y.abs()) * x.signum(),
            (1.0 - x.abs()) * y.signum(),
            z,
        ),
        false => Vec3::new(x, y, z),
    };
    folded.normalize().to_array()
}

fn snorm(value: f32) -> i16 {
    (value.clamp(-1.0, 1.0) * 32767.0).round() as i16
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
        let bitangent_sign = reader.read_value()?;
        let uv = reader.read_value()?;
        Ok(Self {
            normal,
            tangent,
            bitangent_sign,
            _pad: [0; 3],
            uv,
        })
    }
}

impl<C: Context> Writable<C> for GpuPackedStaticVertexAttributes {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        writer.write_value(&self.normal)?;
        writer.write_value(&self.tangent)?;
        writer.write_value(&self.bitangent_sign)?;
        writer.write_value(&self.uv)
    }
}

impl Asset for GeometryAsset {
    const EXTENSION: &'static str = "geometry";

    const TYPE: uuid::Uuid = uuid!("30c1d9a9-da66-4078-a70e-468e95251589");

    const VERSION: u32 = 3;
}

/// Identifies the payload one source file and one settings value produce.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GeometryAssetId {
    source: VfsPath,
    settings: u64,
}

impl GeometryAssetId {
    /// Names the payload that `source` imported with the settings fingerprint
    /// `settings` produces.
    #[must_use]
    pub fn new(source: VfsPath, settings: u64) -> Self {
        Self { source, settings }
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
