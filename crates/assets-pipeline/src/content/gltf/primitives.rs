use std::mem;

use gltf::{
    Accessor, Mesh, Primitive, Semantic,
    accessor::{DataType, Item, Iter},
    mesh::Mode,
};

use crate::{
    ImportError,
    content::{Geometry, Primitive as ContentPrimitive, UvSet},
    import_error::PrimitiveMode,
};

use super::{content_index, transform::into_z_up};

pub(super) fn read_geometry(mesh: &Mesh<'_>, buffers: &[Vec<u8>]) -> Result<Geometry, ImportError> {
    let primitives = mesh
        .primitives()
        .map(|primitive| read_primitive(&primitive, buffers))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Geometry { primitives })
}

fn read_primitive(
    primitive: &Primitive<'_>,
    buffers: &[Vec<u8>],
) -> Result<ContentPrimitive, ImportError> {
    if let Some(mode) = non_triangle_mode(primitive.mode()) {
        return Err(ImportError::NonTrianglePrimitive(mode));
    }
    let positions = attribute::<[f32; 3]>(primitive, &Semantic::Positions, buffers)?;
    if positions.is_empty() {
        return Err(ImportError::PrimitiveWithoutPositions);
    }
    let normals = match attribute::<[f32; 3]>(primitive, &Semantic::Normals, buffers)? {
        normals if normals.is_empty() => None,
        normals if normals.len() == positions.len() => {
            Some(normals.into_iter().map(into_z_up).collect())
        }
        normals => {
            return Err(ImportError::NormalCountMismatch {
                normals: normals.len(),
                positions: positions.len(),
            });
        }
    };
    let mut uv_sets = Vec::new();
    for (semantic, accessor) in primitive.attributes() {
        if let Semantic::TexCoords(set) = semantic {
            let set = u8::try_from(set).map_err(|_| ImportError::UvSetOverflow { set })?;
            let uvs = read_accessor::<[f32; 2]>(accessor, buffers)?;
            if uvs.len() != positions.len() {
                return Err(ImportError::UvCountMismatch);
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
        positions: positions.into_iter().map(into_z_up).collect(),
        normals,
        uv_sets,
        indices,
    })
}

fn non_triangle_mode(mode: Mode) -> Option<PrimitiveMode> {
    match mode {
        Mode::Points => Some(PrimitiveMode::Points),
        Mode::Lines => Some(PrimitiveMode::Lines),
        Mode::LineLoop => Some(PrimitiveMode::LineLoops),
        Mode::LineStrip => Some(PrimitiveMode::LineStrips),
        Mode::TriangleStrip => Some(PrimitiveMode::TriangleStrips),
        Mode::TriangleFan => Some(PrimitiveMode::TriangleFans),
        Mode::Triangles => None,
    }
}

fn validate_indices(indices: &[u32], vertices: usize) -> Result<(), ImportError> {
    if !indices.len().is_multiple_of(3) {
        return Err(ImportError::IndexCountNotTriangles {
            count: indices.len(),
        });
    }
    match indices
        .iter()
        .find(|index| u64::from(**index) >= vertices as u64)
    {
        Some(index) => Err(ImportError::IndexOutOfRange {
            index: *index,
            vertices,
        }),
        None => Ok(()),
    }
}

fn read_indices(accessor: Accessor<'_>, buffers: &[Vec<u8>]) -> Result<Vec<u32>, ImportError> {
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
        data_type => Err(ImportError::IndexComponentType {
            accessor: accessor.index(),
            component: format!("{data_type:?}"),
        }),
    }
}

fn attribute<T: Item>(
    primitive: &Primitive<'_>,
    semantic: &Semantic,
    buffers: &[Vec<u8>],
) -> Result<Vec<T>, ImportError> {
    match primitive.get(semantic) {
        Some(accessor) => read_accessor(accessor, buffers),
        None => Ok(Vec::new()),
    }
}

fn read_accessor<'s, 'a, T: Item>(
    accessor: Accessor<'a>,
    buffers: &'s [Vec<u8>],
) -> Result<Vec<T>, ImportError> {
    let index = accessor.index();
    if accessor.view().is_none() && accessor.sparse().is_none() {
        return Err(ImportError::AccessorWithoutData { accessor: index });
    }
    if mem::size_of::<T>() != accessor.size() {
        return Err(ImportError::AccessorLayout { accessor: index });
    }
    let values = Iter::<T>::new(accessor.clone(), |buffer| {
        buffers.get(buffer.index()).map(Vec::as_slice)
    })
    .ok_or(ImportError::AccessorUnreadable { accessor: index })?
    .collect::<Vec<T>>();
    if values.len() != accessor.count() {
        return Err(ImportError::AccessorCountMismatch {
            accessor: index,
            values: values.len(),
            declared: accessor.count(),
        });
    }
    Ok(values)
}
