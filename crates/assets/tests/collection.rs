// SPDX-License-Identifier: GPL-3.0-or-later

//! The Model Collection Asset: several Models of one source, each reached by a
//! ref.

use assets::{AssetId, AssetRef, ModelAsset, ModelCollectionAsset, ModelCollectionEntry};
use speedy::{Readable, Writable};

/// The Asset Id that the test names by the text.
fn id(text: &str) -> AssetId {
    AssetId::of(&[text.as_bytes()])
}

#[test]
fn a_collection_keeps_the_ref_of_every_model() {
    let collection = ModelCollectionAsset {
        models: vec![
            ModelCollectionEntry {
                name: String::from("hero"),
                model: AssetRef::new::<ModelAsset>(id("hero")),
            },
            ModelCollectionEntry {
                name: String::from("rock"),
                model: AssetRef::new::<ModelAsset>(id("rock")),
            },
        ],
    };

    let bytes = collection.write_to_vec().unwrap();
    let loaded = ModelCollectionAsset::read_from_buffer_copying_data(&bytes).unwrap();

    assert_eq!(loaded.models.len(), 2);
    assert_eq!(loaded.models[0].name, "hero");
    assert_eq!(
        loaded.models[0].model,
        AssetRef::new::<ModelAsset>(id("hero")),
        "a ref of a payload survives the round trip"
    );
    assert_eq!(loaded.models[1].name, "rock");
    assert_eq!(
        loaded.models[1].model,
        AssetRef::new::<ModelAsset>(id("rock"))
    );
}
