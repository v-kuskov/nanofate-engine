use assets::{HullRecord, ModelWriter};

use super::{hull, mesh};
use crate::{
    Rejection,
    content::{Content, GeometryIndex, NodeIndex},
};

const PREFIX: &str = "COL-";

pub(super) fn is_collision(name: &str) -> bool {
    name.starts_with(PREFIX)
}

pub(super) fn validate_root(content: &Content, root: NodeIndex) -> Result<(), Rejection> {
    let node = content.node(root);
    if is_collision(&node.name) {
        return Err(Rejection::CollisionIsRoot {
            object: node.name.clone(),
        });
    }
    Ok(())
}

pub(super) fn geometry_of(content: &Content, node: NodeIndex) -> Result<GeometryIndex, Rejection> {
    let entry = content.node(node);
    if !entry.children.is_empty() {
        return Err(Rejection::CollisionHasChildren {
            object: entry.name.clone(),
        });
    }
    let Some(geometry) = entry.geometry else {
        return Err(Rejection::CollisionWithoutMesh {
            object: entry.name.clone(),
        });
    };
    if !mesh::has_surface(&content.geometry(geometry).primitives) {
        return Err(Rejection::CollisionWithoutTriangles {
            object: entry.name.clone(),
        });
    }
    Ok(geometry)
}

pub(super) fn push(
    model: &mut ModelWriter<'_>,
    content: &Content,
    geometry: GeometryIndex,
) -> Result<(), Rejection> {
    let mut writer = model.push_collider();
    for primitive in &content.geometry(geometry).primitives {
        let hull = hull::hull(primitive)?;
        writer.push_hull(HullRecord {
            vertices: &hull.vertices,
            indices: &hull.indices,
        });
    }
    Ok(())
}
