//! The detail levels of one mesh.

use assets::{LodWriter, MeshBoundsAsset};
use glam::Vec3;
use meshopt::VertexDataAdapter;
use mikktspace::Geometry as TangentGeometry;

use super::{
    GeometryImportSettings,
    meshlet::{self, MeshletTarget},
};
use crate::{
    Rejection,
    content::{Geometry, Primitive},
};

pub(super) const POSITION_STRIDE: usize = size_of::<[f32; 3]>();

#[derive(Clone, Copy, Default)]
pub(super) struct MeshVertex {
    pub(super) position: [f32; 3],
    pub(super) normal: [f32; 3],
    pub(super) uv: [f32; 2],
    pub(super) tangent: [f32; 4],
}

const _: () = assert!(size_of::<MeshVertex>() == 48);

#[derive(Clone, Copy, Default)]
struct SourceVertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}

const _: () = assert!(size_of::<SourceVertex>() == 32);

struct Welded {
    vertices: Vec<SourceVertex>,
    triangles: Vec<[u32; 3]>,
}

pub(super) fn bounds(levels: &[&Geometry]) -> MeshBoundsAsset {
    let mut minimum = [f32::INFINITY; 3];
    let mut maximum = [f32::NEG_INFINITY; 3];
    let mut any = false;
    for geometry in levels {
        for primitive in &geometry.primitives {
            for position in &primitive.positions {
                any = true;
                for axis in 0..3 {
                    minimum[axis] = minimum[axis].min(position[axis]);
                    maximum[axis] = maximum[axis].max(position[axis]);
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
    for geometry in levels {
        for primitive in &geometry.primitives {
            for position in &primitive.positions {
                radius = radius.max(Vec3::from_array(*position).distance(Vec3::from_array(center)));
            }
        }
    }
    MeshBoundsAsset { center, radius }
}

pub(super) fn has_surface(primitives: &[Primitive]) -> bool {
    primitives.iter().any(has_surface_triangle)
}

pub(super) fn has_surface_triangle(primitive: &Primitive) -> bool {
    let count = primitive
        .indices
        .as_ref()
        .map_or(primitive.positions.len(), Vec::len);
    (0..count / 3).any(|triangle| {
        let [first, second, third] = [0, 1, 2].map(|corner| {
            let index = match &primitive.indices {
                Some(indices) => indices[triangle * 3 + corner],
                None => index_of(triangle * 3 + corner),
            };
            Vec3::from_array(primitive.positions[index as usize])
        });
        (second - first).cross(third - first).length_squared() > 0.0
    })
}

pub(super) fn scales(primitives: &[Primitive]) -> Result<(f32, f32), Rejection> {
    let mut position = 0.0f32;
    let mut uv = 0.0f32;
    for primitive in primitives {
        for component in primitive.positions.iter().flatten() {
            position = max_abs(position, *component)?;
        }
        for set in primitive.uv_sets.iter().take(1) {
            for component in set.iter().flatten() {
                uv = max_abs(uv, *component)?;
            }
        }
    }
    Ok((unit_scale(position), unit_scale(uv)))
}

pub(super) fn push_primitive(
    lod: &mut LodWriter<'_>,
    primitive: &Primitive,
    material_index: u32,
    position_scale: f32,
    uv_scale: f32,
    bounds: MeshBoundsAsset,
    settings: &GeometryImportSettings,
) -> Result<(), Rejection> {
    let welded = weld(primitive);
    let tangents = tangents(&welded);
    let (vertices, mut indices) = split(&welded, &tangents);
    indices = meshopt::optimize_vertex_cache(&indices, vertices.len());
    let positions = position_bytes(&vertices);
    let adapter =
        VertexDataAdapter::new(&positions, POSITION_STRIDE, 0).map_err(super::meshopt_error)?;
    meshopt::optimize_overdraw_in_place(&mut indices, &adapter, settings.overdraw_threshold);
    let vertices = meshopt::optimize_vertex_fetch(&mut indices, &vertices);
    if indices.is_empty() {
        return Ok(());
    }

    let positions = position_bytes(&vertices);
    let adapter =
        VertexDataAdapter::new(&positions, POSITION_STRIDE, 0).map_err(super::meshopt_error)?;
    meshlet::push(
        lod,
        &vertices,
        &adapter,
        &indices,
        MeshletTarget {
            material_index,
            position_scale,
            uv_scale,
            bounds,
        },
        settings.cone_weight,
    )
}

fn weld(primitive: &Primitive) -> Welded {
    let source = source_vertices(primitive);
    let (count, remap) = meshopt::generate_vertex_remap(&source, None);
    let vertices = meshopt::remap_vertex_buffer(&source, count, &remap);
    let triangles = indices(primitive)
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

fn source_vertices(primitive: &Primitive) -> Vec<SourceVertex> {
    let uv = primitive.uv_sets.first();
    (0..primitive.positions.len())
        .map(|index| SourceVertex {
            position: primitive.positions[index],
            normal: primitive
                .normals
                .as_ref()
                .map_or(DEFAULT_NORMAL, |normals| normals[index]),
            uv: uv.map_or([0.0; 2], |uv| uv[index]),
        })
        .collect()
}

fn indices(primitive: &Primitive) -> Vec<u32> {
    match &primitive.indices {
        Some(indices) => indices.clone(),
        None => (0..primitive.positions.len()).map(index_of).collect(),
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

impl TangentGeometry for TangentSpace<'_> {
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
    let merged = welded
        .vertices
        .iter()
        .zip(tangents)
        .map(|(vertex, tangent)| MeshVertex {
            position: vertex.position,
            normal: vertex.normal,
            uv: vertex.uv,
            tangent: *tangent,
        })
        .collect::<Vec<_>>();
    let (count, remap) = meshopt::generate_vertex_remap(&merged, None);
    let vertices = meshopt::remap_vertex_buffer(&merged, count, &remap);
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

fn max_abs(current: f32, component: f32) -> Result<f32, Rejection> {
    if !component.is_finite() {
        return Err(Rejection::NonFiniteVertex);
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
    let normal = Vec3::from_array(normal).normalize_or(Vec3::Z);
    let axis = if normal.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let tangent = axis.cross(normal).normalize_or(Vec3::Z);
    [tangent.x, tangent.y, tangent.z, 1.0]
}

fn index_of(value: usize) -> u32 {
    u32::try_from(value).expect("a geometry stream fits in u32")
}

const DEFAULT_NORMAL: [f32; 3] = [0.0, 1.0, 0.0];
