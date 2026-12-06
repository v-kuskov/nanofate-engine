//! Turns geometry content into the packed geometry payload.

mod hull;

use std::{collections::BTreeMap, hash::Hasher, ops::Range};

use assets::{
    DetailRecord, DetailWriter, GeometryAsset, GeometryAssetBuilder,
    GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, HullRecord, LodWriter,
    MaterialAsset, MaterialRecord, MeshBoundsAsset, MeshRecord, MeshWriter, MeshletAssetBounds,
    MeshletRecord, ModelRecord, ModelWriter, NodeAsset, oct_encode,
};
use meshopt::{Meshlet, VertexDataAdapter};
use mikktspace::Geometry;
use xxhash_rust::xxh3;

use crate::{
    AssetPipelineError, Rejection,
    content::{
        ColliderContent, DetailContent, GeometryContent, MaterialContent, MeshContent,
        ModelContent, PrimitiveContent, VertexContent,
    },
    math::{cross, difference, length, unit_vector},
};

/// Settings that shape the packed geometry payload.
#[derive(Debug, Clone, PartialEq)]
pub struct GeometryImportSettings {
    /// Overdraw threshold of meshoptimizer.
    pub overdraw_threshold: f32,
    /// Cone weight of meshoptimizer.
    pub cone_weight: f32,
}

impl GeometryImportSettings {
    /// Returns the fingerprint that identifies this settings value.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = xxh3::Xxh3Default::new();
        hasher.write(&self.overdraw_threshold.to_bits().to_le_bytes());
        hasher.write(&self.cone_weight.to_bits().to_le_bytes());
        hasher.finish()
    }
}

