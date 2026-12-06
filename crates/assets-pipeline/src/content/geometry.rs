//! Geometry content read from a glTF source.

use std::mem;

use assets::{
    GlbImageSelector, ImageAssetId, ImageAssetPath, ImageAssetPurpose, NodeAssetTransform,
};
use gltf::{
    Accessor, Gltf, Material, Mesh, Node, Primitive, Semantic,
    accessor::{DataType, Item, Iter},
    buffer,
    mesh::Mode,
    scene::Transform,
    texture,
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
            .ok_or_else(|| AssetImportError::Geometry(String::from("glb has no scene")))?;
        let stem = file_stem(source);
        let mut materials = Materials {
            glb: source.clone(),
            list: Vec::new(),
        };

        let mut models = Vec::new();
        for (index, root) in scene.nodes().enumerate() {
            models.push(build_model(stem, index, root, &buffers, &mut materials)?);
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

const COLLISION_PREFIX: &str = "COL-";

type Matrix = [[f32; 4]; 4];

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
    materials: &mut Materials,
) -> Result<ModelContent, AssetImportError> {
    let mut raw = Vec::new();
    collect_nodes(&mut raw, root)?;
    validate_collision_objects(&raw)?;
    let mut world = vec![[[0.0; 4]; 4]; raw.len()];
    world_transforms(&raw, 0, None, &mut world);
    let collisions = pending_collisions(&raw)?;
    let mut builder = ModelBuilder {
        buffers,
        materials,
        nodes: Vec::new(),
        node_meshes: Vec::new(),
        meshes: Vec::new(),
        chains: Vec::new(),
        owners: Vec::new(),
    };
    let root_node = builder.emit(&raw, &root_group(&raw))?;
    builder.attach_collisions(&raw, &world, collisions)?;
    let name = match builder.nodes[0].name.is_empty() {
        true => format!("{stem}_{root_index}"),
        false => builder.nodes[0].name.clone(),
    };
    Ok(ModelContent {
        name,
        roots: vec![root_node],
        nodes: builder.nodes,
        node_meshes: builder.node_meshes,
        meshes: builder.meshes,
    })
}

#[derive(PartialEq, Eq)]
struct LevelKey {
    threshold: u8,
    mesh: usize,
    materials: Vec<Option<usize>>,
}

/// Identity of one mesh: its ordered detail chain.
#[derive(PartialEq, Eq)]
struct ChainKey(Vec<LevelKey>);

struct RawNode<'a> {
    name: String,
    transform: NodeAssetTransform,
    mesh: Option<Mesh<'a>>,
    children: Vec<usize>,
}

struct DetailGroup {
    key: Option<String>,
    owner: usize,
    levels: Vec<(u8, usize)>,
}

struct ModelBuilder<'a> {
    buffers: &'a [Vec<u8>],
    materials: &'a mut Materials,
    nodes: Vec<NodeContent>,
    node_meshes: Vec<(u32, u32)>,
    meshes: Vec<MeshContent>,
    chains: Vec<(ChainKey, u32)>,
    owners: Vec<(String, usize)>,
}

