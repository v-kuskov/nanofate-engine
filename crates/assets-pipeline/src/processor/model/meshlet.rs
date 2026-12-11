// SPDX-License-Identifier: GPL-3.0-or-later

use assets::{
    GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, MeshBoundsAsset,
    MeshletAssetBounds, ModelAsset,
};
use glam::Vec3;
use meshopt::{Meshlet, VertexDataAdapter};
use std::ops::Range;

use super::{
    LevelOutcome,
    mesh::MeshVertex,
    pack::{self, MeshletBounds},
    payload, stream_index,
};
use crate::AssetProcessingError;

#[derive(Clone, Copy)]
pub(super) struct MeshletTarget {
    pub(super) material_index: u32,
    pub(super) position_scale: f32,
    pub(super) uv_scale: f32,
    pub(super) bounds: MeshBoundsAsset,
}

pub(super) fn push(
    asset: &mut ModelAsset,
    vertices: &[MeshVertex],
    adapter: &VertexDataAdapter<'_>,
    indices: &[u32],
    target: MeshletTarget,
    cone_weight: f32,
) -> Result<LevelOutcome, AssetProcessingError> {
    let meshlets = meshopt::build_meshlets(
        indices,
        adapter,
        TARGET_VERTICES,
        TARGET_TRIANGLES,
        cone_weight,
    );
    let mut local = vec![u32::MAX; vertices.len()];
    let mut triangles = Vec::new();
    for meshlet in meshlets.iter() {
        triangles.clear();
        for triangle in meshlet.triangles.as_chunks::<3>().0 {
            triangles.push(triangle.map(|index| meshlet.vertices[usize::from(index)]));
        }
        let outcome = push_strips(
            asset,
            adapter,
            vertices,
            &triangles,
            0..triangles.len(),
            target,
            &mut local,
        )?;
        if matches!(outcome, LevelOutcome::Skipped) {
            return Ok(LevelOutcome::Skipped);
        }
    }
    Ok(LevelOutcome::Packed)
}

const TARGET_VERTICES: usize = 64;
const TARGET_TRIANGLES: usize = 126;
const MAX_VERTICES: usize = 256;
const MAX_PRIMITIVES: usize = 256;
const UNITS: f32 = 32767.0;

fn push_strips(
    asset: &mut ModelAsset,
    adapter: &VertexDataAdapter<'_>,
    vertices: &[MeshVertex],
    triangles: &[[u32; 3]],
    range: Range<usize>,
    target: MeshletTarget,
    local: &mut [u32],
) -> Result<LevelOutcome, AssetProcessingError> {
    if range.is_empty() {
        return Ok(LevelOutcome::Packed);
    }
    let flat = triangles[range.clone()]
        .iter()
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    let strip = match meshopt::stripify(&flat, vertices.len(), 0) {
        Ok(strip) => strip,
        Err(error) => {
            log::warn!("meshoptimizer rejected a detail level: {error}");
            return Ok(LevelOutcome::Skipped);
        }
    };
    if strip.len() > MAX_PRIMITIVES + 2 && range.len() > 1 {
        let middle = range.start + range.len() / 2;
        let outcome = push_strips(
            asset,
            adapter,
            vertices,
            triangles,
            range.start..middle,
            target,
            local,
        )?;
        if matches!(outcome, LevelOutcome::Skipped) {
            return Ok(LevelOutcome::Skipped);
        }
        return push_strips(
            asset,
            adapter,
            vertices,
            triangles,
            middle..range.end,
            target,
            local,
        );
    }
    push_part(
        asset,
        adapter,
        vertices,
        &triangles[range],
        &strip,
        target,
        local,
    )
}

fn push_part(
    asset: &mut ModelAsset,
    adapter: &VertexDataAdapter<'_>,
    vertices: &[MeshVertex],
    triangles: &[[u32; 3]],
    strip: &[u32],
    target: MeshletTarget,
    local: &mut [u32],
) -> Result<LevelOutcome, AssetProcessingError> {
    let mut window: Vec<u32> = Vec::with_capacity(triangles.len() * 3);
    let mut meshlet_triangles: Vec<u8> = Vec::with_capacity(triangles.len() * 3);
    for triangle in triangles {
        for &vertex in triangle {
            let local_index = &mut local[vertex as usize];
            if *local_index == u32::MAX {
                *local_index = stream_index(window.len())?;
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
    payload::push_meshlet(
        asset,
        target.material_index,
        bounds,
        &positions,
        &attributes,
        &strip,
    )?;

    for vertex in &window {
        local[*vertex as usize] = u32::MAX;
    }
    Ok(LevelOutcome::Packed)
}

fn pack_bounds(bounds: meshopt::Bounds, mesh: MeshBoundsAsset) -> MeshletAssetBounds {
    pack::pack(
        MeshletBounds {
            center: bounds.center,
            radius: bounds.radius,
            cone_apex: bounds.cone_apex,
            cone_axis: bounds.cone_axis,
            cone_cutoff: bounds.cone_cutoff,
        },
        mesh,
    )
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
            pack::oct_encode(normal.to_array()),
            pack::oct_encode(tangent.to_array()),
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