impl Default for GeometryImportSettings {
    fn default() -> Self {
        Self {
            overdraw_threshold: 1.05,
            cone_weight: 0.5,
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
        check_materials(&content)?;
        let mut builder = GeometryAssetBuilder::new();
        for material in &content.materials {
            builder.push_material(MaterialRecord {
                name: material.name.clone(),
                material: material_asset(material),
            });
        }
        for model in &content.models {
            self.push_model(&mut builder, model)?;
        }
        Ok(builder.finish())
    }

    fn push_model(
        &self,
        builder: &mut GeometryAssetBuilder,
        model: &ModelContent,
    ) -> Result<(), AssetPipelineError> {
        let nodes = node_links(model);
        let transformations = model
            .nodes
            .iter()
            .map(|node| node.transform)
            .collect::<Vec<_>>();
        let node_names = model
            .nodes
            .iter()
            .map(|node| node.name.clone())
            .collect::<Vec<_>>();
        let mut writer = builder.push_model(ModelRecord {
            name: &model.name,
            roots: &model.roots,
            nodes: &nodes,
            transformations: &transformations,
            node_names: &node_names,
            node_meshes: &model.node_meshes,
            node_colliders: &model.node_colliders,
        });
        for mesh in &model.meshes {
            self.push_mesh(&mut writer, mesh)?;
        }
        for collider in &model.colliders {
            self.push_collider(&mut writer, collider)?;
        }
        Ok(())
    }

    fn push_collider(
        &self,
        model: &mut ModelWriter<'_>,
        collider: &ColliderContent,
    ) -> Result<(), AssetPipelineError> {
        let mut writer = model.push_collider();
        for source in &collider.hulls {
            let hull = hull::hull(source)?;
            writer.push_hull(HullRecord {
                vertices: &hull.vertices,
                indices: &hull.indices,
            });
        }
        Ok(())
    }

    fn push_mesh(
        &self,
        model: &mut ModelWriter<'_>,
        mesh: &MeshContent,
    ) -> Result<(), AssetPipelineError> {
        let bounds = mesh_bounds(mesh);
        let mut writer = model.push_mesh(MeshRecord {
            name: &mesh.name,
            bounds,
        });
        for (position, detail) in mesh.details.iter().enumerate() {
            let is_last = position + 1 == mesh.details.len();
            self.push_detail(&mut writer, &mesh.name, detail, bounds, is_last)?;
        }
        Ok(())
    }

    fn push_detail(
        &self,
        mesh: &mut MeshWriter<'_>,
        name: &str,
        detail: &DetailContent,
        bounds: MeshBoundsAsset,
        is_last: bool,
    ) -> Result<(), AssetPipelineError> {
        let mut writer = mesh.push_detail(DetailRecord {
            threshold: detail.threshold,
        });
        match &detail.primitives {
            Some(primitives) if has_triangles(primitives) => {
                self.push_lod(&mut writer, primitives, bounds)
            }
            _ if is_last => Ok(()),
            _ => Err(Rejection::EmptyDetailLevel {
                mesh: name.to_owned(),
                threshold: detail.threshold.get(),
            }
            .into()),
        }
    }

    fn push_lod(
        &self,
        detail: &mut DetailWriter<'_>,
        primitives: &[PrimitiveContent],
        bounds: MeshBoundsAsset,
    ) -> Result<(), AssetPipelineError> {
        let (position_scale, uv_scale) = detail_scales(primitives)?;
        let mut lod = detail.push_lod(position_scale, uv_scale);
        let mut ordered = primitives.iter().collect::<Vec<_>>();
        ordered.sort_by_key(|primitive| primitive.material);
        for primitive in ordered {
            self.push_primitive(&mut lod, primitive, position_scale, uv_scale, bounds)?;
        }
        if lod.is_empty() {
            return Err(Rejection::DetailWithoutTriangles.into());
        }
        Ok(())
    }

    fn push_primitive(
        &self,
        lod: &mut LodWriter<'_>,
        primitive: &PrimitiveContent,
        position_scale: f32,
        uv_scale: f32,
        bounds: MeshBoundsAsset,
    ) -> Result<(), AssetPipelineError> {
        debug_assert!(primitive.indices.len().is_multiple_of(3));
        debug_assert!(
            primitive
                .indices
                .iter()
                .all(|index| (*index as usize) < primitive.vertices.len())
        );
        let welded = weld(primitive);
        let tangents = tangents(&welded);
        let (vertices, mut indices) = split(&welded, &tangents);
        indices = meshopt::optimize_vertex_cache(&indices, vertices.len());
        let positions = position_bytes(&vertices);
        let adapter =
            VertexDataAdapter::new(&positions, POSITION_STRIDE, 0).map_err(meshopt_error)?;
        meshopt::optimize_overdraw_in_place(
            &mut indices,
            &adapter,
            self.settings.overdraw_threshold,
        );
        let vertices = meshopt::optimize_vertex_fetch(&mut indices, &vertices);
        if indices.is_empty() {
            return Ok(());
        }

        let positions = position_bytes(&vertices);
        let adapter =
            VertexDataAdapter::new(&positions, POSITION_STRIDE, 0).map_err(meshopt_error)?;
        self.push_meshlets(
            lod,
            &vertices,
            &adapter,
            &indices,
            MeshletTarget {
                material_index: primitive.material,
                position_scale,
                uv_scale,
                bounds,
            },
        )
    }

    fn push_meshlets(
        &self,
        lod: &mut LodWriter<'_>,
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
            self.settings.cone_weight,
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
                    lod,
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
    bounds: MeshBoundsAsset,
}

const TARGET_VERTICES: usize = 64;
const TARGET_TRIANGLES: usize = 126;
const MAX_VERTICES: usize = 256;
const MAX_PRIMITIVES: usize = 256;
const POSITION_STRIDE: usize = size_of::<[f32; 3]>();
const UNITS: f32 = 32767.0;

fn check_materials(content: &GeometryContent) -> Result<(), AssetPipelineError> {
    let materials = content.materials.len();
    for model in &content.models {
        for mesh in &model.meshes {
            for detail in &mesh.details {
                for primitive in detail.primitives.iter().flatten() {
                    if primitive.material as usize >= materials {
                        return Err(Rejection::MaterialIndexOutOfRange {
                            material: primitive.material,
                            materials,
                        }
                        .into());
                    }
                }
            }
        }
    }
    Ok(())
}

fn node_links(model: &ModelContent) -> Vec<NodeAsset> {
    let mut nodes = vec![
        NodeAsset {
            next_sibling: NodeAsset::NONE,
            first_child: NodeAsset::NONE,
        };
        model.nodes.len()
    ];
    for (position, node) in model.nodes.iter().enumerate() {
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
    nodes
}

fn has_triangles(primitives: &[PrimitiveContent]) -> bool {
    primitives
        .iter()
        .any(|primitive| !primitive.indices.is_empty())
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
                radius = radius.max(length(difference(vertex.position, center)));
            }
        }
    }
    MeshBoundsAsset { center, radius }
}

