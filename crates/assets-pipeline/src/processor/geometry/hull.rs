//! Builds the collision hull of one collision primitive.

use std::collections::BTreeSet;

use parry3d::{math::Vec3, transformation::try_convex_hull};

use super::mesh;
use crate::{Rejection, content::Primitive};

pub(super) struct Hull {
    pub(super) vertices: Vec<[f32; 3]>,
    pub(super) indices: Vec<u16>,
}

const COPLANAR_TOLERANCE: f32 = 1e-6;

pub(super) fn hull(primitive: &Primitive) -> Result<Hull, Rejection> {
    let (source, _) = mesh::source_vertices(primitive);
    let mut cloud: Vec<Vec3> = Vec::with_capacity(source.len());
    let mut seen: BTreeSet<[u32; 3]> = BTreeSet::new();
    for vertex in &source {
        let vertex = vertex.position;
        if !vertex.iter().all(|component| component.is_finite()) {
            return Err(Rejection::HullNonFiniteVertex);
        }
        let point = vertex.map(|component| if component == 0.0 { 0.0 } else { component });
        if seen.insert(point.map(f32::to_bits)) {
            cloud.push(Vec3::from_array(point));
        }
    }
    cloud.sort_by(compare_points);
    if cloud.len() < 4 {
        return Err(Rejection::HullTooFewVertices);
    }

    let (vertices, mut faces) =
        try_convex_hull(&cloud).map_err(|error| Rejection::HullNotConvex(error.to_string()))?;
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
        .map(|(point, _)| *point)
        .collect::<Vec<_>>();
    hull.sort_by(compare_points);
    if hull.len() < 4 || !non_coplanar(&hull) {
        return Err(Rejection::HullTooFewVertices);
    }

    let position = |index: u32| -> Result<u16, Rejection> {
        let point = vertices[index as usize];
        let found = hull
            .binary_search_by(|candidate| compare_points(candidate, &point))
            .expect("a hull vertex is in the sorted hull");
        u16::try_from(found).map_err(|_| Rejection::HullVertexOverflow)
    };
    let mut indices = Vec::with_capacity(faces.len());
    for face in faces {
        indices.push([position(face[0])?, position(face[1])?, position(face[2])?]);
    }
    if indices.len() * 3 > usize::from(u16::MAX) {
        return Err(Rejection::HullIndexOverflow);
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
    let mut indices = indices.into_iter().map(rotate).collect::<Vec<_>>();
    indices.sort_unstable();

    Ok(Hull {
        vertices: hull.iter().map(|point| point.to_array()).collect(),
        indices: indices.into_iter().flatten().collect(),
    })
}

fn compare_points(left: &Vec3, right: &Vec3) -> std::cmp::Ordering {
    left.x
        .total_cmp(&right.x)
        .then(left.y.total_cmp(&right.y))
        .then(left.z.total_cmp(&right.z))
}

fn degenerate(vertices: &[Vec3], face: &[u32; 3]) -> bool {
    let [a, b, c] = face.map(|index| vertices[index as usize]);
    let normal = (b - a).cross(c - a);
    normal.dot(normal) == 0.0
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
