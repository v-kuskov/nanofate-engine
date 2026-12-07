//! The neutral geometry scene that an importer reads and a processor consumes.

use std::{cmp::Ordering, fmt, hash::Hash, marker::PhantomData};

use vfs::VfsPath;

/// A reference to an entry of one content table.
///
/// The table is the type parameter, so a reference into one table cannot be
/// read as a reference into another.
pub struct Index<T>(u32, PhantomData<fn() -> T>);

impl<T> Index<T> {
    /// Builds a reference to the entry at `position`.
    #[must_use]
    pub fn new(position: u32) -> Self {
        Self(position, PhantomData)
    }

    /// Returns the position of the entry in its table.
    #[must_use]
    pub fn position(self) -> u32 {
        self.0
    }
}

impl<T> Clone for Index<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Index<T> {}

impl<T> fmt::Debug for Index<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_tuple("Index").field(&self.0).finish()
    }
}

impl<T> PartialEq for Index<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T> Eq for Index<T> {}

impl<T> Hash for Index<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<T> PartialOrd for Index<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Index<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.cmp(&other.0)
    }
}

/// A reference to an entry of [`Content::nodes`].
pub type NodeIndex = Index<Node>;

/// A reference to an entry of [`Content::geometries`].
pub type GeometryIndex = Index<Geometry>;

/// A reference to an entry of [`Content::materials`].
pub type MaterialIndex = Index<Material>;

/// A reference to an entry of [`Content::images`].
pub type ImageIndex = Index<Image>;

/// The scene one source file describes.
///
/// A forest of nodes places a table of geometries, and a primitive and a
/// material name their material and image by index.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    /// The source file the content was read from.
    pub source: VfsPath,
    /// Roots of the node forest, in source order.
    pub roots: Vec<NodeIndex>,
    /// Every node of the forest, parents before children.
    pub nodes: Vec<Node>,
    /// Every geometry of the source, in source order.
    pub geometries: Vec<Geometry>,
    /// Every material of the source, in source order.
    pub materials: Vec<Material>,
    /// Every image of the source, in source order.
    pub images: Vec<Image>,
}

impl Content {
    /// Returns the node at `index`.
    ///
    /// # Panics
    ///
    /// Panics when `index` is not in [`Content::nodes`].
    #[must_use]
    pub fn node(&self, index: NodeIndex) -> &Node {
        &self.nodes[index.position() as usize]
    }

    /// Returns the geometry at `index`.
    ///
    /// # Panics
    ///
    /// Panics when `index` is not in [`Content::geometries`].
    #[must_use]
    pub fn geometry(&self, index: GeometryIndex) -> &Geometry {
        &self.geometries[index.position() as usize]
    }

    /// Returns the material at `index`.
    ///
    /// # Panics
    ///
    /// Panics when `index` is not in [`Content::materials`].
    #[must_use]
    pub fn material(&self, index: MaterialIndex) -> &Material {
        &self.materials[index.position() as usize]
    }

    /// Returns the image at `index`.
    ///
    /// # Panics
    ///
    /// Panics when `index` is not in [`Content::images`].
    #[must_use]
    pub fn image(&self, index: ImageIndex) -> &Image {
        &self.images[index.position() as usize]
    }
}

/// One node of the scene forest.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Node name, unique in the content.
    pub name: String,
    /// Translation of the node's local transform.
    pub translate: [f32; 3],
    /// Rotation of the node's local transform, as an XYZW quaternion.
    pub rotate: [f32; 4],
    /// Scale of the node's local transform.
    pub scale: [f32; 3],
    /// Children of the node, in source order.
    pub children: Vec<NodeIndex>,
    /// Index into [`Content::geometries`] of the geometry the node draws.
    pub geometry: Option<GeometryIndex>,
}

/// The primitives one source geometry consists of.
#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    /// Primitives of the geometry, in source order.
    pub primitives: Vec<Primitive>,
}

/// One UV set of a primitive.
#[derive(Debug, Clone, PartialEq)]
pub struct UvSet {
    /// The set number the source gives this set.
    pub set: u8,
    /// One pair per position.
    pub uvs: Vec<[f32; 2]>,
}

/// One triangle primitive of a geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct Primitive {
    /// Index into [`Content::materials`] of the material the primitive draws with.
    pub material: Option<MaterialIndex>,
    /// One position per vertex.
    pub positions: Vec<[f32; 3]>,
    /// One normal per vertex, when the source carries normals.
    pub normals: Option<Vec<[f32; 3]>>,
    /// Every UV set of the source, in ascending set-number order.
    pub uv_sets: Vec<UvSet>,
    /// Triangle list of vertex indices, or `None` for sequential order.
    pub indices: Option<Vec<u32>>,
}

impl Primitive {
    /// Returns the pairs of the set with this number.
    #[must_use]
    pub fn uv(&self, set: u8) -> Option<&[[f32; 2]]> {
        self.uv_sets
            .iter()
            .find(|uv_set| uv_set.set == set)
            .map(|uv_set| uv_set.uvs.as_slice())
    }
}

/// One material of the source.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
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
    /// Index into [`Content::images`] of the base-color image.
    pub base_color_map: Option<ImageIndex>,
    /// Index into [`Content::images`] of the metallic-roughness image.
    pub metallic_roughness_map: Option<ImageIndex>,
    /// Index into [`Content::images`] of the tangent-space normal image.
    pub normal_map: Option<ImageIndex>,
    /// Index into [`Content::images`] of the occlusion image.
    pub occlusion_map: Option<ImageIndex>,
    /// Index into [`Content::images`] of the emissive image.
    pub emissive_map: Option<ImageIndex>,
}

/// One image of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Image name.
    pub name: String,
    /// The bytes or the path the source carries the image as.
    pub data: ImageData,
}

/// How a source file carries an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageData {
    /// The image bytes are inside the source file.
    Embedded(Vec<u8>),
    /// The image is a separate file the source references.
    File(VfsPath),
}
