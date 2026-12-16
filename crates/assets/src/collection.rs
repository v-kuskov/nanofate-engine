// SPDX-License-Identifier: GPL-3.0-or-later

//! The Model Collection payload: several Models of one source, each reached by
//! the name that it was authored with.

use speedy::{Readable, Writable};
use uuid::uuid;

use crate::{Asset, AssetRef, ModelAsset};

/// One Model of a Model Collection Asset.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
pub struct ModelCollectionEntry {
    /// The base name of the source root that the Model was cooked from, without
    /// its Threshold suffix.
    pub name: String,
    /// The ref to the Model Asset that holds the Model of that root.
    pub model: AssetRef<ModelAsset>,
}

/// The Models of one source, in source root order.
///
/// The collection holds no geometry: each Model lies in its own Model Asset, and
/// a reader reaches one by the name that it was authored with. Every Model
/// Asset of a collection is a Member of the Bundle that holds the collection,
/// so one open gives every piece.
#[derive(Debug, Readable, Writable)]
pub struct ModelCollectionAsset {
    /// One entry per Model, in source root order.
    pub models: Vec<ModelCollectionEntry>,
}

impl Asset for ModelCollectionAsset {
    const TYPE: uuid::Uuid = uuid!("5cd636a1-16a7-4c01-8acf-ba26c0796147");

    const VERSION: u32 = 1;
}
