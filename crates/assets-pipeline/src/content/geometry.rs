//! Geometry content read from a glTF source.

use std::mem;

use assets::{ImageAssetId, NodeAssetTransform};
use gltf::{
    Accessor, Gltf, Mesh, Node, Primitive, Semantic,
    accessor::{DataType, Item, Iter},
    buffer,
    mesh::Mode,
    scene::Transform,
};
use vfs::{Vfs, VfsPath};

use crate::{AssetImportError, content::uri::load_uri};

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
        let gltf = Gltf::from_slice(&bytes)?;
        reject_unsupported(&gltf)?;
        let buffers = read_buffers(self.vfs, source, &gltf).await?;
        let scene = gltf
            .default_scene()
            .or_else(|| gltf.scenes().next())
            .ok_or_else(|| AssetImportError::Geometry(String::from("glb has no scene")))?;
        let stem = file_stem(source);

        let mut models = Vec::new();
        for (index, root) in scene.nodes().enumerate() {
            models.push(build_model(stem, index, root, &buffers)?);
        }
        let mut names: Vec<&str> = Vec::with_capacity(models.len());
        for model in &models {
            if names.contains(&model.name.as_str()) {
                return Err(AssetImportError::Geometry(format!(
                    "two models are named {}",
                    model.name
                )));
            }
            names.push(&model.name);
        }

        Ok(GeometryContent {
            models,
            materials: Vec::new(),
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
            buffer::Source::Bin => gltf.blob.clone().ok_or_else(|| {
                AssetImportError::Geometry(format!("buffer {index} has no binary chunk"))
            })?,
            buffer::Source::Uri(uri) => load_uri(vfs, source, uri).await?,
        };
        if data.len() < buffer.length() {
            return Err(AssetImportError::Geometry(format!(
                "buffer {index} has {} bytes and declares {}",
                data.len(),
                buffer.length()
            )));
        }
        buffers.push(data);
    }
    Ok(buffers)
}

fn unsupported(feature: &str) -> AssetImportError {
    AssetImportError::UnsupportedFeature(feature.to_owned())
}

const TEXTURE_TRANSFORM: &str = "KHR_texture_transform";

fn reject_unsupported(gltf: &Gltf) -> Result<(), AssetImportError> {
    if gltf.skins().next().is_some() {
        return Err(unsupported("skins"));
    }
    if gltf.animations().next().is_some() {
        return Err(unsupported("animations"));
    }
    if has_texture_transform(gltf) {
        return Err(unsupported(TEXTURE_TRANSFORM));
    }

    for mesh in gltf.meshes() {
        if mesh.weights().is_some() {
            return Err(unsupported("morph targets"));
        }
        for primitive in mesh.primitives() {
            if primitive.morph_targets().next().is_some() {
                return Err(unsupported("morph targets"));
            }
            if let Some(feature) = non_triangle_mode(primitive.mode()) {
                return Err(unsupported(feature));
            }
            if primitive.get(&Semantic::TexCoords(1)).is_some() {
                return Err(unsupported("a second UV set"));
            }
            if primitive.material().normal_texture().is_some()
                && primitive.get(&Semantic::TexCoords(0)).is_none()
            {
                return Err(unsupported("a normal map without UV set 0"));
            }
        }
    }
    Ok(())
}

fn non_triangle_mode(mode: Mode) -> Option<&'static str> {
    match mode {
        Mode::Points => Some("points"),
        Mode::Lines => Some("lines"),
        Mode::LineLoop => Some("line loops"),
        Mode::LineStrip => Some("line strips"),
        Mode::TriangleStrip => Some("triangle strips"),
        Mode::TriangleFan => Some("triangle fans"),
        Mode::Triangles => None,
    }
}

fn has_texture_transform(gltf: &Gltf) -> bool {
    if gltf
        .extensions_used()
        .chain(gltf.extensions_required())
        .any(|name| name == TEXTURE_TRANSFORM)
    {
        return true;
    }

    gltf.document.as_json().materials.iter().any(|material| {
        let pbr = &material.pbr_metallic_roughness;
        let infos = [
            &pbr.base_color_texture,
            &pbr.metallic_roughness_texture,
            &material.emissive_texture,
        ];
        let transformed = infos.into_iter().flatten().any(|info| {
            info.extensions
                .as_ref()
                .is_some_and(|extensions| extensions.texture_transform.is_some())
        });
        let normal = material
            .normal_texture
            .as_ref()
            .and_then(|texture| texture.extensions.as_ref())
            .is_some_and(|extensions| extensions.others.contains_key(TEXTURE_TRANSFORM));
        let occlusion = material
            .occlusion_texture
            .as_ref()
            .and_then(|texture| texture.extensions.as_ref())
            .is_some_and(|extensions| extensions.others.contains_key(TEXTURE_TRANSFORM));
        transformed || normal || occlusion
    })
}

