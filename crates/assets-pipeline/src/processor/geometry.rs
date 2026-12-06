//! Turns geometry content into the packed geometry payload.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use assets::{
    CollisionMeshAsset, CollisionVertex, GeometryAsset, GpuPackedStaticVertexAttributes,
    GpuPackedStaticVertexPosition, MaterialAsset, MeshAsset, MeshBoundsAsset, MeshDetailAsset,
    MeshLodAsset, MeshletAsset, MeshletAssetBounds, ModelAsset, NodeAsset,
};
use meshopt::{Meshlet, VertexDataAdapter};
use mikktspace::Geometry;
use parry3d::{math::Vec3, transformation::try_convex_hull};

use crate::{
    AssetPipelineError,
    content::{
        CollisionContent, DetailContent, GeometryContent, HullContent, MaterialContent,
        MeshContent, ModelContent, PrimitiveContent, VertexContent,
    },
};

/// Settings that shape the packed geometry payload.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GeometryImportSettings {
    /// Bit pattern of the overdraw threshold of meshoptimizer.
    pub overdraw_threshold_bits: u32,
    /// Bit pattern of the cone weight of meshoptimizer.
    pub cone_weight_bits: u32,
    /// Values of the material a primitive falls back to.
    pub material_defaults: MaterialDefaults,
}

impl GeometryImportSettings {
    fn overdraw_threshold(&self) -> f32 {
        f32::from_bits(self.overdraw_threshold_bits)
    }

    fn cone_weight(&self) -> f32 {
        f32::from_bits(self.cone_weight_bits)
    }
}

impl Default for GeometryImportSettings {
    fn default() -> Self {
        Self {
            overdraw_threshold_bits: 1.05f32.to_bits(),
            cone_weight_bits: 0.5f32.to_bits(),
            material_defaults: MaterialDefaults::default(),
        }
    }
}

/// Values of the material a primitive falls back to, stored as bit patterns so
/// the settings stay hashable.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MaterialDefaults {
    /// Base color, RGBA.
    pub base_color_bits: [u32; 4],
    /// Metallic factor.
    pub metallic_bits: u32,
    /// Roughness factor.
    pub roughness_bits: u32,
    /// Emissive color, RGB.
    pub emissive_color_bits: [u32; 3],
    /// Emissive power.
    pub emissive_power_bits: u32,
}

impl Default for MaterialDefaults {
    fn default() -> Self {
        Self {
            base_color_bits: [1.0f32.to_bits(); 4],
            metallic_bits: 1.0f32.to_bits(),
            roughness_bits: 1.0f32.to_bits(),
            emissive_color_bits: [0.0f32.to_bits(); 3],
            emissive_power_bits: 1.0f32.to_bits(),
        }
    }
}

/// Packs geometry content into one payload.
///
/// The processor welds duplicate vertices, generates tangents, optimizes the
/// triangle order, and splits every detail level into meshlets of one triangle
/// strip. It trusts its input and reports content it cannot pack.
pub struct GeometryProcessor {
    settings: GeometryImportSettings,
}

impl GeometryProcessor {
    /// Creates a processor that packs with `settings`.
    #[must_use]
    pub fn new(settings: GeometryImportSettings) -> Self {
        Self { settings }
    }

    /// Packs `content` into one payload.
    pub fn process(&self, content: GeometryContent) -> Result<GeometryAsset, AssetPipelineError> {
        let materials = intern_materials(&content.materials);
        let mut asset = GeometryAsset {
            positions: Vec::new(),
            attributes: Vec::new(),
            collision_vertices: Vec::new(),
            collision_indices: Vec::new(),
            indices: Vec::new(),
            materials: Vec::new(),
            material_names: Vec::new(),
            meshlet_bounds: Vec::new(),
            meshlets: Vec::new(),
            details: Vec::new(),
            meshes: Vec::new(),
            mesh_names: Vec::new(),
            bounds: Vec::new(),
            collision_meshes: Vec::new(),
            models: Vec::new(),
            model_names: Vec::new(),
        };
        let pass = Pass {
            overdraw_threshold: self.settings.overdraw_threshold(),
            cone_weight: self.settings.cone_weight(),
            materials: &materials.remap,
        };
        for model in &content.models {
            pass.push_model(&mut asset, model)?;
        }
        asset.materials = materials.assets;
        asset.material_names = materials.names;
        #[cfg(debug_assertions)]
        check_invariants(&asset);
        Ok(asset)
    }
}

struct Pass<'a> {
    overdraw_threshold: f32,
    cone_weight: f32,
    materials: &'a [u32],
}

