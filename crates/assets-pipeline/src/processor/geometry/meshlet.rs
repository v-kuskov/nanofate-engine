//! The meshlets of one detail level.

use assets::{
    GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, LodWriter, MeshBoundsAsset,
    MeshletAssetBounds, MeshletBounds, MeshletRecord,
};
use glam::Vec3;
use meshopt::{Meshlet, VertexDataAdapter};
use std::ops::Range;

use super::{Rejection, mesh::MeshVertex};

#[derive(Clone, Copy)]
pub(super) struct MeshletTarget {
    pub(super) material_index: u32,
    pub(super) position_scale: f32,
    pub(super) uv_scale: f32,
    pub(super) bounds: MeshBoundsAsset,
}

pub(super) fn push(
    lod: &mut LodWriter<'_>,
    vertices: &[MeshVertex],
    adapter: &VertexDataAdapter<'_>,
    indices: &[u32],
    target: MeshletTarget,
    cone_weight: f32,
) -> Result<(), Rejection> {
    let meshlets = meshopt::build_meshlets(
        indices,
        adapter,
        TARGET_VERTICES,
        TARGET_TRIANGLES,
        cone_weight,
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

const TARGET_VERTICES: usize = 64;
const TARGET_TRIANGLES: usize = 126;
const MAX_VERTICES: usize = 256;
const MAX_PRIMITIVES: usize = 256;
const UNITS: f32 = 32767.0;

struct StripPart {
    triangles: Range<usize>,
    strip: Vec<u32>,
}

fn strip_parts(
    triangles: &[[u32; 3]],
    vertex_count: usize,
    range: Range<usize>,
    parts: &mut Vec<StripPart>,
) -> Result<(), Rejection> {
    if range.is_empty() {
        return Ok(());
    }
    let flat = triangles[range.clone()]
        .iter()
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    let strip = meshopt::stripify(&flat, vertex_count, 0).map_err(super::meshopt_error)?;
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
    MeshletBounds {
        center: bounds.center,
        radius: bounds.radius,
        cone_apex: bounds.cone_apex,
        cone_axis: bounds.cone_axis,
        cone_cutoff: bounds.cone_cutoff,
    }
    .pack(mesh)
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
        let normal = Vec3::from_array(source.normal).normalize_or(Vec3::Z);
        let tangent = Vec3::from_array([source.tangent[0], source.tangent[1], source.tangent[2]])
            .normalize_or(Vec3::Z);
        let sign = if source.tangent[3] < 0.0 { -1 } else { 1 };
        positions.push(GpuPackedStaticVertexPosition::new(
            source
                .position
                .map(|component| quantize_unit(component, position_scale)),
        ));
        attributes.push(GpuPackedStaticVertexAttributes::new(
            assets::oct_encode(normal.to_array()),
            assets::oct_encode(tangent.to_array()),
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

fn index(value: usize) -> u32 {
    u32::try_from(value).expect("a geometry stream fits in u32")
}
