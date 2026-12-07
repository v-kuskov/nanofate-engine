//! The neutral geometry scene that an importer reads and a processor consumes.

use std::{cmp::Ordering, collections::HashSet, fmt, hash::Hash, marker::PhantomData};

use thiserror::Error;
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

/// The tables a source file yields, before the content laws are checked.
#[derive(Debug, Clone, PartialEq)]
pub struct ContentParts {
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

/// The scene one source file describes.
///
/// A forest of nodes places a table of geometries, and a primitive and a
/// material name their material and image by index.
#[derive(Debug, Clone, PartialEq)]
pub struct Content {
    source: VfsPath,
    roots: Vec<NodeIndex>,
    nodes: Vec<Node>,
    geometries: Vec<Geometry>,
    materials: Vec<Material>,
    images: Vec<Image>,
}

impl Content {
    /// Assembles the parts of one source into a content that satisfies its laws.
    ///
    /// # Errors
    ///
    /// Returns a [`ContentError`] when a name repeats, a reference points
    /// outside its table, a child is listed at or before its parent, a root is
    /// also a child, a node's children are not in ascending order, or a node is
    /// not reachable from exactly one root.
    pub fn assemble(source: VfsPath, parts: ContentParts) -> Result<Self, ContentError> {
        let ContentParts {
            roots,
            nodes,
            geometries,
            materials,
            images,
        } = parts;
        validate(&roots, &nodes, &geometries, &materials, &images)?;
        Ok(Self {
            source,
            roots,
            nodes,
            geometries,
            materials,
            images,
        })
    }

    /// Returns the source file the content was read from.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        &self.source
    }

    /// Returns the roots of the node forest, in source order.
    #[must_use]
    pub fn roots(&self) -> &[NodeIndex] {
        &self.roots
    }

    /// Returns every node of the forest, parents before children.
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Returns every geometry of the source, in source order.
    #[must_use]
    pub fn geometries(&self) -> &[Geometry] {
        &self.geometries
    }

    /// Returns every material of the source, in source order.
    #[must_use]
    pub fn materials(&self) -> &[Material] {
        &self.materials
    }

    /// Returns every image of the source, in source order.
    #[must_use]
    pub fn images(&self) -> &[Image] {
        &self.images
    }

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

/// Why a content cannot be assembled.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ContentError {
    /// Two nodes carry one name.
    #[error("two nodes are named {name}")]
    DuplicateName {
        /// Name both nodes use.
        name: String,
    },
    /// A node reference points outside the node table.
    #[error("node {node} is outside the node table")]
    NodeOutOfRange {
        /// Position the reference names.
        node: u32,
    },
    /// A child is listed at or before its parent.
    #[error("node {node:?} is listed at or before its parent")]
    NodeOutOfOrder {
        /// Child that is out of order.
        node: NodeIndex,
    },
    /// A node's children are not in ascending order.
    #[error("the children of node {node:?} are not in ascending order")]
    ChildOutOfOrder {
        /// Parent whose children are out of order.
        node: NodeIndex,
    },
    /// A root is also a child of some node.
    #[error("node {node:?} is a root and a child")]
    NotARoot {
        /// Root that is also a child.
        node: NodeIndex,
    },
    /// A node is not reachable from exactly one root.
    #[error("node {node:?} is not reachable from exactly one root")]
    NotAForest {
        /// Node that no root reaches, or that two roots or parents reach.
        node: NodeIndex,
    },
    /// A node draws a geometry outside the geometry table.
    #[error("node {node:?} draws a geometry outside the geometry table")]
    GeometryOutOfRange {
        /// Node that names the geometry.
        node: NodeIndex,
    },
    /// A primitive draws with a material outside the material table.
    #[error(
        "primitive {primitive} of geometry {geometry:?} draws a material outside the material table"
    )]
    MaterialOutOfRange {
        /// Geometry that holds the primitive.
        geometry: GeometryIndex,
        /// Position of the primitive in the geometry.
        primitive: usize,
    },
    /// A material names an image outside the image table.
    #[error("material {material:?} names an image outside the image table")]
    ImageOutOfRange {
        /// Material that names the image.
        material: MaterialIndex,
    },
}

fn validate(
    roots: &[NodeIndex],
    nodes: &[Node],
    geometries: &[Geometry],
    materials: &[Material],
    images: &[Image],
) -> Result<(), ContentError> {
    let mut names = HashSet::with_capacity(nodes.len());
    for (position, node) in nodes.iter().enumerate() {
        let parent = NodeIndex::new(position as u32);
        if !names.insert(node.name.as_str()) {
            return Err(ContentError::DuplicateName {
                name: node.name.clone(),
            });
        }
        for &child in &node.children {
            if child.position() as usize >= nodes.len() {
                return Err(ContentError::NodeOutOfRange {
                    node: child.position(),
                });
            }
            if child <= parent {
                return Err(ContentError::NodeOutOfOrder { node: child });
            }
        }
        for pair in node.children.windows(2) {
            if pair[0] >= pair[1] {
                return Err(ContentError::ChildOutOfOrder { node: parent });
            }
        }
        if let Some(geometry) = node.geometry
            && geometry.position() as usize >= geometries.len()
        {
            return Err(ContentError::GeometryOutOfRange { node: parent });
        }
    }
    for &root in roots {
        if root.position() as usize >= nodes.len() {
            return Err(ContentError::NodeOutOfRange {
                node: root.position(),
            });
        }
    }
    for &root in roots {
        if nodes.iter().any(|node| node.children.contains(&root)) {
            return Err(ContentError::NotARoot { node: root });
        }
    }
    for (position, geometry) in geometries.iter().enumerate() {
        let index = GeometryIndex::new(position as u32);
        for (primitive, entry) in geometry.primitives.iter().enumerate() {
            if let Some(material) = entry.material
                && material.position() as usize >= materials.len()
            {
                return Err(ContentError::MaterialOutOfRange {
                    geometry: index,
                    primitive,
                });
            }
        }
    }
    for (position, material) in materials.iter().enumerate() {
        let index = MaterialIndex::new(position as u32);
        let maps = [
            material.base_color_map,
            material.metallic_roughness_map,
            material.normal_map,
            material.occlusion_map,
            material.emissive_map,
        ];
        if maps
            .into_iter()
            .flatten()
            .any(|image| image.position() as usize >= images.len())
        {
            return Err(ContentError::ImageOutOfRange { material: index });
        }
    }
    reachable_from_roots(roots, nodes)?;
    Ok(())
}

fn reachable_from_roots(roots: &[NodeIndex], nodes: &[Node]) -> Result<(), ContentError> {
    let mut visits = vec![0u32; nodes.len()];
    let mut stack = roots.to_vec();
    while let Some(node) = stack.pop() {
        let visits = &mut visits[node.position() as usize];
        *visits += 1;
        if *visits > 1 {
            return Err(ContentError::NotAForest { node });
        }
        stack.extend(nodes[node.position() as usize].children.iter().copied());
    }
    match visits.iter().position(|visits| *visits == 0) {
        Some(position) => Err(ContentError::NotAForest {
            node: NodeIndex::new(position as u32),
        }),
        None => Ok(()),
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