impl Pass<'_> {
    fn push_model(
        &self,
        asset: &mut GeometryAsset,
        model: &ModelContent,
    ) -> Result<(), AssetPipelineError> {
        let first_mesh = index(asset.meshes.len());
        for mesh in &model.meshes {
            self.push_mesh(asset, mesh)?;
        }
        let mesh_count = index(asset.meshes.len()) - first_mesh;
        let mut nodes = vec![
            NodeAsset {
                next_sibling: NodeAsset::NONE,
                first_child: NodeAsset::NONE,
            };
            model.nodes.len()
        ];
        let mut transformations = Vec::with_capacity(model.nodes.len());
        let mut node_names = Vec::with_capacity(model.nodes.len());
        for (position, node) in model.nodes.iter().enumerate() {
            transformations.push(node.transform);
            node_names.push(node.name.clone());
            if let Some(&first) = node.children.first() {
                nodes[position].first_child = first;
            }
            for pair in node.children.windows(2) {
                nodes
                    .get_mut(pair[0] as usize)
                    .expect("a node child link is inside the node array")
                    .next_sibling = pair[1];
            }
        }
        let node_meshes = model
            .node_meshes
            .iter()
            .map(|&(node, mesh)| (node, first_mesh + mesh))
            .collect();
        asset.models.push(ModelAsset {
            roots: model.roots.clone(),
            nodes,
            transformations,
            node_names,
            node_meshes,
            first_mesh,
            mesh_count,
        });
        asset.model_names.push(model.name.clone());
        Ok(())
    }

    fn push_mesh(
        &self,
        asset: &mut GeometryAsset,
        mesh: &MeshContent,
    ) -> Result<(), AssetPipelineError> {
        let first_detail = index(asset.details.len());
        let detail_count = index(mesh.details.len());
        asset.mesh_names.push(mesh.name.clone());
        let name_index = index(asset.mesh_names.len() - 1);
        let (collision_index, collision_count) = push_collision(asset, mesh.collision.as_ref())?;
        asset.meshes.push(MeshAsset {
            first_detail,
            detail_count,
            collision_index,
            collision_count,
            name_index,
        });
        asset.bounds.push(mesh_bounds(mesh));
        for detail in &mesh.details {
            self.push_detail(asset, detail)?;
        }
        Ok(())
    }

    fn push_detail(
        &self,
        asset: &mut GeometryAsset,
        detail: &DetailContent,
    ) -> Result<(), AssetPipelineError> {
        let lod = match &detail.primitives {
            Some(primitives) => Some(self.push_lod(asset, primitives)?),
            None => None,
        };
        asset.details.push(MeshDetailAsset {
            threshold: detail.threshold,
            lod,
        });
        Ok(())
    }

    fn push_lod(
        &self,
        asset: &mut GeometryAsset,
        primitives: &[PrimitiveContent],
    ) -> Result<MeshLodAsset, AssetPipelineError> {
        let first_meshlet = index(asset.meshlets.len());
        let (position_scale, uv_scale) = detail_scales(primitives)?;
        let mut ordered = primitives.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|primitive| primitive.material);
        for primitive in ordered {
            self.push_primitive(asset, primitive, position_scale, uv_scale)?;
        }
        let meshlet_count = index(asset.meshlets.len() - first_meshlet as usize);
        if meshlet_count == 0 {
            return Err(AssetPipelineError::Geometry(String::from(
                "a visible detail level has no triangles",
            )));
        }
        Ok(MeshLodAsset {
            first_meshlet,
            meshlet_count,
            position_scale,
            uv_scale,
        })
    }

    fn push_primitive(
        &self,
        asset: &mut GeometryAsset,
        primitive: &PrimitiveContent,
        position_scale: f32,
        uv_scale: f32,
    ) -> Result<(), AssetPipelineError> {
        debug_assert!(primitive.indices.len().is_multiple_of(3));
        debug_assert!(
            primitive
                .indices
                .iter()
                .all(|index| (*index as usize) < primitive.vertices.len())
        );
        let material_index = *self
            .materials
            .get(primitive.material as usize)
            .ok_or_else(|| {
                AssetPipelineError::Geometry(format!(
                    "a primitive names material {} and the content has {} materials",
                    primitive.material,
                    self.materials.len()
                ))
            })?;

        let welded = weld(primitive);
        let tangents = tangents(&welded);
        let (vertices, mut indices) = split(&welded, &tangents);
        indices = meshopt::optimize_vertex_cache(&indices, vertices.len());
        let positions = position_bytes(&vertices);
        let adapter =
            VertexDataAdapter::new(&positions, POSITION_STRIDE, 0).map_err(meshopt_error)?;
        meshopt::optimize_overdraw_in_place(&mut indices, &adapter, self.overdraw_threshold);
        let vertices = meshopt::optimize_vertex_fetch(&mut indices, &vertices);
        if indices.is_empty() {
            return Ok(());
        }

        let positions = position_bytes(&vertices);
        let adapter =
            VertexDataAdapter::new(&positions, POSITION_STRIDE, 0).map_err(meshopt_error)?;
        self.push_meshlets(
            asset,
            &vertices,
            &adapter,
            &indices,
            MeshletTarget {
                material_index,
                position_scale,
                uv_scale,
            },
        )
    }

    fn push_meshlets(
        &self,
        asset: &mut GeometryAsset,
        vertices: &[MeshVertex],
        adapter: &VertexDataAdapter<'_>,
        indices: &[u32],
        target: MeshletTarget,
    ) -> Result<(), AssetPipelineError> {
        let meshlets = meshopt::build_meshlets(
            indices,
            adapter,
            TARGET_VERTICES,
            TARGET_TRIANGLES,
            self.cone_weight,
        );
        let mut local = vec![u32::MAX; vertices.len()];
        let mut triangles = Vec::new();
        let mut parts = Vec::new();
        for meshlet in meshlets.iter() {
            triangles.clear();
            for triangle in meshlet.triangles.as_chunks::<3>().0 {
                triangles.push(triangle.map(|index| meshlet.vertices[usize::from(index)]));
            }
            parts.clear();
            strip_parts(&triangles, vertices.len(), 0..triangles.len(), &mut parts)?;
            for part in &parts {
                push_part(
                    asset,
                    adapter,
                    vertices,
                    &triangles[part.triangles.clone()],
                    &part.strip,
                    target,
                    &mut local,
                );
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct MeshletTarget {
    material_index: u32,
    position_scale: f32,
    uv_scale: f32,
}

const TARGET_VERTICES: usize = 64;
const TARGET_TRIANGLES: usize = 126;
const MAX_VERTICES: usize = 256;
const MAX_PRIMITIVES: usize = 256;
const POSITION_STRIDE: usize = size_of::<[f32; 3]>();

struct Materials {
    assets: Vec<MaterialAsset>,
    names: Vec<String>,
    remap: Vec<u32>,
}

fn intern_materials(materials: &[MaterialContent]) -> Materials {
    let mut unique: Vec<&MaterialContent> = Vec::new();
    let mut remap = Vec::with_capacity(materials.len());
    for material in materials {
        let position = match unique
            .iter()
            .position(|known| equal_material(known, material))
        {
            Some(position) => position,
            None => {
                unique.push(material);
                unique.len() - 1
            }
        };
        remap.push(index(position));
    }
    let names = unique
        .iter()
        .map(|material| material.name.clone())
        .collect();
    let assets = unique
        .iter()
        .enumerate()
        .map(|(position, material)| material_asset(material, index(position)))
        .collect();
    Materials {
        assets,
        names,
        remap,
    }
}

fn equal_material(left: &MaterialContent, right: &MaterialContent) -> bool {
    left.base_color == right.base_color
        && left.metallic == right.metallic
        && left.roughness == right.roughness
        && left.emissive_color == right.emissive_color
        && left.emissive_power == right.emissive_power
        && left.base_color_map == right.base_color_map
        && left.metallic_roughness_map == right.metallic_roughness_map
        && left.normal_map == right.normal_map
        && left.occlusion_map == right.occlusion_map
        && left.emissive_map == right.emissive_map
}

fn mesh_bounds(mesh: &MeshContent) -> MeshBoundsAsset {
    let mut minimum = [f32::INFINITY; 3];
    let mut maximum = [f32::NEG_INFINITY; 3];
    let mut any = false;
    for detail in &mesh.details {
        let Some(primitives) = &detail.primitives else {
            continue;
        };
        for primitive in primitives {
            for vertex in &primitive.vertices {
                any = true;
                for axis in 0..3 {
                    minimum[axis] = minimum[axis].min(vertex.position[axis]);
                    maximum[axis] = maximum[axis].max(vertex.position[axis]);
                }
            }
        }
    }
    if !any {
        return MeshBoundsAsset {
            center: [0.0; 3],
            radius: 0.0,
        };
    }
    let center = [0, 1, 2].map(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let mut radius = 0.0f32;
    for detail in &mesh.details {
        let Some(primitives) = &detail.primitives else {
            continue;
        };
        for primitive in primitives {
            for vertex in &primitive.vertices {
                radius = radius.max(length(offset(vertex.position, center)));
            }
        }
    }
    MeshBoundsAsset { center, radius }
}

fn material_asset(material: &MaterialContent, name_index: u32) -> MaterialAsset {
    MaterialAsset {
        name_index,
        base_color: material.base_color,
        metallic: material.metallic,
        roughness: material.roughness,
        emissive_color: material.emissive_color,
        emissive_power: material.emissive_power,
        base_color_map: material.base_color_map.clone(),
        metallic_roughness_map: material.metallic_roughness_map.clone(),
        normal_map: material.normal_map.clone(),
        occlusion_map: material.occlusion_map.clone(),
        emissive_map: material.emissive_map.clone(),
    }
}

#[derive(Clone, Copy, Default)]
struct MeshVertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    tangent: [f32; 4],
}

type WeldKey = ([u32; 3], [u32; 3], [u32; 2]);
type SplitKey = ([u32; 3], [u32; 3], [u32; 2], [u32; 4]);

struct Welded {
    vertices: Vec<VertexContent>,
    triangles: Vec<[u32; 3]>,
}

fn weld(primitive: &PrimitiveContent) -> Welded {
    let mut keys: BTreeMap<WeldKey, u32> = BTreeMap::new();
    let mut remap = Vec::with_capacity(primitive.vertices.len());
    let mut vertices: Vec<VertexContent> = Vec::new();
    for vertex in &primitive.vertices {
        let key = (
            float_bits3(vertex.position),
            float_bits3(vertex.normal),
            float_bits2(vertex.uv),
        );
        let welded = match keys.get(&key) {
            Some(&welded) => welded,
            None => {
                let welded = index(vertices.len());
                vertices.push(vertex.clone());
                keys.insert(key, welded);
                welded
            }
        };
        remap.push(welded);
    }
    let triangles = primitive
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|triangle| triangle.map(|vertex| remap[vertex as usize]))
        .collect();
    Welded {
        vertices,
        triangles,
    }
}

fn tangents(welded: &Welded) -> Vec<[f32; 4]> {
    let mut space = TangentSpace {
        welded,
        tangents: welded
            .vertices
            .iter()
            .map(|vertex| basis(vertex.normal))
            .collect(),
    };
    if !mikktspace::generate_tangents(&mut space) {
        space.tangents = welded
            .vertices
            .iter()
            .map(|vertex| basis(vertex.normal))
            .collect();
    }
    space.tangents
}

struct TangentSpace<'a> {
    welded: &'a Welded,
    tangents: Vec<[f32; 4]>,
}

impl TangentSpace<'_> {
    fn vertex(&self, face: usize, vert: usize) -> usize {
        self.welded.triangles[face][vert] as usize
    }
}

