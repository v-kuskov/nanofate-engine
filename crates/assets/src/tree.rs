// SPDX-License-Identifier: GPL-3.0-or-later

//! The Member Tree of a Bundle: the graph that the Asset Refs inside the payloads
//! of its Members form, with the slot named on every edge.
//!
//! Three Member payload types hold an Asset Ref: a Model Collection Asset
//! names its Models, a Model Asset names the Images of the texture slots of its
//! materials, and a Font Asset names its atlas Image Asset. A Model Asset holds a
//! Material Asset in turn, and a Material Asset holds the Image of each of its
//! texture slots. Every other Member payload holds none, so these three Member
//! payload types are the whole of the tree, and a Member that no Asset Ref
//! reaches still stands in it.
//!
//! The slots of an edge belong to the payload type that holds it, so the `refs`
//! of a payload type is the one place that names its slots. [`MemberTree::refs`]
//! is the one place that maps an Asset Type Id to the read of its refs.

use crate::file::DecodeError;
use crate::{
    Asset, AssetRef, Bundle, BundleMember, FontAsset, MaterialAsset, ModelAsset,
    ModelCollectionAsset,
};

impl FontAsset {
    /// Returns the Asset Ref of the atlas Image Asset of this payload.
    fn refs(&self) -> Vec<(String, AssetRef)> {
        vec![(String::from("atlas"), self.atlas())]
    }
}

impl ModelCollectionAsset {
    /// Returns the Asset Refs that this payload holds, each with the name of the
    /// Model that reaches it.
    fn refs(&self) -> Vec<(String, AssetRef)> {
        self.models
            .iter()
            .map(|entry| (entry.name.clone(), entry.model))
            .collect()
    }
}

impl MaterialAsset {
    /// Returns the Asset Refs of the texture slots of this material, each with
    /// the slot that reaches it.
    fn refs(&self) -> Vec<(String, AssetRef)> {
        [
            ("base_color_map", self.base_color_map),
            ("metallic_roughness_map", self.metallic_roughness_map),
            ("normal_map", self.normal_map),
            ("occlusion_map", self.occlusion_map),
            ("emissive_map", self.emissive_map),
        ]
        .into_iter()
        .filter_map(|(slot, reference)| Some((String::from(slot), reference?)))
        .collect()
    }
}

impl ModelAsset {
    /// Returns the Asset Refs that this payload holds, each with the material
    /// and the slot that reaches it.
    fn refs(&self) -> Vec<(String, AssetRef)> {
        let mut found = Vec::new();
        for (index, material) in self.materials.iter().enumerate() {
            let name = self
                .material_names
                .get(index)
                .map_or("material", String::as_str);
            for (slot, reference) in material.refs() {
                found.push((format!("{name}/{slot}"), reference));
            }
        }
        found
    }
}

/// The Member Tree of a Bundle.
///
/// A Bundle holds the tree, so this value borrows one and reads the payloads that
/// it holds. The reader decodes a payload only for the Member that it asks about,
/// so a tree of a large Bundle costs one decode per Member that the caller walks.
#[derive(Debug, Clone, Copy)]
pub struct MemberTree<'a> {
    /// The Bundle whose payloads the tree reads.
    bundle: &'a Bundle,
}

impl<'a> MemberTree<'a> {
    /// Returns the Member Tree of `bundle`.
    #[must_use]
    pub fn new(bundle: &'a Bundle) -> Self {
        Self { bundle }
    }

    /// Returns the Asset Refs that the payload of `member` holds, each with the
    /// slot that reaches it.
    ///
    /// A payload of a type that holds no Asset Ref holds no edge, which is no
    /// failure of the read.
    ///
    /// # Errors
    ///
    /// Returns a [DecodeError] when the payload does not decode as the asset type
    /// that `member` records.
    pub fn refs(&self, member: &BundleMember) -> Result<Vec<(String, AssetRef)>, DecodeError> {
        let asset_type = member.asset_type();
        if asset_type == ModelCollectionAsset::TYPE {
            let payload = self
                .bundle
                .load::<ModelCollectionAsset>(AssetRef::new::<ModelCollectionAsset>(member.id()))?;
            return Ok(payload.refs());
        }
        if asset_type == ModelAsset::TYPE {
            let payload = self
                .bundle
                .load::<ModelAsset>(AssetRef::new::<ModelAsset>(member.id()))?;
            return Ok(payload.refs());
        }
        if asset_type == FontAsset::TYPE {
            let payload = self
                .bundle
                .load::<FontAsset>(AssetRef::new::<FontAsset>(member.id()))?;
            return Ok(payload.refs());
        }
        Ok(Vec::new())
    }
}