fn material_asset(material: &MaterialContent) -> MaterialAsset {
    MaterialAsset {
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
    lod: &mut LodWriter<'_>,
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

    let bounds = pack_bounds(
        meshopt::compute_meshlet_bounds(
            Meshlet {
                vertices: &window,
                triangles: &meshlet_triangles,
            },
            adapter,
        ),
        target.bounds,
    );
    let (positions, attributes) =
        quantize(vertices, &window, target.position_scale, target.uv_scale);
    let strip = strip
        .iter()
        .map(|vertex| {
            u8::try_from(local[*vertex as usize]).expect("a strip index is inside its window")
        })
        .collect::<Vec<u8>>();
    debug_assert!(window.len() <= MAX_VERTICES);
    debug_assert!(strip.len() <= MAX_PRIMITIVES + 2);
    lod.push_meshlet(MeshletRecord {
        material_index: target.material_index,
        bounds,
        positions: &positions,
        attributes: &attributes,
        strip: &strip,
    });

    for vertex in &window {
        local[*vertex as usize] = u32::MAX;
    }
}

fn pack_bounds(bounds: meshopt::Bounds, mesh: MeshBoundsAsset) -> MeshletAssetBounds {
    let unit = mesh.radius.max(1.0) / UNITS;
    let radius = (bounds.radius / unit).ceil() + 2.0;
    assert!(
        radius <= 2.0 * UNITS,
        "a meshlet sphere is larger than twice the radius of its mesh"
    );
    MeshletAssetBounds {
        center: pack_offset(bounds.center, mesh.center, unit),
        radius: radius as u16,
        cone_apex: pack_offset(bounds.cone_apex, mesh.center, unit),
        cone_axis: oct_encode(bounds.cone_axis),
        cone_cutoff: pack_cutoff(bounds.cone_cutoff),
    }
}

fn pack_offset(point: [f32; 3], center: [f32; 3], unit: f32) -> [i16; 3] {
    [0, 1, 2].map(|axis| {
        let offset = (point[axis] - center[axis]) / unit;
        offset.clamp(-UNITS, UNITS).round() as i16
    })
}

fn pack_cutoff(cutoff: f32) -> i16 {
    if cutoff >= 1.0 {
        return UNITS as i16;
    }
    (((cutoff - 4.0 / UNITS) * UNITS).floor().max(-UNITS)) as i16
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
        let normal = unit_vector(source.normal);
        let tangent = unit_vector([source.tangent[0], source.tangent[1], source.tangent[2]]);
        let sign = if source.tangent[3] < 0.0 { -1 } else { 1 };
        positions.push(GpuPackedStaticVertexPosition::new(
            source
                .position
                .map(|component| quantize_unit(component, position_scale)),
        ));
        attributes.push(GpuPackedStaticVertexAttributes::new(
            oct_encode(normal),
            oct_encode(tangent),
            sign,
            source
                .uv
                .map(|component| quantize_unit(component, uv_scale)),
        ));
    }
    (positions, attributes)
}

fn quantize_unit(value: f32, scale: f32) -> i16 {
    ((value / scale).clamp(-1.0, 1.0) * UNITS).round() as i16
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
        return Err(Rejection::NonFiniteVertex.into());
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

fn basis(normal: [f32; 3]) -> [f32; 4] {
    let normal = unit_vector(normal);
    let axis = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let tangent = unit_vector(cross(axis, normal));
    [tangent[0], tangent[1], tangent[2], 1.0]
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
    Rejection::Meshopt(error.to_string()).into()
}