impl Geometry for TangentSpace<'_> {
    fn num_faces(&self) -> usize {
        self.welded.triangles.len()
    }

    fn num_vertices_of_face(&self, _face: usize) -> usize {
        3
    }

    fn position(&self, face: usize, vert: usize) -> [f32; 3] {
        self.welded.vertices[self.vertex(face, vert)].position
    }

    fn normal(&self, face: usize, vert: usize) -> [f32; 3] {
        self.welded.vertices[self.vertex(face, vert)].normal
    }

    fn tex_coord(&self, face: usize, vert: usize) -> [f32; 2] {
        self.welded.vertices[self.vertex(face, vert)].uv
    }

    fn set_tangent_encoded(&mut self, tangent: [f32; 4], face: usize, vert: usize) {
        let vertex = self.vertex(face, vert);
        self.tangents[vertex] = tangent;
    }
}

fn split(welded: &Welded, tangents: &[[f32; 4]]) -> (Vec<MeshVertex>, Vec<u32>) {
    let mut keys: BTreeMap<SplitKey, u32> = BTreeMap::new();
    let mut remap = Vec::with_capacity(welded.vertices.len());
    let mut vertices: Vec<MeshVertex> = Vec::new();
    for (position, vertex) in welded.vertices.iter().enumerate() {
        let tangent = tangents[position];
        let key = (
            float_bits3(vertex.position),
            float_bits3(vertex.normal),
            float_bits2(vertex.uv),
            tangent.map(f32::to_bits),
        );
        let split = match keys.get(&key) {
            Some(&split) => split,
            None => {
                let split = index(vertices.len());
                vertices.push(MeshVertex {
                    position: vertex.position,
                    normal: vertex.normal,
                    uv: vertex.uv,
                    tangent,
                });
                keys.insert(key, split);
                split
            }
        };
        remap.push(split);
    }
    let mut indices = Vec::with_capacity(welded.triangles.len() * 3);
    for triangle in &welded.triangles {
        indices.extend(triangle.map(|vertex| remap[vertex as usize]));
    }
    (vertices, indices)
}

