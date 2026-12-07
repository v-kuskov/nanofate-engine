use assets::{
    GlbImageSelector, ImageAssetId, ImageAssetPath, ImageAssetPurpose, MaterialAsset,
    MaterialRecord,
};
use vfs::VfsPath;

use crate::{
    Rejection,
    content::{
        Content, ImageData, ImageIndex, Material,
        names::{default_material_name, file_stem},
    },
};

/// Builds the material records of `content` and the index of the default
/// material that a primitive without one draws with.
pub(super) fn build(content: &Content) -> Result<(Vec<MaterialRecord>, Option<u32>), Rejection> {
    check_materials(content)?;
    let mut records = content
        .materials()
        .iter()
        .map(|material| record(content, material))
        .collect::<Vec<_>>();
    let default = needs_default(content).then(|| {
        let index = index_of(records.len());
        records.push(MaterialRecord {
            name: default_name(content.source()),
            material: default_asset(),
        });
        index
    });
    Ok((records, default))
}

fn check_materials(content: &Content) -> Result<(), Rejection> {
    let materials = content.materials().len();
    for geometry in content.geometries() {
        for primitive in &geometry.primitives {
            if let Some(material) = primitive.material
                && material.position() as usize >= materials
            {
                return Err(Rejection::MaterialIndexOutOfRange {
                    material: material.position(),
                    materials,
                });
            }
        }
    }
    let images = content.images().len();
    for material in content.materials() {
        let indices = [
            material.base_color_map,
            material.metallic_roughness_map,
            material.normal_map,
            material.occlusion_map,
            material.emissive_map,
        ];
        for image in indices.into_iter().flatten() {
            if image.position() as usize >= images {
                return Err(Rejection::ImageIndexOutOfRange {
                    image: image.position(),
                    images,
                });
            }
        }
    }
    Ok(())
}

fn needs_default(content: &Content) -> bool {
    content
        .geometries()
        .iter()
        .flat_map(|geometry| &geometry.primitives)
        .any(|primitive| primitive.material.is_none())
}

fn record(content: &Content, material: &Material) -> MaterialRecord {
    MaterialRecord {
        name: material.name.clone(),
        material: MaterialAsset {
            base_color: material.base_color,
            metallic: material.metallic,
            roughness: material.roughness,
            emissive_color: material.emissive_color,
            emissive_power: material.emissive_power,
            base_color_map: image(content, material.base_color_map, ImageAssetPurpose::Texture),
            metallic_roughness_map: image(
                content,
                material.metallic_roughness_map,
                ImageAssetPurpose::NonColor,
            ),
            normal_map: image(content, material.normal_map, ImageAssetPurpose::Normal),
            occlusion_map: image(content, material.occlusion_map, ImageAssetPurpose::NonColor),
            emissive_map: image(content, material.emissive_map, ImageAssetPurpose::Texture),
        },
    }
}

fn image(
    content: &Content,
    index: Option<ImageIndex>,
    purpose: ImageAssetPurpose,
) -> Option<ImageAssetId> {
    let image = content.image(index?);
    let source = match &image.data {
        ImageData::Embedded(_) => ImageAssetPath::Glb {
            glb: content.source().clone(),
            image: GlbImageSelector::Index(index?.position() as usize),
        },
        ImageData::File(path) => ImageAssetPath::File(path.clone()),
    };
    Some(ImageAssetId::new(source, purpose).with_mips(true))
}

fn default_asset() -> MaterialAsset {
    MaterialAsset {
        base_color: [1.0; 4],
        metallic: 1.0,
        roughness: 1.0,
        emissive_color: [0.0; 3],
        emissive_power: 1.0,
        base_color_map: None,
        metallic_roughness_map: None,
        normal_map: None,
        occlusion_map: None,
        emissive_map: None,
    }
}

fn default_name(source: &VfsPath) -> String {
    default_material_name(file_stem(source))
}

fn index_of(value: usize) -> u32 {
    u32::try_from(value).expect("a material count fits in u32")
}
