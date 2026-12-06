//! Turns geometry content into the packed geometry payload.

use std::{collections::BTreeMap, ops::Range};

use assets::{
    GeometryAsset, GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, MaterialAsset,
    MeshAsset, MeshDetailAsset, MeshLodAsset, MeshletAsset, MeshletAssetBounds,
};
use meshopt::{Meshlet, VertexDataAdapter};
use mikktspace::Geometry;
use speedy::{LittleEndian, Readable};

use crate::{
    AssetPipelineError,
    content::{
        DetailContent, GeometryContent, MaterialContent, MeshContent, PrimitiveContent,
        VertexContent,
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
            materials: materials.assets,
            material_names: materials.names,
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
            for mesh in &model.meshes {
                pass.push_mesh(&mut asset, mesh)?;
            }
        }
        Ok(asset)
    }
}

struct Pass<'a> {
    overdraw_threshold: f32,
    cone_weight: f32,
    materials: &'a [u32],
}

impl Pass<'_> {
    fn push_mesh(
        &self,
        asset: &mut GeometryAsset,
        mesh: &MeshContent,
    ) -> Result<(), AssetPipelineError> {
        let first_detail = index(asset.details.len());
        let detail_count = index(mesh.details.len());
        asset.mesh_names.push(mesh.name.clone());
        let name_index = index(asset.mesh_names.len() - 1);
        asset.meshes.push(MeshAsset {
            first_detail,
            detail_count,
            collision_index: None,
            collision_count: 0,
            name_index,
        });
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
            .position(|known| known.name == material.name && known == &material)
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
        positions.push(packed_position(
            source
                .position
                .map(|component| quantize_unit(component, position_scale)),
        ));
        attributes.push(packed_attributes(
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

fn packed_position(position: [i16; 3]) -> GpuPackedStaticVertexPosition {
    let mut bytes = [0u8; size_of::<i16>() * 3];
    for (component, chunk) in position.iter().zip(bytes.as_chunks_mut::<2>().0) {
        chunk.copy_from_slice(&component.to_le_bytes());
    }
    decode(&bytes)
}

fn packed_attributes(
    normal: [i16; 3],
    tangent: [i16; 4],
    uv: [i16; 2],
) -> GpuPackedStaticVertexAttributes {
    let mut bytes = [0u8; size_of::<i16>() * 9];
    let mut offset = 0;
    for component in normal.iter().chain(tangent.iter()).chain(uv.iter()) {
        bytes[offset..offset + 2].copy_from_slice(&component.to_le_bytes());
        offset += 2;
    }
    decode(&bytes)
}

fn decode<T: for<'a> Readable<'a, LittleEndian>>(bytes: &[u8]) -> T {
    T::read_from_buffer(bytes).expect("a packed vertex record fills its declared layout")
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
    let length = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    if length > 0.0 {
        vector.map(|value| value / length)
    } else {
        [0.0, 0.0, 1.0]
    }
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
