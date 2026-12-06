use gltf::{Mesh, Semantic};

use crate::{AssetImportError, Rejection};

use super::{
    HullContent, RawNode, content_index,
    detail::detail_name,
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

pub(super) struct CollisionSource {
    pub(super) base: String,
    pub(super) hulls: Vec<(Option<u32>, usize)>,
}

pub(super) fn visual_bases(raw: &[RawNode<'_>]) -> Vec<String> {
    let mut bases: Vec<String> = Vec::new();
    for node in raw {
        if node.mesh.is_none() || is_collision(&node.name) {
            continue;
        }
        let base = detail_name(&node.name).0;
        if !bases.iter().any(|known| known.as_str() == base) {
            bases.push(base.to_owned());
        }
    }
    bases
}

pub(super) fn pending_collisions(
    raw: &[RawNode<'_>],
) -> Result<Vec<CollisionSource>, AssetImportError> {
    let bases = visual_bases(raw);
    let mut sources: Vec<CollisionSource> = Vec::new();
    for (node, entry) in raw.iter().enumerate() {
        if !is_collision(&entry.name) {
            continue;
        }
        let (base, form) = resolve_collision(&entry.name, &bases).ok_or_else(|| {
            Rejection::CollisionNameUnmatched {
                object: entry.name.clone(),
            }
        })?;
        match sources.iter_mut().find(|source| source.base == base) {
            Some(source) => source.hulls.push((form, node)),
            None => sources.push(CollisionSource {
                base: base.to_owned(),
                hulls: vec![(form, node)],
            }),
        }
    }
    Ok(sources)
}

pub(super) fn resolve_collision<'bases>(
    name: &str,
    bases: &'bases [String],
) -> Option<(&'bases str, Option<u32>)> {
    let name = name.strip_prefix(COLLISION_PREFIX)?;
    let mut resolved: Option<(&str, Option<u32>)> = None;
    for base in bases {
        let Some(rest) = name.strip_prefix(base.as_str()) else {
            continue;
        };
        let Some(index) = hull_index(rest) else {
            continue;
        };
        match resolved {
            Some((known, _)) if known.len() >= base.len() => {}
            _ => resolved = Some((base.as_str(), index)),
        }
    }
    resolved
}

pub(super) fn hull_index(rest: &str) -> Option<Option<u32>> {
    if rest.is_empty() {
        return Some(None);
    }
    let digits = rest.strip_prefix('-')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().map(Some)
}

pub(super) fn collision_hull(
    mesh: &Mesh<'_>,
    buffers: &[Vec<u8>],
    name: &str,
) -> Result<HullContent, AssetImportError> {
    let mut vertices: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for primitive in mesh.primitives() {
        let positions = attribute::<[f32; 3]>(&primitive, &Semantic::Positions, buffers)?;
        let count = content_index(positions.len())?;
        let offset = content_index(vertices.len())?;
        let primitive_indices = match primitive.indices() {
            Some(accessor) => read_indices(accessor, buffers)?,
            None => (0..count).collect(),
        };
        validate_indices(&primitive_indices, positions.len())?;
        vertices.extend(positions.into_iter().map(into_z_up));
        for index in primitive_indices {
            indices.push(index.checked_add(offset).ok_or_else(|| {
                Rejection::CollisionVertexOverflow {
                    object: name.to_owned(),
                }
            })?);
        }
    }
    if indices.is_empty() {
        return Err(Rejection::CollisionWithoutTriangles {
            object: name.to_owned(),
        }
        .into());
    }
    Ok(HullContent { vertices, indices })
}
