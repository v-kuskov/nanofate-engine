//! Builds the collision hulls of one mesh.

use std::collections::BTreeSet;

use assets::{CollisionMeshAsset, CollisionVertex, GeometryAsset};
use parry3d::{math::Vec3, transformation::try_convex_hull};

use crate::{
    AssetPipelineError,
    content::{CollisionContent, HullContent},
    math::{cross, difference, dot, unit_vector},
};

use super::{float_bits3, index};

pub(super) fn push_collision(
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
        difference([b.x, b.y, b.z], [a.x, a.y, a.z]),
        difference([c.x, c.y, c.z], [a.x, a.y, a.z]),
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
        .any(|point| dot(difference(*point, anchor), normal).abs() > COPLANAR_TOLERANCE * extent)
}

fn hull_plane(points: &[[f32; 3]]) -> Option<([f32; 3], [f32; 3])> {
    let anchor = *points.first()?;
    let spread = |point: &[f32; 3]| dot(difference(*point, anchor), difference(*point, anchor));
    let second = *points
        .iter()
        .max_by(|left, right| spread(left).total_cmp(&spread(right)))?;
    let area = |point: &[f32; 3]| {
        let normal = cross(difference(second, anchor), difference(*point, anchor));
        dot(normal, normal)
    };
    let third = *points
        .iter()
        .max_by(|left, right| area(left).total_cmp(&area(right)))?;
    let normal = cross(difference(second, anchor), difference(third, anchor));
    (dot(normal, normal) > 0.0).then(|| (anchor, unit_vector(normal)))
}
