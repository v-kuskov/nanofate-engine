//! The neutral geometry scene that an importer reads and a processor consumes.

mod legacy;

mod collision;
mod detail;
mod forest;
pub mod gltf;
mod primitives;
mod transform;
mod unsupported;

pub use legacy::{
    ColliderContent, DetailContent, GeometryContent, GeometryImporter, HullContent,
    MaterialContent, MeshContent, ModelContent, NodeContent, PrimitiveContent, VertexContent,
};

use vfs::VfsPath;

/// The scene one source file describes.
///
/// A forest of nodes places a table of geometries, and a primitive and a
/// material name their material and image by index.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    /// The source file the content was read from.
    pub source: VfsPath,
    /// Roots of the node forest, in source order.
    pub roots: Vec<u32>,
    /// Every node of the forest, parents before children.
    pub nodes: Vec<Node>,
    /// Every geometry of the source, in source order.
    pub geometries: Vec<Geometry>,
    /// Every material of the source, in source order.
    pub materials: Vec<Material>,
    /// Every image of the source, in source order.
    pub images: Vec<Image>,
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
    pub children: Vec<u32>,
    /// Index into [`Content::geometries`] of the geometry the node draws.
    pub geometry: Option<u32>,
}

/// The primitives one source geometry consists of.
#[derive(Debug, Clone, PartialEq)]
pub struct Geometry {
    /// Primitives of the geometry, in source order.
    pub primitives: Vec<Primitive>,
}

/// One triangle primitive of a geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct Primitive {
    /// Index into [`Content::materials`] of the material the primitive draws with.
    pub material: Option<u32>,
    /// One position per vertex.
    pub positions: Vec<[f32; 3]>,
    /// One normal per vertex, when the source carries normals.
    pub normals: Option<Vec<[f32; 3]>>,
    /// Every UV set of the source, in source order.
    pub uv_sets: Vec<Vec<[f32; 2]>>,
    /// Triangle list of vertex indices, or `None` for sequential order.
    pub indices: Option<Vec<u32>>,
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
    pub base_color_map: Option<u32>,
    /// Index into [`Content::images`] of the metallic-roughness image.
    pub metallic_roughness_map: Option<u32>,
    /// Index into [`Content::images`] of the tangent-space normal image.
    pub normal_map: Option<u32>,
    /// Index into [`Content::images`] of the occlusion image.
    pub occlusion_map: Option<u32>,
    /// Index into [`Content::images`] of the emissive image.
    pub emissive_map: Option<u32>,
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