const MATRIX_TOLERANCE: f32 = 1e-4;

fn into_z_up(vector: [f32; 3]) -> [f32; 3] {
    [vector[0], -vector[2], vector[1]]
}

fn scale_into_z_up(scale: [f32; 3]) -> [f32; 3] {
    [scale[0], scale[2], scale[1]]
}

fn axis_into_z_up(value: [f32; 4]) -> [f32; 4] {
    let [x, y, z, w] = value;
    let [x, y, z] = into_z_up([x, y, z]);
    [x, y, z, w]
}

fn matrix_into_z_up(matrix: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let rotated = matrix.map(axis_into_z_up);
    let negated = rotated[2].map(|value| -value);
    [rotated[0], negated, rotated[1], rotated[3]]
}

fn node_transform(node: &Node<'_>) -> Result<NodeAssetTransform, AssetImportError> {
    match node.transform() {
        Transform::Decomposed {
            translation,
            rotation,
            scale,
        } => {
            if scale.contains(&0.0) {
                return Err(unsupported("zero scale"));
            }
            Ok(NodeAssetTransform {
                translate: into_z_up(translation),
                rotate: axis_into_z_up(rotation),
                scale: scale_into_z_up(scale),
            })
        }
        Transform::Matrix { matrix } => {
            if column_scale(&matrix).contains(&0.0) {
                return Err(unsupported("zero scale"));
            }

            let (translate, rotate, scale) = Transform::Matrix { matrix }.decomposed();
            if !same_matrix(&matrix, &composition(translate, rotate, scale)) {
                return Err(unsupported("node matrix shear"));
            }

            let (translate, rotate, scale) = Transform::Matrix {
                matrix: matrix_into_z_up(matrix),
            }
            .decomposed();
            Ok(NodeAssetTransform {
                translate,
                rotate,
                scale,
            })
        }
    }
}

fn column_scale(matrix: &[[f32; 4]; 4]) -> [f32; 3] {
    [0, 1, 2].map(|column| {
        let [x, y, z, _] = matrix[column];
        x.mul_add(x, y.mul_add(y, z * z)).sqrt()
    })
}

fn composition(translate: [f32; 3], rotate: [f32; 4], scale: [f32; 3]) -> [[f32; 4]; 4] {
    let [x, y, z, w] = rotate;
    let rotation = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];

    let mut matrix = [[0.0; 4]; 4];
    for column in 0..3 {
        for row in 0..3 {
            matrix[column][row] = rotation[row][column] * scale[column];
        }
    }
    matrix[3] = [translate[0], translate[1], translate[2], 1.0];
    matrix
}

fn same_matrix(left: &[[f32; 4]; 4], right: &[[f32; 4]; 4]) -> bool {
    left.iter()
        .flatten()
        .zip(right.iter().flatten())
        .all(|(left, right)| {
            (left - right).abs() <= MATRIX_TOLERANCE * (1.0 + left.abs().max(right.abs()))
        })
}

fn build_model(
    stem: &str,
    root_index: usize,
    root: Node<'_>,
    buffers: &[Vec<u8>],
) -> Result<ModelContent, AssetImportError> {
    let name = root
        .name()
        .map_or_else(|| format!("{stem}_{root_index}"), str::to_owned);
    let mut model = ModelContent {
        name,
        roots: vec![0],
        nodes: Vec::new(),
        node_meshes: Vec::new(),
        meshes: Vec::new(),
    };
    push_node(&mut model, root, buffers)?;
    Ok(model)
}

fn push_node(
    model: &mut ModelContent,
    node: Node<'_>,
    buffers: &[Vec<u8>],
) -> Result<u32, AssetImportError> {
    let index = content_index(model.nodes.len())?;
    let name = node.name().unwrap_or_default();
    model.nodes.push(NodeContent {
        name: name.to_owned(),
        transform: node_transform(&node)?,
        children: Vec::new(),
    });

    if let Some(mesh) = node.mesh() {
        let mesh_index = content_index(model.meshes.len())?;
        model.meshes.push(MeshContent {
            name: name.to_owned(),
            details: vec![DetailContent {
                threshold: 0,
                primitives: Some(read_primitives(mesh, buffers)?),
            }],
            collision: None,
        });
        model.node_meshes.push((index, mesh_index));
    }

    let mut children = Vec::new();
    for child in node.children() {
        children.push(push_node(model, child, buffers)?);
    }
    model.nodes[index as usize].children = children;
    Ok(index)
}

