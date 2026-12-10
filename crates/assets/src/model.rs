//! The Model Asset and the payload types that it holds.

use speedy::{Context, Readable, Reader, Writable, Writer};
use uuid::uuid;

use crate::{Asset, AssetRef, ImageAsset};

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
/// The normal and the tangent are octahedral 16-bit pairs. The encoder
/// projects a unit vector onto the octahedron by the L1 norm. It folds the
/// half with a negative Z into the four corner triangles, then quantizes each
/// axis to `[-32767, 32767]` with rounding. The decoder inverts it and
/// renormalizes. The bitangent sign is a flag, not a normalized value. It is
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

impl NodeAssetTransform {
    /// The transform that places a node where its parent is.
    ///
    /// Node 0 of a [`ModelAsset`] carries it.
    pub const IDENTITY: Self = Self {
        translate: [0.0; 3],
        rotate: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
    };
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
    pub base_color_map: Option<AssetRef<ImageAsset>>,
    /// Metallic-roughness image.
    pub metallic_roughness_map: Option<AssetRef<ImageAsset>>,
    /// Tangent-space normal image.
    pub normal_map: Option<AssetRef<ImageAsset>>,
    /// Occlusion image.
    pub occlusion_map: Option<AssetRef<ImageAsset>>,
    /// Emissive image.
    pub emissive_map: Option<AssetRef<ImageAsset>>,
}

/// One triangle strip of one detail level.
#[derive(Debug, Readable, Writable, Clone, Copy)]
#[repr(C)]
pub struct MeshletAsset {
    /// First vertex of the meshlet's window in [`ModelAsset::positions`].
    pub first_vertex: u32,
    /// First index byte of the strip in [`ModelAsset::indices`].
    pub first_index: u32,
    /// Number of triangles in the strip.
    pub triangle_count: u16,
    /// Number of vertices in the meshlet's window.
    pub vertex_count: u16,
    /// Index into [`ModelAsset::materials`].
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
    pub threshold: Threshold,
    /// Geometry of the level, or `None` when the level has none.
    pub lod: Option<MeshLodAsset>,
}

/// One convex hull of one node's collision group.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct CollisionMeshAsset {
    /// First vertex of the hull range in [`ModelAsset::collision_vertices`].
    pub first_collision_vertex: u32,
    /// First index of the hull range in [`ModelAsset::collision_indices`].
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
}

/// The collision group of one node: a contiguous range of hulls.
#[derive(Debug, Readable, Writable, Clone, Copy)]
pub struct CollisionAssetGroup {
    /// First hull of the group's contiguous range in
    /// [`ModelAsset::collision_meshes`].
    pub first_collision_mesh: u32,
    /// Number of hulls in the group's range.
    pub collision_mesh_count: u32,
}

/// One node of a model hierarchy.
///
/// Siblings and children are links in [`ModelAsset`] node arrays; a link
/// that is [`NodeAsset::NONE`] is absent. `next_sibling` links children only,
/// so node 0 has no top-level sibling.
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

/// One cooked Model: everything that the Model needs to load alone.
///
/// Node 0 is the root of the tree, so a reader has one entry point and the
/// payload holds no root list. Its children are the roots of the source scene,
/// and it carries an identity transform: the rotation and scale of the Node that
/// the processor selected move onto its children and its translation is dropped,
/// so the Model is normalized to the origin.
///
/// Each visual node owns one mesh with one Detail Level per authored source
/// object. A Collision Object is a node of the tree that carries one Collision
/// Group of one Collision Hull per primitive of its mesh, and it need not draw a
/// mesh itself.
///
/// Names are stored once per table: node names and material names.
/// [`ModelAsset::bounds`] is parallel to [`ModelAsset::meshes`],
/// [`ModelAsset::meshlet_bounds`] is parallel to [`ModelAsset::meshlets`],
/// [`ModelAsset::material_names`] is parallel to [`ModelAsset::materials`], and
/// [`ModelAsset::nodes`], [`ModelAsset::transformations`], and
/// [`ModelAsset::node_names`] are parallel. The payload is written by the
/// processor and read without validation.
#[derive(Debug, Readable, Writable)]
pub struct ModelAsset {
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
    /// Bounds of each mesh, parallel to `meshes`.
    pub bounds: Vec<MeshBoundsAsset>,
    /// Every collision group.
    pub collision_groups: Vec<CollisionAssetGroup>,
    /// Every hull.
    pub collision_meshes: Vec<CollisionMeshAsset>,
    /// Every node of the tree, node 0 first.
    pub nodes: Vec<NodeAsset>,
    /// Local transform of each node, parallel to `nodes`.
    pub transformations: Vec<NodeAssetTransform>,
    /// Name of each node, parallel to `nodes`.
    pub node_names: Vec<String>,
    /// The mesh each node draws, as (node, index into
    /// [`ModelAsset::meshes`]).
    pub node_meshes: Vec<(u32, u32)>,
    /// The Collision Group each node carries, as (node, index into
    /// [`ModelAsset::collision_groups`]).
    pub node_colliders: Vec<(u32, u32)>,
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

impl Asset for ModelAsset {
    const TYPE: uuid::Uuid = uuid!("e40abd60-1e53-4e0a-871f-f6ebd89a151d");

    const VERSION: u32 = 1;
    // Quantized geometry basically can't be compressed, so default compression
}

/// A detail-level threshold, as a percentage of screen height chosen by the
/// processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Threshold(u8);

impl Threshold {
    /// The lowest threshold, used when a name carries no suffix.
    pub const ZERO: Self = Self(0);

    /// The highest threshold, the whole screen height.
    pub const MAX: u8 = 100;

    /// Returns the threshold that value names, or None when value is above
    /// [`Threshold::MAX`].
    #[must_use]
    pub const fn new(value: u8) -> Option<Self> {
        if value <= Self::MAX {
            Some(Self(value))
        } else {
            None
        }
    }

    /// Returns the threshold as a percentage of screen height.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl<'a, C: Context> Readable<'a, C> for Threshold {
    fn read_from<R: Reader<'a, C>>(reader: &mut R) -> Result<Self, C::Error> {
        let value: u8 = reader.read_value()?;
        Self::new(value).ok_or_else(|| {
            C::Error::from(speedy::Error::custom(format!(
                "the threshold {value} is above {} per cent",
                Self::MAX
            )))
        })
    }
}

impl<C: Context> Writable<C> for Threshold {
    fn write_to<W: ?Sized + Writer<C>>(&self, writer: &mut W) -> Result<(), C::Error> {
        writer.write_value(&self.0)
    }
}