fn position_bytes(vertices: &[MeshVertex]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(vertices.len() * POSITION_STRIDE);
    for vertex in vertices {
        for component in vertex.position {
            bytes.extend_from_slice(&component.to_ne_bytes());
        }
    }
    bytes
}

fn strip_parts(
    triangles: &[[u32; 3]],
    vertex_count: usize,
    range: Range<usize>,
    parts: &mut Vec<StripPart>,
) -> Result<(), AssetPipelineError> {
    if range.is_empty() {
        return Ok(());
    }
    let flat = triangles[range.clone()]
        .iter()
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    let strip = meshopt::stripify(&flat, vertex_count, 0).map_err(meshopt_error)?;
    if strip.len() <= MAX_PRIMITIVES + 2 || range.len() == 1 {
        parts.push(StripPart {
            triangles: range,
            strip,
        });
        return Ok(());
    }
    let middle = range.start + range.len() / 2;
    strip_parts(triangles, vertex_count, range.start..middle, parts)?;
    strip_parts(triangles, vertex_count, middle..range.end, parts)
}

struct StripPart {
    triangles: Range<usize>,
    strip: Vec<u32>,
}

fn push_part(
    asset: &mut GeometryAsset,
    adapter: &VertexDataAdapter<'_>,
    vertices: &[MeshVertex],
    triangles: &[[u32; 3]],
    strip: &[u32],
    target: MeshletTarget,
    local: &mut [u32],
) {
    let mut window: Vec<u32> = Vec::with_capacity(triangles.len() * 3);
    let mut meshlet_triangles: Vec<u8> = Vec::with_capacity(triangles.len() * 3);
    for triangle in triangles {
        for &vertex in triangle {
            let local_index = &mut local[vertex as usize];
            if *local_index == u32::MAX {
                *local_index = index(window.len());
                window.push(vertex);
            }
            meshlet_triangles.push(
                u8::try_from(*local_index).expect("a meshlet window holds at most 256 vertices"),
            );
        }
    }

    let bounds = meshlet_bounds(adapter, &window, &meshlet_triangles);
    let first_vertex = index(asset.positions.len());
    let (positions, attributes) =
        quantize(vertices, &window, target.position_scale, target.uv_scale);
    asset.positions.extend(positions);
    asset.attributes.extend(attributes);

    let first_index = index(asset.indices.len());
    asset.indices.extend(strip.iter().map(|vertex| {
        u8::try_from(local[*vertex as usize]).expect("a strip index is inside its window")
    }));
    let triangle_count = index(strip.len() - 2);
    debug_assert!(window.len() <= MAX_VERTICES);
    debug_assert!(triangle_count as usize <= MAX_PRIMITIVES);
    asset.meshlets.push(MeshletAsset {
        first_vertex,
        first_index,
        triangle_count,
        material_index: target.material_index,
    });
    asset.meshlet_bounds.push(bounds);

    for vertex in &window {
        local[*vertex as usize] = u32::MAX;
    }
}

