// SPDX-License-Identifier: GPL-3.0-or-later

//! The payload view of one Member: the fields that its asset type declares.
//!
//! One view belongs to one asset type, because the fields of two of them have
//! nothing in common. Every view decodes the payload by its type and reads no
//! raw byte, so the tool holds no second reader of the format.

use assets::file::DecodeError;
use assets::{
    Asset, AssetRef, AudioAsset, Bundle, BundleMember, ImageAsset, ModelAsset,
    ModelCollectionAsset, ShaderAsset,
};

/// Returns the fields that the payload of `member` declares, as the name of each
/// field and its value.
///
/// # Errors
///
/// Returns a [DecodeError] when the payload does not decode as the asset type
/// that the Member records.
pub fn fields(
    bundle: &Bundle,
    member: &BundleMember,
) -> Result<Vec<(&'static str, String)>, DecodeError> {
    let id = member.id();
    let mut fields = Vec::new();
    if member.asset_type() == ImageAsset::TYPE {
        let image: ImageAsset = bundle.load(AssetRef::new::<ImageAsset>(id))?;
        fields.push(("format", format!("{:?}", image.format())));
        fields.push(("mip count", image.mip_count().to_string()));
        fields.push(("size", format!("{:?}", image.size())));
    } else if member.asset_type() == ShaderAsset::TYPE {
        let shader: ShaderAsset = bundle.load(AssetRef::new::<ShaderAsset>(id))?;
        fields.push(("stage", format!("{:?}", shader.stage)));
        fields.push(("bytecode bytes", shader.bytecode.len().to_string()));
    } else if member.asset_type() == AudioAsset::TYPE {
        let audio: AudioAsset = bundle.load(AssetRef::new::<AudioAsset>(id))?;
        match &audio {
            AudioAsset::Opus {
                channel_count,
                pre_skip,
                frame_count,
                packets,
            } => {
                fields.push(("codec", String::from("opus")));
                fields.push(("channel count", channel_count.to_string()));
                fields.push(("pre skip", pre_skip.to_string()));
                fields.push(("frame count", frame_count.to_string()));
                fields.push(("packets", packets.len().to_string()));
            }
            AudioAsset::Pcm {
                sample_rate,
                channel_count,
                frames,
            } => {
                fields.push(("codec", String::from("pcm")));
                fields.push(("sample rate", sample_rate.to_string()));
                fields.push(("channel count", channel_count.to_string()));
                fields.push((
                    "frames",
                    (frames.len() / usize::from(*channel_count)).to_string(),
                ));
            }
        }
    } else if member.asset_type() == ModelAsset::TYPE {
        let model: ModelAsset = bundle.load(AssetRef::new::<ModelAsset>(id))?;
        fields.push(("vertices", model.positions.len().to_string()));
        fields.push(("index bytes", model.indices.len().to_string()));
        fields.push(("materials", model.materials.len().to_string()));
        fields.push(("meshes", model.meshes.len().to_string()));
        fields.push(("meshlets", model.meshlets.len().to_string()));
        fields.push(("details", model.details.len().to_string()));
        fields.push(("nodes", model.nodes.len().to_string()));
        fields.push(("bounds", model.bounds.len().to_string()));
        fields.push((
            "collision vertices",
            model.collision_vertices.len().to_string(),
        ));
    } else if member.asset_type() == ModelCollectionAsset::TYPE {
        let collection: ModelCollectionAsset =
            bundle.load(AssetRef::new::<ModelCollectionAsset>(id))?;
        fields.push(("models", collection.models.len().to_string()));
        for entry in &collection.models {
            fields.push(("model", format!("{} {}", entry.name, entry.model.id())));
        }
    } else {
        fields.push((
            "view",
            String::from("none: the tool holds no view of this asset type"),
        ));
    }
    Ok(fields)
}
