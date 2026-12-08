use assets::{GeometryAsset, MeshBoundsAsset};
use glam::Vec3;
use meshopt::VertexDataAdapter;
use mikktspace::Geometry as TangentGeometry;

use super::{
    GeometryImportSettings,
    meshlet::{self, MeshletTarget},
    pack::unit_scale,
    rule::ProcessingRule,
    stream_index,
};
use crate::{AssetProcessingError, content::Primitive};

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
pub(super) struct SourceVertex {
    pub(super) position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}

const _: () = assert!(size_of::<SourceVertex>() == 32);

struct Welded {
    vertices: Vec<SourceVertex>,
    triangles: Vec<[u32; 3]>,
}

pub(super) struct Surface {
    pub(super) positions: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    normals: Option<Vec<[f32; 3]>>,
    uvs: Vec<[f32; 2]>,
}

impl Surface {
    pub(super) fn new(primitive: &Primitive) -> Result<Self, AssetProcessingError> {
        let positions = primitive.positions.clone();
        let sequential;
        let indices = match &primitive.indices {
            Some(indices) => indices.as_slice(),
            None => {
                sequential = (0..positions.len())
                    .map(stream_index)
                    .collect::<Result<Vec<_>, _>>()?;
                &sequential
            }
        };
        let triangles = indices.as_chunks::<3>().0.to_vec();
        let uvs = primitive
            .uv_sets
            .first()
            .map_or_else(|| vec![[0.0; 2]; positions.len()], |set| set.uvs.clone());
        Ok(Self {
            positions,
            triangles,
            normals: primitive.normals.clone(),
            uvs,
        })
    }
}

pub(super) fn has_surface(primitive: &Primitive) -> bool {
    let positions = &primitive.positions;
    match &primitive.indices {
        Some(indices) => indices
            .as_chunks::<3>()
            .0
            .iter()
            .any(|triangle| non_degenerate(positions, triangle)),
        None => positions
            .as_chunks::<3>()
            .0
            .iter()
            .any(non_degenerate_corners),
    }
}

fn non_degenerate(positions: &[[f32; 3]], triangle: &[u32; 3]) -> bool {
    non_degenerate_corners(&triangle.map(|index| positions[index as usize]))
}

fn non_degenerate_corners(corners: &[[f32; 3]; 3]) -> bool {
    let [first, second, third] = corners.map(Vec3::from_array);
    (second - first).cross(third - first).length_squared() > 0.0
}

pub(super) fn bounds(levels: &[&[Surface]]) -> MeshBoundsAsset {
    let mut minimum = [f32::INFINITY; 3];
    let mut maximum = [f32::NEG_INFINITY; 3];
    let mut any = false;
    for surface in levels.iter().flat_map(|level| level.iter()) {
        for position in &surface.positions {
            any = true;
            for axis in 0..3 {
                minimum[axis] = minimum[axis].min(position[axis]);
                maximum[axis] = maximum[axis].max(position[axis]);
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
    for surface in levels.iter().flat_map(|level| level.iter()) {
        for position in &surface.positions {
            radius = radius.max(Vec3::from_array(*position).distance(Vec3::from_array(center)));
        }
    }
    MeshBoundsAsset { center, radius }
}

pub(super) fn scales(surfaces: &[Surface]) -> Result<(f32, f32), AssetProcessingError> {
    let mut position = 0.0f32;
    let mut uv = 0.0f32;
    for surface in surfaces {
        for vertex in &surface.positions {
            for &component in vertex {
                position = max_abs(position, component)?;
            }
        }
        for vertex in &surface.uvs {
            for &component in vertex {
                uv = max_abs(uv, component)?;
            }
        }
    }
    Ok((unit_scale(position), unit_scale(uv)))
}

pub(super) fn push(
    asset: &mut GeometryAsset,
    surface: &Surface,
    material_index: u32,
    position_scale: f32,
    uv_scale: f32,
    bounds: MeshBoundsAsset,
    settings: &GeometryImportSettings,
) -> Result<(), AssetProcessingError> {
    let welded = weld(surface);
    let tangents = tangents(&welded);
    let (vertices, mut indices) = split(&welded, &tangents);
    indices = meshopt::optimize_vertex_cache(&indices, vertices.len());
    let positions = position_bytes(&vertices);
    let adapter =
        VertexDataAdapter::new(&positions, POSITION_STRIDE, 0).map_err(super::meshopt_error)?;
    meshopt::optimize_overdraw_in_place(&mut indices, &adapter, settings.overdraw_threshold);
    let vertices = meshopt::optimize_vertex_fetch(&mut indices, &vertices);

    let positions = position_bytes(&vertices);
    let adapter =
        VertexDataAdapter::new(&positions, POSITION_STRIDE, 0).map_err(super::meshopt_error)?;
    meshlet::push(
        asset,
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

fn weld(surface: &Surface) -> Welded {
    let computed;
    let normals = match &surface.normals {
        Some(normals) => normals.as_slice(),
        None => {
            computed = computed_normals(&surface.positions, &surface.triangles);
            &computed
        }
    };
    let vertices = surface
        .positions
        .iter()
        .enumerate()
        .map(|(index, position)| SourceVertex {
            position: *position,
            normal: normals[index],
            uv: surface.uvs[index],
        })
        .collect::<Vec<_>>();
    let (count, remap) = meshopt::generate_vertex_remap(&vertices, None);
    let vertices = meshopt::remap_vertex_buffer(&vertices, count, &remap);
    let triangles = surface
        .triangles
        .iter()
        .map(|triangle| triangle.map(|vertex| remap[vertex as usize]))
        .collect();
    Welded {
        vertices,
        triangles,
    }
}

fn computed_normals(positions: &[[f32; 3]], triangles: &[[u32; 3]]) -> Vec<[f32; 3]> {
    let mut sums = vec![Vec3::ZERO; positions.len()];
    for triangle in triangles
        .iter()
        .filter(|triangle| non_degenerate(positions, triangle))
    {
        let [first, second, third] =
            triangle.map(|index| Vec3::from_array(positions[index as usize]));
        let face = (second - first).cross(third - first);
        for index in triangle {
            sums[*index as usize] += face;
        }
    }
    sums.into_iter()
        .map(|sum| sum.normalize_or(Vec3::Z).to_array())
        .collect()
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

fn max_abs(current: f32, component: f32) -> Result<f32, AssetProcessingError> {
    if !component.is_finite() {
        let reason = ProcessingRule::NonFiniteVertex;
        log::error!("{reason}");
        return Err(AssetProcessingError::NotFinite);
    }
    Ok(current.max(component.abs()))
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