fn meshlet_bounds(
    adapter: &VertexDataAdapter<'_>,
    window: &[u32],
    triangles: &[u8],
) -> MeshletAssetBounds {
    let bounds = meshopt::compute_meshlet_bounds(
        Meshlet {
            vertices: window,
            triangles,
        },
        adapter,
    );
    MeshletAssetBounds {
        center: bounds.center,
        radius: bounds.radius,
        cone_apex: bounds.cone_apex,
        cone_axis: bounds.cone_axis,
        cone_cutoff: bounds.cone_cutoff,
    }
}

fn push_collision(
    asset: &mut GeometryAsset,
    collision: Option<&CollisionContent>,
) -> Result<(Option<u32>, u32), AssetPipelineError> {
    let hulls = match collision {
        Some(collision) => &collision.hulls[..],
        None => return Ok((None, 0)),
    };
    if hulls.is_empty() {
        return Ok((None, 0));
    }
    let first = index(asset.collision_meshes.len());
    for source in hulls {
        let hull = convex_hull(source)?;
        let first_collision_vertex = index(asset.collision_vertices.len());
        let first_collision_index = index(asset.collision_indices.len());
        let collision_triangles = index(hull.indices.len() / 3);
        asset.collision_vertices.extend(
            hull.vertices
                .into_iter()
                .map(|position| CollisionVertex { position }),
        );
        asset.collision_indices.extend(hull.indices);
        asset.collision_meshes.push(CollisionMeshAsset {
            first_collision_vertex,
            first_collision_index,
            collision_triangles,
        });
    }
    Ok((Some(first), index(hulls.len())))
}

struct Hull {
    vertices: Vec<[f32; 3]>,
    indices: Vec<u16>,
}

const COPLANAR_TOLERANCE: f32 = 1e-6;

