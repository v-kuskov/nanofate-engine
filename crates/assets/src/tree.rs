// SPDX-License-Identifier: GPL-3.0-or-later

//! The Member Tree of a Bundle: the graph that the Asset Refs inside the payloads
//! of its Members form, with the slot named on every edge.
//!
//! Two Member payload types hold an Asset Ref: a Model Collection Asset names
//! its Models, and a Model Asset names the Images of the texture slots of its
//! materials. A Model Asset holds a Material Asset in turn, and a Material Asset
//! holds the Image of each of its texture slots. Every other Member payload holds
//! none, so these two Member payload types are the whole of the tree, and a
//! Member that no Asset Ref reaches still stands in it.
//!
//! The slots of an edge belong to the payload type that holds it, so the
//! [`Refs`] implementation of a payload type is the one place that names its
//! slots. [`HOLDERS`] is the one list of the Member payload types that hold an
//! Asset Ref; a payload type that is not a Member payload, such as
//! [`MaterialAsset`], implements [`Refs`] and is reached through the [`Refs`]
//! implementation of the Member payload that holds it.

use uuid::Uuid;

use crate::file::DecodeError;
use crate::{
    Asset, AssetId, AssetRef, Bundle, BundleMember, MaterialAsset, ModelAsset, ModelCollectionAsset,
};

/// A payload that holds Asset Refs.
///
/// A slot names the place that holds the ref: the name of the Model in a Model
/// Collection Asset, or the material and the texture slot of a Model Asset.
pub trait Refs {
    /// Returns every Asset Ref that this payload holds, each with the slot that
    /// reaches it.
    fn refs(&self) -> Vec<(String, AssetRef)>;
}

impl Refs for ModelCollectionAsset {
    fn refs(&self) -> Vec<(String, AssetRef)> {
        self.models
            .iter()
            .map(|entry| (entry.name.clone(), entry.model))
            .collect()
    }
}

impl Refs for MaterialAsset {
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

impl Refs for ModelAsset {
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

/// The read of the refs of the payload of one Member.
type Read = fn(&Bundle, AssetId) -> Result<Vec<(String, AssetRef)>, DecodeError>;

/// The Member payload types that hold an Asset Ref, each with the read of its
/// refs.
///
/// This is the one list of the Member payload types that hold an Asset Ref: a
/// Member payload type that gains an Asset Ref takes one row here, and every
/// reader of the Member Tree follows. A payload type that is not a Member
/// payload and holds an Asset Ref, such as [`MaterialAsset`], is declared by its
/// own [`Refs`] implementation and composed into the Member payload that holds
/// it.
static HOLDERS: &[(Uuid, Read)] = &[
    (ModelCollectionAsset::TYPE, read::<ModelCollectionAsset>),
    (ModelAsset::TYPE, read::<ModelAsset>),
];

/// Decodes the payload of the Member `id` as `A` and returns the refs that it
/// holds.
fn read<A: Asset + Refs>(
    bundle: &Bundle,
    id: AssetId,
) -> Result<Vec<(String, AssetRef)>, DecodeError> {
    Ok(bundle.load::<A>(AssetRef::new::<A>(id))?.refs())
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
        match HOLDERS
            .iter()
            .find(|(asset_type, _)| *asset_type == member.asset_type())
        {
            Some((_, read)) => read(self.bundle, member.id()),
            None => Ok(Vec::new()),
        }
    }
}
