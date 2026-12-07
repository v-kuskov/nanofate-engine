//! Reads the material table of a glTF source.

use gltf::{Gltf, Material, texture};

use crate::{ImportError, content::Material as ContentMaterial};

use super::content_index;

pub(super) fn read_materials(gltf: &Gltf, stem: &str) -> Result<Vec<ContentMaterial>, ImportError> {
    gltf.materials()
        .enumerate()
        .map(|(index, material)| read_material(&material, stem, index))
        .collect()
}

fn read_material(
    material: &Material<'_>,
    stem: &str,
    index: usize,
) -> Result<ContentMaterial, ImportError> {
    let pbr = material.pbr_metallic_roughness();
    Ok(ContentMaterial {
        name: material_name(material, stem, index),
        base_color: pbr.base_color_factor(),
        metallic: pbr.metallic_factor(),
        roughness: pbr.roughness_factor(),
        emissive_color: material.emissive_factor(),
        emissive_power: material.emissive_strength().unwrap_or(1.0),
        base_color_map: image_index(pbr.base_color_texture().map(|info| info.texture()))?,
        metallic_roughness_map: image_index(
            pbr.metallic_roughness_texture().map(|info| info.texture()),
        )?,
        normal_map: image_index(material.normal_texture().map(|info| info.texture()))?,
        occlusion_map: image_index(material.occlusion_texture().map(|info| info.texture()))?,
        emissive_map: image_index(material.emissive_texture().map(|info| info.texture()))?,
    })
}

fn image_index(texture: Option<texture::Texture<'_>>) -> Result<Option<u32>, ImportError> {
    texture
        .map(|texture| content_index(texture.source().index()))
        .transpose()
}

fn material_name(material: &Material<'_>, stem: &str, index: usize) -> String {
    match material.name() {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => format!("{stem}_material_{index}"),
    }
}
