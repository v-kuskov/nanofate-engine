use gltf::{Mesh, Semantic};

use crate::{AssetImportError, Rejection};

use super::{
    legacy::{HullContent, RawNode, content_index},
    primitives::{attribute, read_indices, validate_indices},
    transform::into_z_up,
};

const COLLISION_PREFIX: &str = "COL-";

pub(super) fn is_collision(name: &str) -> bool {
    name.starts_with(COLLISION_PREFIX)
}

pub(super) fn validate_collision_objects(raw: &[RawNode<'_>]) -> Result<(), AssetImportError> {
    if is_collision(&raw[0].name) {
        return Err(Rejection::CollisionIsRoot {
            object: raw[0].name.clone(),
        }
        .into());
    }
    for node in raw {
        if is_collision(&node.name) && !node.children.is_empty() {
            return Err(Rejection::CollisionHasChildren {
                object: node.name.clone(),
            }
            .into());
        }
    }
    Ok(())
}

pub(super) fn collision_hulls(
    mesh: &Mesh<'_>,
    buffers: &[Vec<u8>],
    name: &str,
) -> Result<Vec<HullContent>, AssetImportError> {
    let mut hulls = Vec::new();
    for primitive in mesh.primitives() {
        let positions = attribute::<[f32; 3]>(&primitive, &Semantic::Positions, buffers)?;
        let count = content_index(positions.len())?;
        let indices = match primitive.indices() {
            Some(accessor) => read_indices(accessor, buffers)?,
            None => (0..count).collect(),
        };
        validate_indices(&indices, positions.len())?;
        if indices.is_empty() {
            return Err(Rejection::CollisionWithoutTriangles {
                object: name.to_owned(),
            }
            .into());
        }
        hulls.push(HullContent {
            vertices: positions.into_iter().map(into_z_up).collect(),
            indices,
        });
    }
    if hulls.is_empty() {
        return Err(Rejection::CollisionWithoutTriangles {
            object: name.to_owned(),
        }
        .into());
    }
    Ok(hulls)
}
