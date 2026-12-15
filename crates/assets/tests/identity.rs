// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Id: one value per asset, fixed by this crate.

use assets::{AssetId, blob_hash, blob_hash_parts};

/// The canonical parts of the request that the test names.
fn parts() -> Vec<&'static [u8]> {
    vec![b"content/mesh.gltf".as_slice(), b"lod=0;".as_slice()]
}

#[test]
fn the_asset_id_is_fixed_by_this_crate() {
    assert_eq!(
        AssetId::of(&parts()).to_string(),
        "38738c1acaf8c1b662447de4373eba4f",
        "the value is FNV-1a over the length of each part and its bytes, and a toolchain upgrade cannot change it"
    );
}

#[test]
fn an_asset_id_is_sixteen_bytes_wide() {
    assert_eq!(
        AssetId::of(&parts()).to_string().len(),
        32,
        "the id is a 128-bit value, so a collision needs a birthday attack"
    );
}

#[test]
fn one_asset_gives_one_id() {
    assert_eq!(AssetId::of(&parts()), AssetId::of(&parts()));
}

#[test]
fn assets_that_differ_give_different_ids() {
    let id = AssetId::of(&parts());

    assert_ne!(
        id,
        AssetId::of(&[b"content/mesh.gltf".as_slice(), b"lod=1;".as_slice()]),
        "another set of settings is another asset"
    );
    assert_ne!(
        id,
        AssetId::of(&[b"content/other.gltf".as_slice(), b"lod=0;".as_slice()]),
        "another source is another asset"
    );
    assert_ne!(
        id,
        AssetId::of(&[b"lod=0;".as_slice(), b"content/mesh.gltf".as_slice()]),
        "the order of the parts is part of the id"
    );
}

#[test]
fn two_parts_do_not_join_into_one_part() {
    assert_ne!(
        AssetId::of(&[b"ab".as_slice(), b"c".as_slice()]),
        AssetId::of(&[b"a".as_slice(), b"bc".as_slice()]),
        "the length of each part is part of the id"
    );
}

#[test]
fn one_blob_part_gives_the_hash_of_its_bytes() {
    assert_eq!(
        blob_hash_parts(&[b"content/image.png".as_slice()]),
        blob_hash(b"content/image.png"),
        "one part gives the same value as blob_hash over its bytes"
    );
}

#[test]
fn the_order_of_blob_parts_is_part_of_the_hash() {
    assert_ne!(
        blob_hash_parts(&[b"ab".as_slice(), b"c".as_slice()]),
        blob_hash_parts(&[b"c".as_slice(), b"ab".as_slice()]),
        "the order of the parts is part of the hash"
    );
}

#[test]
fn blob_parts_are_length_prefixed() {
    assert_ne!(
        blob_hash_parts(&[b"ab".as_slice(), b"c".as_slice()]),
        blob_hash_parts(&[b"a".as_slice(), b"bc".as_slice()]),
        "the length of each part is part of the hash"
    );
    assert_ne!(
        blob_hash_parts(&[b"ab".as_slice(), b"c".as_slice()]),
        blob_hash(b"abc"),
        "several parts do not give the hash of their concatenation"
    );
}