fn read_primitives(
    mesh: Mesh<'_>,
    buffers: &[Vec<u8>],
) -> Result<Vec<PrimitiveContent>, AssetImportError> {
    mesh.primitives()
        .map(|primitive| read_primitive(&primitive, buffers))
        .collect()
}

fn read_primitive(
    primitive: &Primitive<'_>,
    buffers: &[Vec<u8>],
) -> Result<PrimitiveContent, AssetImportError> {
    let positions = attribute::<[f32; 3]>(primitive, &Semantic::Positions, buffers)?;
    if positions.is_empty() {
        return Err(AssetImportError::Geometry(String::from(
            "primitive has no positions",
        )));
    }
    let normals = attribute::<[f32; 3]>(primitive, &Semantic::Normals, buffers)?;
    if normals.len() != positions.len() {
        return Err(AssetImportError::UnsupportedFeature(String::from(
            "primitive without normals",
        )));
    }
    let uvs = attribute::<[f32; 2]>(primitive, &Semantic::TexCoords(0), buffers)?;
    if !uvs.is_empty() && uvs.len() != positions.len() {
        return Err(AssetImportError::Geometry(String::from(
            "primitive has fewer UVs than vertices",
        )));
    }

    let mut vertices = Vec::with_capacity(positions.len());
    for (index, position) in positions.iter().enumerate() {
        vertices.push(VertexContent {
            position: into_z_up(*position),
            normal: into_z_up(normals[index]),
            uv: uvs.get(index).copied().unwrap_or([0.0, 0.0]),
        });
    }

    let indices = match primitive.indices() {
        Some(accessor) => read_indices(accessor, buffers)?,
        None => {
            let count = content_index(positions.len())?;
            (0..count).collect()
        }
    };

    Ok(PrimitiveContent {
        material: 0,
        vertices,
        indices,
    })
}

fn attribute<T: Item>(
    primitive: &Primitive<'_>,
    semantic: &Semantic,
    buffers: &[Vec<u8>],
) -> Result<Vec<T>, AssetImportError> {
    match primitive.get(semantic) {
        Some(accessor) => read_accessor(accessor, buffers),
        None => Ok(Vec::new()),
    }
}

fn read_indices(accessor: Accessor<'_>, buffers: &[Vec<u8>]) -> Result<Vec<u32>, AssetImportError> {
    match accessor.data_type() {
        DataType::U8 => Ok(read_accessor::<u8>(accessor, buffers)?
            .into_iter()
            .map(u32::from)
            .collect()),
        DataType::U16 => Ok(read_accessor::<u16>(accessor, buffers)?
            .into_iter()
            .map(u32::from)
            .collect()),
        DataType::U32 => read_accessor(accessor, buffers),
        data_type => Err(AssetImportError::Geometry(format!(
            "index accessor {} has component type {data_type:?}",
            accessor.index()
        ))),
    }
}

fn read_accessor<'s, 'a, T: Item>(
    accessor: Accessor<'a>,
    buffers: &'s [Vec<u8>],
) -> Result<Vec<T>, AssetImportError> {
    let index = accessor.index();
    if accessor.view().is_none() && accessor.sparse().is_none() {
        return Err(AssetImportError::Geometry(format!(
            "accessor {index} has no buffer view and no sparse data"
        )));
    }
    if mem::size_of::<T>() != accessor.size() {
        return Err(AssetImportError::Geometry(format!(
            "accessor {index} has an unexpected layout"
        )));
    }
    let values = Iter::<T>::new(accessor.clone(), |buffer| {
        buffers.get(buffer.index()).map(Vec::as_slice)
    })
    .ok_or_else(|| AssetImportError::Geometry(format!("accessor {index} cannot be read")))?
    .collect::<Vec<T>>();
    if values.len() != accessor.count() {
        return Err(AssetImportError::Geometry(format!(
            "accessor {index} has {} values and declares {}",
            values.len(),
            accessor.count()
        )));
    }
    Ok(values)
}

fn content_index(value: usize) -> Result<u32, AssetImportError> {
    u32::try_from(value).map_err(|_| {
        AssetImportError::Geometry(String::from("model has more than u32::MAX nodes or meshes"))
    })
}

fn file_stem(source: &VfsPath) -> &str {
    let name = source
        .rsplit_once('/')
        .map_or(source.as_str(), |(_, name)| name);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}
