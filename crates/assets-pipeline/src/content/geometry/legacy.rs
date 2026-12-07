//! Geometry content read from a glTF source, replaced by [`super::Content`].

use assets::{ImageAssetId, NodeAssetTransform, Threshold};
use gltf::{Gltf, Material, Mesh, buffer};
use vfs::{Vfs, VfsPath};

use crate::{AssetImportError, Rejection, content::uri::load_uri};

use super::forest::build_model;
use super::primitives::material_content;
use super::unsupported::reject_unsupported;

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

/// One model: its node forest, the meshes its nodes draw, and the collision
/// groups they carry.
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
    /// The collision group each node carries, as (node, model-local group).
    pub node_colliders: Vec<(u32, u32)>,
    /// Every mesh the model's nodes draw.
    pub meshes: Vec<MeshContent>,
    /// Every collision group the model's nodes carry.
    pub colliders: Vec<ColliderContent>,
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
}

/// One authored detail level of a mesh.
#[derive(Debug, Clone)]
pub struct DetailContent {
    /// Threshold in 0..=100 per cent of screen height.
    pub threshold: Threshold,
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
#[derive(Debug, Clone, Default)]
pub struct VertexContent {
    /// Position in asset space.
    pub position: [f32; 3],
    /// Unit normal in asset space.
    pub normal: [f32; 3],
    /// UV set 0.
    pub uv: [f32; 2],
}

const _: () = assert!(std::mem::size_of::<VertexContent>() == 32);

/// The collision group one node carries.
#[derive(Debug, Clone)]
pub struct ColliderContent {
    /// One hull source per primitive of the collision object.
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
#[derive(Debug, Clone, PartialEq)]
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
        let gltf = Gltf::from_slice(&bytes)?;
        reject_unsupported(&gltf)?;
        let buffers = read_buffers(self.vfs, source, &gltf).await?;
        let scene = gltf
            .default_scene()
            .or_else(|| gltf.scenes().next())
            .ok_or(Rejection::NoScene)?;
        let stem = file_stem(source);
        let mut materials = Materials::new(&gltf, source, stem);

        let mut models = Vec::new();
        for root in scene.nodes() {
            models.push(build_model(stem, root, &buffers, &mut materials)?);
        }
        let mut names: Vec<&str> = Vec::with_capacity(models.len());
        for model in &models {
            if names.contains(&model.name.as_str()) {
                return Err(Rejection::DuplicateModelName {
                    name: model.name.clone(),
                }
                .into());
            }
            names.push(&model.name);
        }

        Ok(GeometryContent {
            models,
            materials: materials.list,
        })
    }
}

async fn read_buffers(
    vfs: &Vfs,
    source: &VfsPath,
    gltf: &Gltf,
) -> Result<Vec<Vec<u8>>, AssetImportError> {
    let mut buffers = Vec::with_capacity(gltf.buffers().len());
    for buffer in gltf.buffers() {
        let index = buffer.index();
        let data = match buffer.source() {
            buffer::Source::Bin => gltf
                .blob
                .clone()
                .ok_or(Rejection::BufferMissingData { buffer: index })?,
            buffer::Source::Uri(uri) => load_uri(vfs, source, uri).await?,
        };
        if data.len() < buffer.length() {
            return Err(Rejection::BufferTooShort {
                buffer: index,
                length: data.len(),
                declared: buffer.length(),
            }
            .into());
        }
        buffers.push(data);
    }
    Ok(buffers)
}

fn file_stem(source: &VfsPath) -> &str {
    let name = source
        .rsplit_once('/')
        .map_or(source.as_str(), |(_, name)| name);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

pub(super) struct Materials {
    glb: VfsPath,
    stem: String,
    list: Vec<MaterialContent>,
    default: Option<u32>,
}

impl Materials {
    fn new(gltf: &Gltf, glb: &VfsPath, stem: &str) -> Self {
        let list = gltf
            .materials()
            .map(|material| {
                let mut content = material_content(&material, glb);
                if content.name.is_empty() {
                    let index = material.index().expect("a source material has an index");
                    content.name = format!("{stem}_material_{index}");
                }
                content
            })
            .collect();
        Self {
            glb: glb.clone(),
            stem: stem.to_owned(),
            list,
            default: None,
        }
    }

    pub(super) fn material(&mut self, material: Material<'_>) -> u32 {
        match material.index() {
            Some(source) => u32::try_from(source).expect("a material count fits in u32"),
            None => match self.default {
                Some(position) => position,
                None => {
                    let mut content = material_content(&material, &self.glb);
                    if content.name.is_empty() {
                        content.name = format!("{}_material_default", self.stem);
                    }
                    let position = self.push(content);
                    self.default = Some(position);
                    position
                }
            },
        }
    }

    fn push(&mut self, material: MaterialContent) -> u32 {
        self.list.push(material);
        u32::try_from(self.list.len() - 1).expect("a material count fits in u32")
    }
}

pub(super) struct RawNode<'a> {
    pub(super) name: String,
    pub(super) transform: NodeAssetTransform,
    pub(super) mesh: Option<Mesh<'a>>,
    pub(super) children: Vec<usize>,
}

pub(super) fn content_index(value: usize) -> Result<u32, AssetImportError> {
    u32::try_from(value).map_err(|_| AssetImportError::from(Rejection::IndexOverflow))
}
