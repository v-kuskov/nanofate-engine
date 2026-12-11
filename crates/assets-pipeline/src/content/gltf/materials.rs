// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;

use gltf::{Gltf, Material, texture};

use crate::{
    AssetImportError,
    content::{
        ImageIndex, Material as ContentMaterial,
        names::{self, material_name, unique},
    },
};

use super::content_index;

pub(super) fn read_materials(
    gltf: &Gltf,
    stem: &str,
) -> Result<Vec<ContentMaterial>, AssetImportError> {
    let mut taken = names::taken(gltf.materials().map(|material| material.name()));
    gltf.materials()
        .enumerate()
        .map(|(index, material)| read_material(&material, stem, index, &mut taken))
        .collect()
}

fn read_material(
    material: &Material<'_>,
    stem: &str,
    index: usize,
    taken: &mut HashSet<String>,
) -> Result<ContentMaterial, AssetImportError> {
    let pbr = material.pbr_metallic_roughness();
    let mut name = material_name(stem, index, material.name());
    if material.name().is_none_or(str::is_empty) {
        name = unique(name, taken);
    }
    Ok(ContentMaterial {
        name,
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

fn image_index(
    texture: Option<texture::Texture<'_>>,
) -> Result<Option<ImageIndex>, AssetImportError> {
    texture
        .map(|texture| content_index(texture.source().index()))
        .transpose()
}
