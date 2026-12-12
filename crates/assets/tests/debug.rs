// SPDX-License-Identifier: GPL-3.0-or-later

//! The Debug Bundle: the header of a Debug Mode Asset, the Name Index, and the
//! refusal between the two forms of one Bundle.

use assets::debug::{DebugBundleLayout, HEADER_LEN, INDEX_FILE, MAGIC};
use assets::file::{AssetFile, OpenError, Part};
use assets::{Asset, AssetId, ShaderAsset, ShaderAssetType};
use speedy::Writable;

/// A Shader Asset of `len` bytes that all carry `byte`.
fn shader(byte: u8, len: usize) -> ShaderAsset {
    ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![byte; len],
    }
}

/// The Asset Id that the test names by the text.
fn id(text: &str) -> AssetId {
    AssetId::of(&[text.as_bytes()])
}

/// The files of the Debug Bundle that holds `parts`.
fn files(parts: impl IntoIterator<Item = (AssetId, Part)>) -> Vec<(String, Vec<u8>)> {
    DebugBundleLayout::new(parts)
        .expect("the parts of a test bundle hold one id and one name each")
        .files()
        .collect()
}

/// The part that holds `asset`, under `name` when the test names it.
fn part(asset: &ShaderAsset, name: Option<&str>) -> Part {
    match name {
        Some(name) => Part::named(name, asset),
        None => Part::new(asset),
    }
    .expect("a record of the test content serializes")
}

#[test]
fn a_debug_mode_asset_carries_the_header_and_then_the_payload_as_it_stands() {
    let asset = shader(0x2a, 8);
    let files = files([(id("hero"), part(&asset, None))]);

    assert_eq!(files.len(), 2, "the bundle holds one Member and the index");
    let (name, bytes) = &files[0];
    assert_eq!(
        name,
        &id("hero").to_string(),
        "a Debug Mode Asset is named by the Asset Id of its Member"
    );
    assert!(
        bytes.starts_with(&MAGIC),
        "a Debug Mode Asset starts with the Debug magic"
    );
    assert_ne!(
        MAGIC,
        assets::file::MAGIC,
        "the two forms refuse each other at their first byte"
    );
    assert_eq!(
        &bytes[8..24],
        ShaderAsset::TYPE.as_bytes().as_slice(),
        "the header names the Asset Type Id"
    );
    assert_eq!(
        &bytes[24..28],
        ShaderAsset::VERSION.to_le_bytes().as_slice(),
        "the header names the payload version"
    );
    assert_eq!(
        &bytes[HEADER_LEN..],
        asset
            .write_to_vec()
            .expect("the payload serializes")
            .as_slice(),
        "the payload follows the header as it stands"
    );
    assert_eq!(files[1].0, INDEX_FILE, "the Name Index ends the bundle");
}

#[test]
fn the_name_index_gives_every_name_its_asset_id_and_no_name_of_an_unnamed_member() {
    let files = files([
        (id("a"), part(&shader(0x01, 4), Some("hero"))),
        (id("b"), part(&shader(0x02, 4), Some("my hero"))),
        (id("c"), part(&shader(0x03, 4), None)),
    ]);

    let (name, bytes) = files.last().expect("the bundle holds the Name Index");
    assert_eq!(name, INDEX_FILE);

    let text = String::from_utf8(bytes.clone()).expect("the Name Index is text");
    assert_eq!(
        text,
        format!(
            "\"hero\" = \"{}\"\n\"my hero\" = \"{}\"\n",
            id("a"),
            id("b")
        ),
        "the Name Index gives every name its Asset Id as 32 lowercase hex characters"
    );
}

#[test]
fn a_bundle_reader_refuses_a_debug_mode_asset() {
    let asset = shader(0x2a, 64);
    let files = files([(id("hero"), part(&asset, None))]);
    let (_, bytes) = &files[0];

    assert!(
        matches!(AssetFile::open(bytes), Err(OpenError::BadMagic)),
        "a Bundle reader refuses a Debug Mode Asset at its first byte"
    );
}
