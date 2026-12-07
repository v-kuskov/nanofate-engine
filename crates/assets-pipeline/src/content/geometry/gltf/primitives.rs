use std::mem;

use gltf::{
    Accessor, Mesh, Primitive,
    accessor::{Item, Iter},
};

use crate::{
    ImportError,
    content::{Geometry, Primitive as ContentPrimitive},
};

use super::transform::into_z_up;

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
    let positions = attribute::<[f32; 3]>(primitive, &gltf::Semantic::Positions, buffers)?;
    if positions.is_empty() {
        return Err(ImportError::PrimitiveWithoutPositions);
    }
    let positions = positions.into_iter().map(into_z_up).collect();

    Ok(ContentPrimitive {
        material: None,
        positions,
        normals: None,
        uv_sets: Vec::new(),
        indices: None,
    })
}

fn attribute<T: Item>(
    primitive: &Primitive<'_>,
    semantic: &gltf::Semantic,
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