fn convex_hull(source: &HullContent) -> Result<Hull, AssetPipelineError> {
    let mut cloud: Vec<[f32; 3]> = Vec::with_capacity(source.vertices.len());
    let mut seen: BTreeSet<[u32; 3]> = BTreeSet::new();
    for vertex in &source.vertices {
        if !vertex.iter().all(|component| component.is_finite()) {
            return Err(AssetPipelineError::Geometry(String::from(
                "a collision hull has a non-finite vertex",
            )));
        }
        let point = vertex.map(|component| if component == 0.0 { 0.0 } else { component });
        if seen.insert(float_bits3(point)) {
            cloud.push(point);
        }
    }
    cloud.sort_by(compare_points);
    if cloud.len() < 4 {
        return Err(AssetPipelineError::Geometry(String::from(
            "a collision hull has fewer than four non-coplanar vertices",
        )));
    }

    let points = cloud
        .iter()
        .map(|point| Vec3::new(point[0], point[1], point[2]))
        .collect::<Vec<_>>();
    let (vertices, mut faces) = try_convex_hull(&points).map_err(|error| {
        AssetPipelineError::Geometry(format!("a collision hull is not convex: {error}"))
    })?;
    faces.retain(|face| !degenerate(&vertices, face));

    let mut used = vec![false; vertices.len()];
    for face in &faces {
        for index in face {
            used[*index as usize] = true;
        }
    }
    let mut hull = vertices
        .iter()
        .zip(&used)
        .filter(|(_, used)| **used)
        .map(|(point, _)| [point.x, point.y, point.z])
        .collect::<Vec<_>>();
    hull.sort_by(compare_points);
    if hull.len() < 4 || !non_coplanar(&hull) {
        return Err(AssetPipelineError::Geometry(String::from(
            "a collision hull has fewer than four non-coplanar vertices",
        )));
    }

    let position = |index: u32| -> Result<u16, AssetPipelineError> {
        let vertex = vertices[index as usize];
        let point = [vertex.x, vertex.y, vertex.z];
        let found = hull
            .binary_search_by(|candidate| compare_points(candidate, &point))
            .expect("a hull vertex is in the sorted hull");
        u16::try_from(found).map_err(|_| {
            AssetPipelineError::Geometry(String::from(
                "a collision hull has more than 65535 vertices",
            ))
        })
    };
    let mut indices = Vec::with_capacity(faces.len());
    for face in faces {
        indices.push([position(face[0])?, position(face[1])?, position(face[2])?]);
    }
    if indices.len() * 3 > usize::from(u16::MAX) {
        return Err(AssetPipelineError::Geometry(String::from(
            "a collision hull has more than 65535 local indices",
        )));
    }

    let mut volume = 0.0f32;
    for face in &indices {
        let [a, b, c] = face.map(|index| hull[usize::from(index)]);
        volume += dot(a, cross(b, c));
    }
    if volume < 0.0 {
        indices = indices
            .into_iter()
            .map(|face| [face[0], face[2], face[1]])
            .collect();
    }
    let mut indices = indices.into_iter().map(rotate).collect::<Vec<_>>();
    indices.sort_unstable();

    Ok(Hull {
        vertices: hull,
        indices: indices.into_iter().flatten().collect(),
    })
}

fn compare_points(left: &[f32; 3], right: &[f32; 3]) -> std::cmp::Ordering {
    left[0]
        .total_cmp(&right[0])
        .then(left[1].total_cmp(&right[1]))
        .then(left[2].total_cmp(&right[2]))
}

fn degenerate(vertices: &[Vec3], face: &[u32; 3]) -> bool {
    let [a, b, c] = face.map(|index| vertices[index as usize]);
    let normal = cross(
        offset([b.x, b.y, b.z], [a.x, a.y, a.z]),
        offset([c.x, c.y, c.z], [a.x, a.y, a.z]),
    );
    dot(normal, normal) == 0.0
}

fn rotate(face: [u16; 3]) -> [u16; 3] {
    if face[1] < face[0] && face[1] < face[2] {
        [face[1], face[2], face[0]]
    } else if face[2] < face[0] && face[2] < face[1] {
        [face[2], face[0], face[1]]
    } else {
        face
    }
}

fn non_coplanar(points: &[[f32; 3]]) -> bool {
    let Some((anchor, normal)) = hull_plane(points) else {
        return false;
    };
    let extent = points
        .iter()
        .flat_map(|point| point.iter())
        .fold(0.0f32, |current, component| current.max(component.abs()));
    points
        .iter()
        .any(|point| dot(offset(*point, anchor), normal).abs() > COPLANAR_TOLERANCE * extent)
}

fn hull_plane(points: &[[f32; 3]]) -> Option<([f32; 3], [f32; 3])> {
    let anchor = *points.first()?;
    let spread = |point: &[f32; 3]| dot(offset(*point, anchor), offset(*point, anchor));
    let second = *points
        .iter()
        .max_by(|left, right| spread(left).total_cmp(&spread(right)))?;
    let area = |point: &[f32; 3]| {
        let normal = cross(offset(second, anchor), offset(*point, anchor));
        dot(normal, normal)
    };
    let third = *points
        .iter()
        .max_by(|left, right| area(left).total_cmp(&area(right)))?;
    let normal = cross(offset(second, anchor), offset(third, anchor));
    (dot(normal, normal) > 0.0).then(|| (anchor, unit(normal)))
}

