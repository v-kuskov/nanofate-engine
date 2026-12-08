use std::collections::BTreeSet;

use parry3d::{math::Vec3, transformation::try_convex_hull};

use super::{mesh::Surface, rule::ProcessingRule};
use crate::AssetProcessingError;

pub(super) struct Hull {
    pub(super) vertices: Vec<[f32; 3]>,
    pub(super) indices: Vec<u16>,
}

const COPLANAR_TOLERANCE: f32 = 1e-6;

pub(super) fn hull(surface: &Surface) -> Result<Hull, AssetProcessingError> {
    let mut cloud: Vec<Vec3> = Vec::with_capacity(surface.positions.len());
    let mut seen: BTreeSet<[u32; 3]> = BTreeSet::new();
    for vertex in &surface.positions {
        if !vertex.iter().all(|component| component.is_finite()) {
            let reason = ProcessingRule::HullNonFiniteVertex;
            log::error!("{reason}");
            return Err(AssetProcessingError::NotFinite);
        }
        let point = vertex.map(|component| if component == 0.0 { 0.0 } else { component });
        if seen.insert(point.map(f32::to_bits)) {
            cloud.push(Vec3::from_array(point));
        }
    }
    if cloud.len() < 4 {
        let reason = ProcessingRule::HullTooFewVertices;
        log::error!("{reason}");
        return Err(AssetProcessingError::InvalidContent);
    }

    let (vertices, mut faces) = match try_convex_hull(&cloud) {
        Ok(hull) => hull,
        Err(error) => {
            let reason = ProcessingRule::HullNotConvex(error.to_string());
            log::error!("{reason}");
            return Err(AssetProcessingError::InvalidContent);
        }
    };
    faces.retain(|face| !degenerate(&vertices, face));

    let mut remap: Vec<Option<u16>> = vec![None; vertices.len()];
    let mut hull: Vec<Vec3> = Vec::with_capacity(vertices.len());
    for index in faces.iter().flatten() {
        let slot = &mut remap[*index as usize];
        if slot.is_none() {
            let position = match u16::try_from(hull.len()) {
                Ok(position) => position,
                Err(_) => {
                    let reason = ProcessingRule::HullVertexOverflow;
                    log::error!("{reason}");
                    return Err(AssetProcessingError::Overflow);
                }
            };
            *slot = Some(position);
            hull.push(vertices[*index as usize]);
        }
    }
    if hull.len() < 4 || !non_coplanar(&hull) {
        let reason = ProcessingRule::HullTooFewVertices;
        log::error!("{reason}");
        return Err(AssetProcessingError::InvalidContent);
    }

    let mut indices = faces
        .iter()
        .map(|face| face.map(|index| remap[index as usize].expect("the face list fills the remap")))
        .collect::<Vec<_>>();
    if indices.len() * 3 > usize::from(u16::MAX) {
        let reason = ProcessingRule::HullIndexOverflow;
        log::error!("{reason}");
        return Err(AssetProcessingError::Overflow);
    }

    let mut volume = 0.0f32;
    for face in &indices {
        let [a, b, c] = face.map(|index| hull[usize::from(index)]);
        volume += a.dot(b.cross(c));
    }
    if volume < 0.0 {
        indices = indices
            .into_iter()
            .map(|face| [face[0], face[2], face[1]])
            .collect();
    }

    let (vertices, indices) = memory_order(&hull, &indices);
    Ok(Hull { vertices, indices })
}

fn memory_order(hull: &[Vec3], faces: &[[u16; 3]]) -> (Vec<[f32; 3]>, Vec<u16>) {
    let points = hull
        .iter()
        .map(|point| point.to_array())
        .collect::<Vec<_>>();
    let mut flat = faces
        .iter()
        .flatten()
        .map(|index| u32::from(*index))
        .collect::<Vec<_>>();
    let points = meshopt::optimize_vertex_fetch(&mut flat, &points);
    let indices = flat
        .into_iter()
        .map(|index| u16::try_from(index).expect("a hull holds at most u16::MAX vertices"))
        .collect();
    (points, indices)
}

fn degenerate(vertices: &[Vec3], face: &[u32; 3]) -> bool {
    let [a, b, c] = face.map(|index| vertices[index as usize]);
    let normal = (b - a).cross(c - a);
    normal.dot(normal) == 0.0
}

fn non_coplanar(points: &[Vec3]) -> bool {
    let Some((anchor, normal)) = hull_plane(points) else {
        return false;
    };
    let extent = points
        .iter()
        .flat_map(|point| point.to_array())
        .fold(0.0f32, |current, component| current.max(component.abs()));
    points
        .iter()
        .any(|point| (*point - anchor).dot(normal).abs() > COPLANAR_TOLERANCE * extent)
}

fn hull_plane(points: &[Vec3]) -> Option<(Vec3, Vec3)> {
    let anchor = *points.first()?;
    let spread = |point: &Vec3| (*point - anchor).length_squared();
    let second = *points
        .iter()
        .max_by(|left, right| spread(left).total_cmp(&spread(right)))?;
    let area = |point: &Vec3| {
        let normal = (second - anchor).cross(*point - anchor);
        normal.dot(normal)
    };
    let third = *points
        .iter()
        .max_by(|left, right| area(left).total_cmp(&area(right)))?;
    let normal = (second - anchor).cross(third - anchor);
    (normal.dot(normal) > 0.0).then(|| (anchor, normal.normalize_or(Vec3::Z)))
}
