use std::mem;

use gltf::{
    Accessor, Mesh, Primitive, Semantic,
    accessor::{DataType, Item, Iter},
    mesh::Mode,
};

use crate::{
    AssetImportError,
    content::{Geometry, Primitive as ContentPrimitive, UvSet, frame, rule::ImportRule},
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
        let reason = ImportRule::NonTrianglePrimitive { mode };
        log::error!("{reason}");
        return Err(AssetImportError::Unsupported);
    }
    let positions = attribute::<[f32; 3]>(primitive, &Semantic::Positions, buffers)?;
    if positions.is_empty() {
        let reason = ImportRule::PrimitiveWithoutPositions;
        log::error!("{reason}");
        return Err(AssetImportError::MissingData);
    }
    let normals = match attribute::<[f32; 3]>(primitive, &Semantic::Normals, buffers)? {
        normals if normals.is_empty() => None,
        normals if normals.len() == positions.len() => {
            Some(normals.into_iter().map(frame::vector).collect())
        }
        normals => {
            let reason = ImportRule::NormalCountMismatch {
                normals: normals.len(),
                positions: positions.len(),
            };
            log::error!("{reason}");
            return Err(AssetImportError::UnexpectedLayout);
        }
    };
    let mut uv_sets = Vec::new();
    for (semantic, accessor) in primitive.attributes() {
        if let Semantic::TexCoords(set) = semantic {
            let set = match u8::try_from(set) {
                Ok(set) => set,
                Err(_) => {
                    let reason = ImportRule::UvSetOverflow { set };
                    log::error!("{reason}");
                    return Err(AssetImportError::Overflow);
                }
            };
            let uvs = read_accessor::<[f32; 2]>(accessor, buffers)?;
            if uvs.len() != positions.len() {
                let reason = ImportRule::UvCountMismatch;
                log::error!("{reason}");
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
        let reason = ImportRule::IndexCountNotTriangles {
            count: indices.len(),
        };
        log::error!("{reason}");
        return Err(AssetImportError::UnexpectedLayout);
    }
    match indices
        .iter()
        .find(|index| u64::from(**index) >= vertices as u64)
    {
        Some(index) => {
            let reason = ImportRule::IndexOutOfRange {
                index: *index,
                vertices,
            };
            log::error!("{reason}");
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
            let reason = ImportRule::IndexComponentType {
                accessor: accessor.index(),
                component: format!("{data_type:?}"),
            };
            log::error!("{reason}");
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
        let reason = ImportRule::AccessorWithoutData { accessor: index };
        log::error!("{reason}");
        return Err(AssetImportError::MissingData);
    }
    if mem::size_of::<T>() != accessor.size() {
        let reason = ImportRule::AccessorLayout { accessor: index };
        log::error!("{reason}");
        return Err(AssetImportError::UnexpectedLayout);
    }
    let values = match Iter::<T>::new(accessor.clone(), |buffer| {
        buffers.get(buffer.index()).map(Vec::as_slice)
    }) {
        Some(values) => values.collect::<Vec<T>>(),
        None => {
            let reason = ImportRule::AccessorUnreadable { accessor: index };
            log::error!("{reason}");
            return Err(AssetImportError::OutOfBounds);
        }
    };
    if values.len() != accessor.count() {
        let reason = ImportRule::AccessorCountMismatch {
            accessor: index,
            values: values.len(),
            declared: accessor.count(),
        };
        log::error!("{reason}");
        return Err(AssetImportError::UnexpectedLayout);
    }
    Ok(values)
}