fn offset(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

fn dot(left: [f32; 3], right: [f32; 3]) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn quantize(
    vertices: &[MeshVertex],
    window: &[u32],
    position_scale: f32,
    uv_scale: f32,
) -> (
    Vec<GpuPackedStaticVertexPosition>,
    Vec<GpuPackedStaticVertexAttributes>,
) {
    let mut positions = Vec::with_capacity(window.len());
    let mut attributes = Vec::with_capacity(window.len());
    for &vertex in window {
        let source = vertices[vertex as usize];
        let normal = unit(source.normal);
        let tangent = unit([source.tangent[0], source.tangent[1], source.tangent[2]]);
        let sign = if source.tangent[3] < 0.0 {
            -32767
        } else {
            32767
        };
        positions.push(GpuPackedStaticVertexPosition::new(
            source
                .position
                .map(|component| quantize_unit(component, position_scale)),
        ));
        attributes.push(GpuPackedStaticVertexAttributes::new(
            normal.map(snorm),
            [
                snorm(tangent[0]),
                snorm(tangent[1]),
                snorm(tangent[2]),
                sign,
            ],
            source
                .uv
                .map(|component| quantize_unit(component, uv_scale)),
        ));
    }
    (positions, attributes)
}

fn quantize_unit(value: f32, scale: f32) -> i16 {
    ((value / scale).clamp(-1.0, 1.0) * 32767.0).round() as i16
}

fn detail_scales(primitives: &[PrimitiveContent]) -> Result<(f32, f32), AssetPipelineError> {
    let mut position = 0.0f32;
    let mut uv = 0.0f32;
    for primitive in primitives {
        for vertex in &primitive.vertices {
            for component in vertex.position {
                position = max_abs(position, component)?;
            }
            for component in vertex.uv {
                uv = max_abs(uv, component)?;
            }
        }
    }
    Ok((unit_scale(position), unit_scale(uv)))
}

fn max_abs(current: f32, component: f32) -> Result<f32, AssetPipelineError> {
    if !component.is_finite() {
        return Err(AssetPipelineError::Geometry(String::from(
            "a detail level has a non-finite vertex component",
        )));
    }
    Ok(current.max(component.abs()))
}

fn unit_scale(max_abs: f32) -> f32 {
    let exponent = max_abs.to_bits() & 0x7f80_0000;
    let mantissa = max_abs.to_bits() & 0x007f_ffff;
    let scale = match mantissa {
        0 => exponent,
        _ => exponent + 0x0080_0000,
    };
    f32::from_bits(scale).max(1.0)
}

fn snorm(value: f32) -> i16 {
    (value.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

fn basis(normal: [f32; 3]) -> [f32; 4] {
    let normal = unit(normal);
    let axis = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let tangent = unit(cross(axis, normal));
    [tangent[0], tangent[1], tangent[2], 1.0]
}

fn unit(vector: [f32; 3]) -> [f32; 3] {
    let length = length(vector);
    if length > 0.0 {
        vector.map(|value| value / length)
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn length(vector: [f32; 3]) -> f32 {
    dot(vector, vector).sqrt()
}

fn cross(left: [f32; 3], right: [f32; 3]) -> [f32; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

fn float_bits3(value: [f32; 3]) -> [u32; 3] {
    value.map(f32::to_bits)
}

fn float_bits2(value: [f32; 2]) -> [u32; 2] {
    value.map(f32::to_bits)
}

fn index(value: usize) -> u32 {
    u32::try_from(value).expect("a geometry stream fits in u32")
}

fn meshopt_error(error: meshopt::Error) -> AssetPipelineError {
    AssetPipelineError::Geometry(error.to_string())
}

#[cfg(debug_assertions)]
fn check_invariants(asset: &GeometryAsset) {
    assert_eq!(
        asset.positions.len(),
        asset.attributes.len(),
        "the position and attribute arrays are not parallel"
    );
    assert_eq!(
        asset.bounds.len(),
        asset.meshes.len(),
        "the bounds array is not parallel to the meshes"
    );
    assert_eq!(
        asset.meshlet_bounds.len(),
        asset.meshlets.len(),
        "the meshlet bounds array is not parallel to the meshlets"
    );
    assert_eq!(
        asset.model_names.len(),
        asset.models.len(),
        "the model name table is not parallel to the models"
    );

    cover(
        "detail",
        asset.details.len(),
        asset
            .meshes
            .iter()
            .map(|mesh| (mesh.first_detail, mesh.detail_count)),
    );
    cover(
        "mesh",
        asset.meshes.len(),
        asset
            .models
            .iter()
            .map(|model| (model.first_mesh, model.mesh_count)),
    );
    cover(
        "meshlet",
        asset.meshlets.len(),
        asset
            .details
            .iter()
            .filter_map(|detail| detail.lod)
            .map(|lod| (lod.first_meshlet, lod.meshlet_count)),
    );
    cover(
        "collision mesh",
        asset.collision_meshes.len(),
        asset.meshes.iter().filter_map(|mesh| {
            mesh.collision_index
                .map(|first| (first, mesh.collision_count))
        }),
    );

    for (position, mesh) in asset.meshes.iter().enumerate() {
        let first = mesh.first_detail as usize;
        let details = &asset.details[first..first + mesh.detail_count as usize];
        for pair in details.windows(2) {
            assert!(
                pair[0].threshold > pair[1].threshold,
                "the detail thresholds of mesh {position} are not strictly descending"
            );
        }
        if let Some((_, before)) = details.split_last() {
            for detail in before {
                assert!(
                    detail.lod.is_some(),
                    "a detail level of mesh {position} has no geometry and is not the last level"
                );
            }
        }
        match mesh.collision_index {
            Some(_) => assert!(
                mesh.collision_count >= 1,
                "the collider range of mesh {position} is empty"
            ),
            None => assert_eq!(
                mesh.collision_count, 0,
                "mesh {position} has hulls and no collider index"
            ),
        }
        assert!(
            (mesh.name_index as usize) < asset.mesh_names.len(),
            "the name index of mesh {position} is outside the mesh name table"
        );
    }

    for (position, material) in asset.materials.iter().enumerate() {
        assert!(
            (material.name_index as usize) < asset.material_names.len(),
            "the name index of material {position} is outside the material name table"
        );
    }
    for (position, meshlet) in asset.meshlets.iter().enumerate() {
        assert!(
            (meshlet.material_index as usize) < asset.materials.len(),
            "the material index of meshlet {position} is outside the material array"
        );
    }

    for (position, model) in asset.models.iter().enumerate() {
        let node_count = model.nodes.len();
        assert_eq!(
            model.transformations.len(),
            node_count,
            "the transformations of model {position} are not parallel to its nodes"
        );
        assert_eq!(
            model.node_names.len(),
            node_count,
            "the node names of model {position} are not parallel to its nodes"
        );
        let mut visits = vec![0u32; node_count];
        let mut linked = vec![false; node_count];
        let mut pending = model.roots.clone();
        while let Some(node) = pending.pop() {
            let index = node as usize;
            assert!(
                index < node_count,
                "a root or node link of model {position} is outside its node array"
            );
            visits[index] += 1;
            assert_eq!(
                visits[index], 1,
                "a node of model {position} is reached more than once from the roots"
            );
            let mut sibling = model.nodes[index].first_child;
            while sibling != NodeAsset::NONE {
                let link = sibling as usize;
                assert!(
                    link < node_count,
                    "a child link of model {position} is outside its node array"
                );
                assert!(
                    !linked[link],
                    "a node of model {position} has two parents or a link cycle"
                );
                linked[link] = true;
                pending.push(sibling);
                sibling = model.nodes[link].next_sibling;
            }
        }
        assert!(
            visits.iter().all(|count| *count == 1),
            "a node of model {position} is not reached from the roots"
        );
        for &(node, mesh) in &model.node_meshes {
            assert!(
                (node as usize) < node_count,
                "a node-mesh pair of model {position} names a node outside its node array"
            );
            assert!(
                mesh >= model.first_mesh && mesh < model.first_mesh + model.mesh_count,
                "a node-mesh pair of model {position} names a mesh outside its mesh range"
            );
        }
    }

    let mut next_vertex = 0usize;
    let mut next_index = 0usize;
    for (position, meshlet) in asset.meshlets.iter().enumerate() {
        assert_eq!(
            meshlet.first_vertex as usize, next_vertex,
            "the vertex windows of the meshlets do not cover the position array once"
        );
        assert_eq!(
            meshlet.first_index as usize, next_index,
            "the strips of the meshlets do not cover the index array once"
        );
        let first_index = meshlet.first_index as usize;
        let end_index = first_index + meshlet.triangle_count as usize + 2;
        assert!(
            end_index <= asset.indices.len(),
            "the strip of meshlet {position} is outside the index array"
        );
        let strip = &asset.indices[first_index..end_index];
        let window = strip
            .iter()
            .copied()
            .max()
            .map_or(0, |largest| usize::from(largest) + 1);
        for &index in strip {
            assert!(
                usize::from(index) < window,
                "a strip index of meshlet {position} is outside its vertex window"
            );
        }
        next_vertex += window;
        next_index = end_index;
    }
    assert_eq!(
        next_vertex,
        asset.positions.len(),
        "the meshlet windows do not cover the position array once"
    );
    assert_eq!(
        next_index,
        asset.indices.len(),
        "the meshlets do not cover the index array once"
    );
}

#[cfg(debug_assertions)]
fn cover(what: &str, length: usize, ranges: impl Iterator<Item = (u32, u32)>) {
    let mut covered = vec![0u8; length];
    for (first, count) in ranges {
        let first = first as usize;
        let end = first + count as usize;
        assert!(
            end <= length,
            "a {what} range ends at {end} and the array has {length}"
        );
        for slot in &mut covered[first..end] {
            *slot += 1;
        }
    }
    assert!(
        covered.iter().all(|count| *count == 1),
        "the {what} ranges do not cover the array once"
    );
}