impl ModelBuilder<'_> {
    fn emit_children(
        &mut self,
        raw: &[RawNode<'_>],
        children: &[usize],
    ) -> Result<Vec<u32>, AssetImportError> {
        let groups = group_children(raw, children)?;
        let mut emitted = Vec::with_capacity(groups.len());
        for &child in children {
            if let Some(group) = groups.iter().find(|group| group.owner == child) {
                emitted.push(self.emit(raw, group)?);
            }
        }
        Ok(emitted)
    }

    fn emit(&mut self, raw: &[RawNode<'_>], group: &DetailGroup) -> Result<u32, AssetImportError> {
        let node = &raw[group.owner];
        let index = content_index(self.nodes.len())?;
        let name = match node.mesh {
            Some(_) => detail_name(&node.name).0,
            None => node.name.as_str(),
        };
        self.nodes.push(NodeContent {
            name: name.to_owned(),
            transform: node.transform,
            children: Vec::new(),
        });
        let children = self.emit_children(raw, &node.children)?;
        self.nodes[index as usize].children = children;
        if node.mesh.is_some() {
            let mesh = self.intern_mesh(raw, name, &group.levels)?;
            self.node_meshes.push((index, mesh));
            if !self.owners.iter().any(|(known, _)| known.as_str() == name) {
                self.owners.push((name.to_owned(), group.owner));
            }
        }
        Ok(index)
    }

    fn attach_collisions(
        &mut self,
        raw: &[RawNode<'_>],
        world: &[Matrix],
        sources: Vec<CollisionSource>,
    ) -> Result<(), AssetImportError> {
        for source in sources {
            let mesh = self
                .meshes
                .iter()
                .position(|mesh| mesh.name == source.base)
                .ok_or_else(|| {
                    AssetImportError::Geometry(format!(
                        "a collision object names the mesh {} that its model does not draw",
                        source.base
                    ))
                })?;
            let owner = self
                .owners
                .iter()
                .find(|(name, _)| *name == source.base)
                .expect("an interned mesh has an owning node")
                .1;
            let mut single = Vec::new();
            let mut numbered = Vec::new();
            for &(form, node) in &source.hulls {
                match form {
                    Some(index) => numbered.push((index, node)),
                    None => single.push(node),
                }
            }
            if !single.is_empty() && !numbered.is_empty() {
                return Err(AssetImportError::Geometry(format!(
                    "collision objects of {} mix the single and numbered forms",
                    source.base
                )));
            }
            let ordered = match single.is_empty() {
                true => {
                    if numbered.len() < 2 {
                        return Err(AssetImportError::Geometry(format!(
                            "collision objects of {} use the numbered form for one hull",
                            source.base
                        )));
                    }
                    numbered.sort_by_key(|&(index, _)| index);
                    if let Some(pair) = numbered.windows(2).find(|pair| pair[0].0 == pair[1].0) {
                        return Err(AssetImportError::Geometry(format!(
                            "collision objects of {} share hull index {}",
                            source.base, pair[0].0
                        )));
                    }
                    numbered.into_iter().map(|(_, node)| node).collect()
                }
                false => {
                    if single.len() > 1 {
                        return Err(AssetImportError::Geometry(format!(
                            "{} single collision objects name {}",
                            single.len(),
                            source.base
                        )));
                    }
                    single
                }
            };
            let mut hulls = Vec::with_capacity(ordered.len());
            for node in ordered {
                let collision = &raw[node];
                if !same_matrix(&world[node], &world[owner]) {
                    return Err(AssetImportError::Geometry(format!(
                        "collision object {} does not share the world transform of {}",
                        collision.name, source.base
                    )));
                }
                let hull_mesh = collision.mesh.as_ref().ok_or_else(|| {
                    AssetImportError::Geometry(format!(
                        "collision object {} has no mesh",
                        collision.name
                    ))
                })?;
                hulls.push(collision_hull(hull_mesh, self.buffers, &collision.name)?);
            }
            self.meshes[mesh].collision = Some(CollisionContent { hulls });
        }
        Ok(())
    }

    fn intern_mesh(
        &mut self,
        raw: &[RawNode<'_>],
        name: &str,
        levels: &[(u8, usize)],
    ) -> Result<u32, AssetImportError> {
        let key = ChainKey(
            levels
                .iter()
                .map(|&(threshold, node)| level_key(raw, threshold, node))
                .collect(),
        );
        if let Some((_, mesh)) = self.chains.iter().find(|(candidate, _)| *candidate == key) {
            return Ok(*mesh);
        }
        if self.meshes.iter().any(|mesh| mesh.name == name) {
            return Err(AssetImportError::Geometry(format!(
                "two meshes of one model are named {name}"
            )));
        }
        let index = content_index(self.meshes.len())?;
        let mut details = Vec::with_capacity(levels.len());
        for &(threshold, node) in levels {
            let mesh = raw[node]
                .mesh
                .as_ref()
                .expect("a detail level names a node with a mesh");
            let primitives = read_primitives(mesh, self.buffers, self.materials)?;
            details.push(DetailContent {
                threshold,
                primitives: (!primitives.is_empty()).then_some(primitives),
            });
        }
        let last = details.len().saturating_sub(1);
        for (position, detail) in details.iter().enumerate() {
            if detail.primitives.is_none() && position != last {
                return Err(AssetImportError::Geometry(format!(
                    "detail level {position} of {name} has no geometry and is not the last level"
                )));
            }
        }
        self.meshes.push(MeshContent {
            name: name.to_owned(),
            details,
            collision: None,
        });
        self.chains.push((key, index));
        Ok(index)
    }
}

fn level_key(raw: &[RawNode<'_>], threshold: u8, node: usize) -> LevelKey {
    let mesh = raw[node]
        .mesh
        .as_ref()
        .expect("a detail level names a node with a mesh");
    LevelKey {
        threshold,
        mesh: mesh.index(),
        materials: mesh
            .primitives()
            .map(|primitive| primitive.material().index())
            .collect(),
    }
}

fn collect_nodes<'a>(
    raw: &mut Vec<RawNode<'a>>,
    node: Node<'a>,
) -> Result<usize, AssetImportError> {
    let index = raw.len();
    let transform = node_transform(&node)?;
    let name = node.name().unwrap_or_default().to_owned();
    let mesh = node.mesh();
    raw.push(RawNode {
        name,
        transform,
        mesh,
        children: Vec::new(),
    });
    let mut children = Vec::new();
    for child in node.children() {
        children.push(collect_nodes(raw, child)?);
    }
    raw[index].children = children;
    Ok(index)
}

fn root_group(raw: &[RawNode<'_>]) -> DetailGroup {
    let levels = match raw[0].mesh {
        Some(_) => vec![(detail_name(&raw[0].name).1, 0)],
        None => Vec::new(),
    };
    DetailGroup {
        key: None,
        owner: 0,
        levels,
    }
}

fn group_children(
    raw: &[RawNode<'_>],
    children: &[usize],
) -> Result<Vec<DetailGroup>, AssetImportError> {
    let mut groups: Vec<DetailGroup> = Vec::new();
    for &child in children {
        let node = &raw[child];
        if is_collision(&node.name) {
            continue;
        }
        match node.mesh {
            Some(_) => {
                let (base, threshold) = detail_name(&node.name);
                match groups
                    .iter_mut()
                    .find(|group| group.key.as_deref() == Some(base))
                {
                    Some(group) => group.levels.push((threshold, child)),
                    None => groups.push(DetailGroup {
                        key: Some(base.to_owned()),
                        owner: child,
                        levels: vec![(threshold, child)],
                    }),
                }
            }
            None => groups.push(DetailGroup {
                key: None,
                owner: child,
                levels: Vec::new(),
            }),
        }
    }

    for group in &mut groups {
        if group.levels.len() < 2 {
            continue;
        }
        let key = group.key.clone().unwrap_or_default();
        for (position, &(threshold, _)) in group.levels.iter().enumerate() {
            if group.levels[position + 1..]
                .iter()
                .any(|&(other, _)| other == threshold)
            {
                return Err(AssetImportError::Geometry(format!(
                    "two detail objects of {key} have threshold {threshold}"
                )));
            }
        }
        group.levels.sort_by_key(|level| std::cmp::Reverse(level.0));
        group.owner = group.levels[0].1;
        for &(_, folded) in &group.levels[1..] {
            let node = &raw[folded];
            if !same_transform(node.transform, raw[group.owner].transform) {
                return Err(AssetImportError::Geometry(format!(
                    "detail object {} does not share the transform of {key}",
                    node.name
                )));
            }
            if !node.children.is_empty() {
                return Err(AssetImportError::Geometry(format!(
                    "detail object {} has children",
                    node.name
                )));
            }
        }
    }
    Ok(groups)
}

fn same_transform(left: NodeAssetTransform, right: NodeAssetTransform) -> bool {
    left.translate == right.translate && left.rotate == right.rotate && left.scale == right.scale
}

fn is_collision(name: &str) -> bool {
    name.starts_with(COLLISION_PREFIX)
}

fn validate_collision_objects(raw: &[RawNode<'_>]) -> Result<(), AssetImportError> {
    if is_collision(&raw[0].name) {
        return Err(AssetImportError::Geometry(format!(
            "collision object {} is a model root",
            raw[0].name
        )));
    }
    for node in raw {
        if is_collision(&node.name) && !node.children.is_empty() {
            return Err(AssetImportError::Geometry(format!(
                "collision object {} has children",
                node.name
            )));
        }
    }
    Ok(())
}

fn world_transforms(
    raw: &[RawNode<'_>],
    node: usize,
    parent: Option<&Matrix>,
    world: &mut [Matrix],
) {
    let transform = raw[node].transform;
    let local = composition(transform.translate, transform.rotate, transform.scale);
    let value = match parent {
        Some(parent) => multiply(parent, &local),
        None => local,
    };
    world[node] = value;
    for &child in &raw[node].children {
        world_transforms(raw, child, Some(&value), world);
    }
}

fn multiply(left: &Matrix, right: &Matrix) -> Matrix {
    let mut product = [[0.0; 4]; 4];
    for (column, values) in product.iter_mut().enumerate() {
        for (row, value) in values.iter_mut().enumerate() {
            *value = (0..4)
                .map(|axis| left[axis][row] * right[column][axis])
                .sum();
        }
    }
    product
}

struct CollisionSource {
    base: String,
    hulls: Vec<(Option<u32>, usize)>,
}

fn visual_bases(raw: &[RawNode<'_>]) -> Vec<String> {
    let mut bases: Vec<String> = Vec::new();
    for node in raw {
        if node.mesh.is_none() || is_collision(&node.name) {
            continue;
        }
        let base = detail_name(&node.name).0;
        if !bases.iter().any(|known| known.as_str() == base) {
            bases.push(base.to_owned());
        }
    }
    bases
}

fn pending_collisions(raw: &[RawNode<'_>]) -> Result<Vec<CollisionSource>, AssetImportError> {
    let bases = visual_bases(raw);
    let mut sources: Vec<CollisionSource> = Vec::new();
    for (node, entry) in raw.iter().enumerate() {
        if !is_collision(&entry.name) {
            continue;
        }
        let (base, form) = resolve_collision(&entry.name, &bases).ok_or_else(|| {
            AssetImportError::Geometry(format!(
                "collision object {} names no mesh of its model",
                entry.name
            ))
        })?;
        match sources.iter_mut().find(|source| source.base == base) {
            Some(source) => source.hulls.push((form, node)),
            None => sources.push(CollisionSource {
                base: base.to_owned(),
                hulls: vec![(form, node)],
            }),
        }
    }
    Ok(sources)
}

fn resolve_collision<'bases>(
    name: &str,
    bases: &'bases [String],
) -> Option<(&'bases str, Option<u32>)> {
    let name = name.strip_prefix(COLLISION_PREFIX)?;
    let mut resolved: Option<(&str, Option<u32>)> = None;
    for base in bases {
        let Some(rest) = name.strip_prefix(base.as_str()) else {
            continue;
        };
        let Some(index) = hull_index(rest) else {
            continue;
        };
        match resolved {
            Some((known, _)) if known.len() >= base.len() => {}
            _ => resolved = Some((base.as_str(), index)),
        }
    }
    resolved
}

fn hull_index(rest: &str) -> Option<Option<u32>> {
    if rest.is_empty() {
        return Some(None);
    }
    let digits = rest.strip_prefix('-')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().map(Some)
}

fn collision_hull(
    mesh: &Mesh<'_>,
    buffers: &[Vec<u8>],
    name: &str,
) -> Result<HullContent, AssetImportError> {
    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for primitive in mesh.primitives() {
        let positions = attribute::<[f32; 3]>(&primitive, &Semantic::Positions, buffers)?;
        let count = content_index(positions.len())?;
        let offset = content_index(vertices.len())?;
        let primitive_indices = match primitive.indices() {
            Some(accessor) => read_indices(accessor, buffers)?,
            None => (0..count).collect(),
        };
        validate_indices(&primitive_indices, positions.len())?;
        vertices.extend(positions.into_iter().map(into_z_up));
        for index in primitive_indices {
            indices.push(index.checked_add(offset).ok_or_else(|| {
                AssetImportError::Geometry(format!(
                    "collision object {name} has more than u32::MAX vertices"
                ))
            })?);
        }
    }
    if indices.is_empty() {
        return Err(AssetImportError::Geometry(format!(
            "collision object {name} has no triangles"
        )));
    }
    Ok(HullContent { vertices, indices })
}

fn detail_name(name: &str) -> (&str, u8) {
    detail_suffix(name).unwrap_or((name, 0))
}

fn detail_suffix(name: &str) -> Option<(&str, u8)> {
    let (base, digits) = name.rsplit_once('-')?;
    if base.is_empty() || digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let threshold = u8::try_from(digits.parse::<u32>().ok()?).ok()?;
    (threshold <= 100).then_some((base, threshold))
}

struct Materials {
    glb: VfsPath,
    list: Vec<MaterialContent>,
}

impl Materials {
    fn intern(&mut self, material: MaterialContent) -> u32 {
        let index = match self.list.iter().position(|known| *known == material) {
            Some(index) => index,
            None => {
                self.list.push(material);
                self.list.len() - 1
            }
        };
        u32::try_from(index).expect("a material count fits in u32")
    }
}

fn read_primitives(
    mesh: &Mesh<'_>,
    buffers: &[Vec<u8>],
    materials: &mut Materials,
) -> Result<Vec<PrimitiveContent>, AssetImportError> {
    mesh.primitives()
        .map(|primitive| read_primitive(&primitive, buffers, materials))
        .collect()
}

fn read_primitive(
    primitive: &Primitive<'_>,
    buffers: &[Vec<u8>],
    materials: &mut Materials,
) -> Result<PrimitiveContent, AssetImportError> {
    let positions = attribute::<[f32; 3]>(primitive, &Semantic::Positions, buffers)?;
    if positions.is_empty() {
        return Err(AssetImportError::Geometry(String::from(
            "primitive has no positions",
        )));
    }
    let normals = attribute::<[f32; 3]>(primitive, &Semantic::Normals, buffers)?;
    if !normals.is_empty() && normals.len() != positions.len() {
        return Err(AssetImportError::Geometry(format!(
            "primitive has {} normals and {} positions",
            normals.len(),
            positions.len()
        )));
    }
    let uvs = attribute::<[f32; 2]>(primitive, &Semantic::TexCoords(0), buffers)?;
    if !uvs.is_empty() && uvs.len() != positions.len() {
        return Err(AssetImportError::Geometry(String::from(
            "primitive has fewer UVs than vertices",
        )));
    }

    let positions = positions.into_iter().map(into_z_up).collect::<Vec<_>>();
    let indices = match primitive.indices() {
        Some(accessor) => read_indices(accessor, buffers)?,
        None => {
            let count = content_index(positions.len())?;
            (0..count).collect()
        }
    };
    validate_indices(&indices, positions.len())?;

    let normals = match normals.is_empty() {
        true => area_weighted_normals(&positions, &indices),
        false => normals.into_iter().map(into_z_up).collect(),
    };

    let mut vertices = Vec::with_capacity(positions.len());
    for (index, position) in positions.iter().enumerate() {
        vertices.push(VertexContent {
            position: *position,
            normal: normals[index],
            uv: uvs.get(index).copied().unwrap_or([0.0, 0.0]),
        });
    }

    let material = material_content(&primitive.material(), &materials.glb);

    Ok(PrimitiveContent {
        material: materials.intern(material),
        vertices,
        indices,
    })
}

fn validate_indices(indices: &[u32], vertex_count: usize) -> Result<(), AssetImportError> {
    if !indices.len().is_multiple_of(3) {
        return Err(AssetImportError::Geometry(format!(
            "primitive has {} indices and that is not a multiple of three",
            indices.len()
        )));
    }
    if let Some(index) = indices
        .iter()
        .find(|index| u64::from(**index) >= vertex_count as u64)
    {
        return Err(AssetImportError::Geometry(format!(
            "primitive index {index} is outside its {vertex_count} vertices"
        )));
    }
    Ok(())
}

fn area_weighted_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut normals = vec![[0.0; 3]; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [first, second, third] = triangle.map(|index| positions[index as usize]);
        let normal = cross(difference(second, first), difference(third, first));
        for index in triangle {
            let accumulated = &mut normals[*index as usize];
            for axis in 0..3 {
                accumulated[axis] += normal[axis];
            }
        }
    }
    normals.into_iter().map(unit_vector).collect()
}

fn difference(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

fn cross(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [
        left[1].mul_add(right[2], -left[2] * right[1]),
        left[2].mul_add(right[0], -left[0] * right[2]),
        left[0].mul_add(right[1], -left[1] * right[0]),
    ]
}

fn unit_vector(vector: [f32; 3]) -> [f32; 3] {
    let length = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    match length > 0.0 {
        true => vector.map(|value| value / length),
        false => [0.0, 0.0, 1.0],
    }
}

fn material_content(material: &Material<'_>, glb: &VfsPath) -> MaterialContent {
    let pbr = material.pbr_metallic_roughness();
    MaterialContent {
        name: material.name().unwrap_or_default().to_owned(),
        base_color: pbr.base_color_factor(),
        metallic: pbr.metallic_factor(),
        roughness: pbr.roughness_factor(),
        emissive_color: material.emissive_factor(),
        emissive_power: material.emissive_strength().unwrap_or(1.0),
        base_color_map: pbr
            .base_color_texture()
            .map(|info| image_id(glb, &info.texture(), ImageAssetPurpose::Texture)),
        metallic_roughness_map: pbr
            .metallic_roughness_texture()
            .map(|info| image_id(glb, &info.texture(), ImageAssetPurpose::NonColor)),
        normal_map: material
            .normal_texture()
            .map(|texture| image_id(glb, &texture.texture(), ImageAssetPurpose::Normal)),
        occlusion_map: material
            .occlusion_texture()
            .map(|texture| image_id(glb, &texture.texture(), ImageAssetPurpose::NonColor)),
        emissive_map: material
            .emissive_texture()
            .map(|info| image_id(glb, &info.texture(), ImageAssetPurpose::Texture)),
    }
}

fn image_id(
    glb: &VfsPath,
    texture: &texture::Texture<'_>,
    purpose: ImageAssetPurpose,
) -> ImageAssetId {
    ImageAssetId::new(
        ImageAssetPath::Glb {
            glb: glb.clone(),
            image: GlbImageSelector::Index(texture.source().index()),
        },
        purpose,
    )
    .with_mips(true)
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
