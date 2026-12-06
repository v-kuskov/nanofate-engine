use gltf::{Gltf, Semantic, mesh::Mode};

use crate::{AssetImportError, UnsupportedFeature, rejection::PrimitiveMode};

pub(super) const TEXTURE_TRANSFORM: &str = "KHR_texture_transform";

pub(super) fn reject_unsupported(gltf: &Gltf) -> Result<(), AssetImportError> {
    if gltf.skins().next().is_some() {
        return Err(UnsupportedFeature::Skins.into());
    }
    if gltf.animations().next().is_some() {
        return Err(UnsupportedFeature::Animations.into());
    }
    if has_texture_transform(gltf) {
        return Err(UnsupportedFeature::TextureTransform.into());
    }

    for mesh in gltf.meshes() {
        if mesh.weights().is_some() {
            return Err(UnsupportedFeature::MorphTargets.into());
        }
        for primitive in mesh.primitives() {
            if primitive.morph_targets().next().is_some() {
                return Err(UnsupportedFeature::MorphTargets.into());
            }
            if let Some(mode) = non_triangle_mode(primitive.mode()) {
                return Err(UnsupportedFeature::PrimitiveMode(mode).into());
            }
            if primitive.get(&Semantic::TexCoords(1)).is_some() {
                return Err(UnsupportedFeature::SecondUvSet.into());
            }
            if primitive.material().normal_texture().is_some()
                && primitive.get(&Semantic::TexCoords(0)).is_none()
            {
                return Err(UnsupportedFeature::NormalMapWithoutUvs.into());
            }
        }
    }
    Ok(())
}

pub(super) fn non_triangle_mode(mode: Mode) -> Option<PrimitiveMode> {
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

pub(super) fn has_texture_transform(gltf: &Gltf) -> bool {
    if gltf
        .extensions_used()
        .chain(gltf.extensions_required())
        .any(|name| name == TEXTURE_TRANSFORM)
    {
        return true;
    }

    gltf.document.as_json().materials.iter().any(|material| {
        let pbr = &material.pbr_metallic_roughness;
        let infos = [
            &pbr.base_color_texture,
            &pbr.metallic_roughness_texture,
            &material.emissive_texture,
        ];
        let transformed = infos.into_iter().flatten().any(|info| {
            info.extensions
                .as_ref()
                .is_some_and(|extensions| extensions.texture_transform.is_some())
        });
        let normal = material
            .normal_texture
            .as_ref()
            .and_then(|texture| texture.extensions.as_ref())
            .is_some_and(|extensions| extensions.others.contains_key(TEXTURE_TRANSFORM));
        let occlusion = material
            .occlusion_texture
            .as_ref()
            .and_then(|texture| texture.extensions.as_ref())
            .is_some_and(|extensions| extensions.others.contains_key(TEXTURE_TRANSFORM));
        transformed || normal || occlusion
    })
}
