// SPDX-License-Identifier: GPL-3.0-or-later

use std::mem;

use gltf::{
    Accessor, Mesh, Primitive, Semantic,
    accessor::{DataType, Item, Iter},
    mesh::Mode,
};

use crate::{
    AssetImportError,
    content::{Geometry, Primitive as ContentPrimitive, UvSet, frame},
};

use super::content_index;

pub(super) fn read_geometry(
    mesh: &Mesh<'_>,
    buffers: &[Vec<u8>],
) -> Result<Geometry, AssetImportError> {
    let primitives = mesh
        .primitives()
        .map(|primitive| read_primitive(&primitive, buffers))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Geometry { primitives })
}

fn read_primitive(
    primitive: &Primitive<'_>,
    buffers: &[Vec<u8>],
) -> Result<ContentPrimitive, AssetImportError> {
    let mode = primitive.mode();
    if mode != Mode::Triangles {
        log::error!("primitive mode {mode:?} is not a triangle list");
        return Err(AssetImportError::Unsupported);
    }
    let positions = attribute::<[f32; 3]>(primitive, &Semantic::Positions, buffers)?;
    if positions.is_empty() {
        log::error!("primitive has no positions");
        return Err(AssetImportError::MissingData);
    }
    let normals = match attribute::<[f32; 3]>(primitive, &Semantic::Normals, buffers)? {
        normals if normals.is_empty() => None,
        normals if normals.len() == positions.len() => {
            Some(normals.into_iter().map(frame::vector).collect())
        }
        normals => {
            log::error!(
                "primitive has {} normals and {} positions",
                normals.len(),
                positions.len()
            );
            return Err(AssetImportError::UnexpectedLayout);
        }
    };
    let mut uv_sets = Vec::new();
    for (semantic, accessor) in primitive.attributes() {
        if let Semantic::TexCoords(set) = semantic {
            let set = match u8::try_from(set) {
                Ok(set) => set,
                Err(_) => {
                    log::error!("primitive has a UV set number {set} above 255");
                    return Err(AssetImportError::Overflow);
                }
            };
            let uvs = read_accessor::<[f32; 2]>(accessor, buffers)?;
            if uvs.len() != positions.len() {
                log::error!(
                    "primitive UV set {set} has {} values and {} positions",
                    uvs.len(),
                    positions.len()
                );
                return Err(AssetImportError::UnexpectedLayout);
            }
            uv_sets.push(UvSet { set, uvs });
        }
    }
    uv_sets.sort_by_key(|set| set.set);
    let indices = match primitive.indices() {
        Some(accessor) => Some(read_indices(accessor, buffers)?),
        None => None,
    };
    if let Some(indices) = &indices {
        validate_indices(indices, positions.len())?;
    }

    Ok(ContentPrimitive {
        material: primitive
            .material()
            .index()
            .map(content_index)
            .transpose()?,
        positions: positions.into_iter().map(frame::point).collect(),
        normals,
        uv_sets,
        indices,
    })
}

fn validate_indices(indices: &[u32], vertices: usize) -> Result<(), AssetImportError> {
    if !indices.len().is_multiple_of(3) {
        log::error!(
            "primitive has {} indices and that is not a multiple of three",
            indices.len()
        );
        return Err(AssetImportError::UnexpectedLayout);
    }
    match indices
        .iter()
        .find(|index| u64::from(**index) >= vertices as u64)
    {
        Some(index) => {
            log::error!("primitive index {index} is outside its {vertices} vertices");
            Err(AssetImportError::OutOfBounds)
        }
        None => Ok(()),
    }
}

fn read_indices(accessor: Accessor<'_>, buffers: &[Vec<u8>]) -> Result<Vec<u32>, AssetImportError> {
    match accessor.data_type() {
        DataType::U8 => Ok(read_accessor::<u8>(accessor, buffers)?
            .into_iter()
            .map(u32::from)
            .collect()),
        DataType::U16 => Ok(read_accessor::<u16>(accessor, buffers)?
            .into_iter()
            .map(u32::from)
            .collect()),
        DataType::U32 => read_accessor(accessor, buffers),
        data_type => {
            log::error!(
                "index accessor {} has component type {data_type:?}",
                accessor.index()
            );
            Err(AssetImportError::UnexpectedLayout)
        }
    }
}

fn attribute<T: Item>(
    primitive: &Primitive<'_>,
    semantic: &Semantic,
    buffers: &[Vec<u8>],
) -> Result<Vec<T>, AssetImportError> {
    match primitive.get(semantic) {
        Some(accessor) => read_accessor(accessor, buffers),
        None => Ok(Vec::new()),
    }
}

fn read_accessor<'s, 'a, T: Item>(
    accessor: Accessor<'a>,
    buffers: &'s [Vec<u8>],
) -> Result<Vec<T>, AssetImportError> {
    let index = accessor.index();
    if accessor.view().is_none() && accessor.sparse().is_none() {
        log::error!("accessor {index} has no buffer view and no sparse data");
        return Err(AssetImportError::MissingData);
    }
    if mem::size_of::<T>() != accessor.size() {
        log::error!("accessor {index} has an unexpected layout");
        return Err(AssetImportError::UnexpectedLayout);
    }
    let values = match Iter::<T>::new(accessor.clone(), |buffer| {
        buffers.get(buffer.index()).map(Vec::as_slice)
    }) {
        Some(values) => values.collect::<Vec<T>>(),
        None => {
            log::error!("accessor {index} cannot be read");
            return Err(AssetImportError::OutOfBounds);
        }
    };
    if values.len() != accessor.count() {
        log::error!(
            "accessor {index} has {} values and declares {}",
            values.len(),
            accessor.count()
        );
        return Err(AssetImportError::UnexpectedLayout);
    }
    Ok(values)
}
