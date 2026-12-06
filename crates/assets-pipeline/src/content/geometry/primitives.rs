use std::mem;

use assets::{GlbImageSelector, ImageAssetId, ImageAssetPath, ImageAssetPurpose};
use gltf::{
    Accessor, Material, Mesh, Primitive, Semantic,
    accessor::{DataType, Item, Iter},
    texture,
};
use vfs::VfsPath;

use crate::{
    AssetImportError, Rejection,
    math::{cross, difference, unit_vector},
};

use super::{
    MaterialContent, Materials, PrimitiveContent, VertexContent, content_index,
    transform::into_z_up,
};

pub(super) fn read_primitives(
    mesh: &Mesh<'_>,
    buffers: &[Vec<u8>],
    materials: &mut Materials,
) -> Result<Vec<PrimitiveContent>, AssetImportError> {
    mesh.primitives()
        .map(|primitive| read_primitive(&primitive, buffers, materials))
        .collect()
}

pub(super) fn read_primitive(
    primitive: &Primitive<'_>,
    buffers: &[Vec<u8>],
    materials: &mut Materials,
) -> Result<PrimitiveContent, AssetImportError> {
    let positions = attribute::<[f32; 3]>(primitive, &Semantic::Positions, buffers)?;
    if positions.is_empty() {
        return Err(Rejection::PrimitiveWithoutPositions.into());
    }
    let normals = attribute::<[f32; 3]>(primitive, &Semantic::Normals, buffers)?;
    if !normals.is_empty() && normals.len() != positions.len() {
        return Err(Rejection::NormalCountMismatch {
            normals: normals.len(),
            positions: positions.len(),
        }
        .into());
    }
    let uvs = attribute::<[f32; 2]>(primitive, &Semantic::TexCoords(0), buffers)?;
    if !uvs.is_empty() && uvs.len() != positions.len() {
        return Err(Rejection::UvCountMismatch.into());
    }

    let positions = positions.into_iter().map(into_z_up).collect::<Vec<_>>();
    let indices = match primitive.indices() {
        Some(accessor) => read_indices(accessor, buffers)?,
        None => {
            let count = content_index(positions.len())?;
            (0..count).collect()
        }
    };
    validate_indices(&indices, positions.len())?;

    let normals = match normals.is_empty() {
        true => area_weighted_normals(&positions, &indices),
        false => normals.into_iter().map(into_z_up).collect(),
    };

    let mut vertices = Vec::with_capacity(positions.len());
    for (index, position) in positions.iter().enumerate() {
        vertices.push(VertexContent {
            position: *position,
            normal: normals[index],
            uv: uvs.get(index).copied().unwrap_or([0.0, 0.0]),
        });
    }

    let material = material_content(&primitive.material(), &materials.glb);

    Ok(PrimitiveContent {
        material: materials.intern(material),
        vertices,
        indices,
    })
}

pub(super) fn validate_indices(
    indices: &[u32],
    vertex_count: usize,
) -> Result<(), AssetImportError> {
    if !indices.len().is_multiple_of(3) {
        return Err(Rejection::IndexCountNotTriangles {
            count: indices.len(),
        }
        .into());
    }
    if let Some(index) = indices
        .iter()
        .find(|index| u64::from(**index) >= vertex_count as u64)
    {
        return Err(Rejection::IndexOutOfRange {
            index: *index,
            vertices: vertex_count,
        }
        .into());
    }
    Ok(())
}

pub(super) fn area_weighted_normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut normals = vec![[0.0; 3]; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [first, second, third] = triangle.map(|index| positions[index as usize]);
        let normal = cross(difference(second, first), difference(third, first));
        for index in triangle {
            let accumulated = &mut normals[*index as usize];
            for axis in 0..3 {
                accumulated[axis] += normal[axis];
            }
        }
    }
    normals.into_iter().map(unit_vector).collect()
}

pub(super) fn material_content(material: &Material<'_>, glb: &VfsPath) -> MaterialContent {
    let pbr = material.pbr_metallic_roughness();
    MaterialContent {
        name: material.name().unwrap_or_default().to_owned(),
        base_color: pbr.base_color_factor(),
        metallic: pbr.metallic_factor(),
        roughness: pbr.roughness_factor(),
        emissive_color: material.emissive_factor(),
        emissive_power: material.emissive_strength().unwrap_or(1.0),
        base_color_map: pbr
            .base_color_texture()
            .map(|info| image_id(glb, &info.texture(), ImageAssetPurpose::Texture)),
        metallic_roughness_map: pbr
            .metallic_roughness_texture()
            .map(|info| image_id(glb, &info.texture(), ImageAssetPurpose::NonColor)),
        normal_map: material
            .normal_texture()
            .map(|texture| image_id(glb, &texture.texture(), ImageAssetPurpose::Normal)),
        occlusion_map: material
            .occlusion_texture()
            .map(|texture| image_id(glb, &texture.texture(), ImageAssetPurpose::NonColor)),
        emissive_map: material
            .emissive_texture()
            .map(|info| image_id(glb, &info.texture(), ImageAssetPurpose::Texture)),
    }
}

pub(super) fn image_id(
    glb: &VfsPath,
    texture: &texture::Texture<'_>,
    purpose: ImageAssetPurpose,
) -> ImageAssetId {
    ImageAssetId::new(
        ImageAssetPath::Glb {
            glb: glb.clone(),
            image: GlbImageSelector::Index(texture.source().index()),
        },
        purpose,
    )
    .with_mips(true)
}

pub(super) fn attribute<T: Item>(
    primitive: &Primitive<'_>,
    semantic: &Semantic,
    buffers: &[Vec<u8>],
) -> Result<Vec<T>, AssetImportError> {
    match primitive.get(semantic) {
        Some(accessor) => read_accessor(accessor, buffers),
        None => Ok(Vec::new()),
    }
}

pub(super) fn read_indices(
    accessor: Accessor<'_>,
    buffers: &[Vec<u8>],
) -> Result<Vec<u32>, AssetImportError> {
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
        data_type => Err(Rejection::IndexComponentType {
            accessor: accessor.index(),
            component: format!("{data_type:?}"),
        }
        .into()),
    }
}

pub(super) fn read_accessor<'s, 'a, T: Item>(
    accessor: Accessor<'a>,
    buffers: &'s [Vec<u8>],
) -> Result<Vec<T>, AssetImportError> {
    let index = accessor.index();
    if accessor.view().is_none() && accessor.sparse().is_none() {
        return Err(Rejection::AccessorWithoutData { accessor: index }.into());
    }
    if mem::size_of::<T>() != accessor.size() {
        return Err(Rejection::AccessorLayout { accessor: index }.into());
    }
    let values = Iter::<T>::new(accessor.clone(), |buffer| {
        buffers.get(buffer.index()).map(Vec::as_slice)
    })
    .ok_or(Rejection::AccessorUnreadable { accessor: index })?
    .collect::<Vec<T>>();
    if values.len() != accessor.count() {
        return Err(Rejection::AccessorCountMismatch {
            accessor: index,
            values: values.len(),
            declared: accessor.count(),
        }
        .into());
    }
    Ok(values)
}
