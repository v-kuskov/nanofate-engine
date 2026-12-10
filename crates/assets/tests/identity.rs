//! The identity of a request: one value per request, fixed by this crate.

use assets::RequestIdentity;

/// The canonical parts of the request that the test names.
fn parts() -> Vec<&'static [u8]> {
    vec![b"content/mesh.gltf".as_slice(), b"lod=0;".as_slice()]
}

#[test]
fn the_identity_of_a_request_is_fixed_by_this_crate() {
    assert_eq!(
        RequestIdentity::of(&parts()).to_string(),
        "48ee5802df92cd5f",
        "the value is FNV-1a over the length of each part and its bytes, and a toolchain upgrade cannot change it"
    );
}

#[test]
fn one_request_gives_one_identity() {
    assert_eq!(RequestIdentity::of(&parts()), RequestIdentity::of(&parts()));
}

#[test]
fn requests_that_differ_give_different_identities() {
    let identity = RequestIdentity::of(&parts());

    assert_ne!(
        identity,
        RequestIdentity::of(&[b"content/mesh.gltf".as_slice(), b"lod=1;".as_slice()]),
        "another set of settings is another request"
    );
    assert_ne!(
        identity,
        RequestIdentity::of(&[b"content/other.gltf".as_slice(), b"lod=0;".as_slice()]),
        "another source is another request"
    );
    assert_ne!(
        identity,
        RequestIdentity::of(&[b"lod=0;".as_slice(), b"content/mesh.gltf".as_slice()]),
        "the order of the parts is part of the request"
    );
}

#[test]
fn two_parts_do_not_join_into_one_part() {
    assert_ne!(
        RequestIdentity::of(&[b"ab".as_slice(), b"c".as_slice()]),
        RequestIdentity::of(&[b"a".as_slice(), b"bc".as_slice()]),
        "the length of each part is part of the request"
    );
}
