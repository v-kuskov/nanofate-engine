// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Ref: what a payload stores to reach a Member of its bundle.

use assets::file::{AssetFile, BundleLayout, CookedAssetData, DecodeError};
use assets::{Asset, AssetId, AssetRef};
use speedy::{Readable, Writable};
use uuid::Uuid;

/// Bytes of the Asset Type Id and of the Asset Id that every ref holds.
const REF_LEN: usize = 32;

/// A texture of the test content, with no Dependent Asset of its own.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
struct Texture {
    level: u32,
}

impl Asset for Texture {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0001);
    const VERSION: u32 = 1;
}

/// A later layout of the texture type, to prove that a load checks the version.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
struct TextureLayout2 {
    level: u32,
}

impl Asset for TextureLayout2 {
    const TYPE: Uuid = Texture::TYPE;
    const VERSION: u32 = 2;
}

/// A mesh of the test content, a Member of another type.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
struct Mesh {
    vertex_count: u32,
}

impl Asset for Mesh {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0002);
    const VERSION: u32 = 7;
}

/// The payload of the test file that holds a ref to a texture.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
struct Material {
    texture: AssetRef<Texture>,
}

impl Asset for Material {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0003);
    const VERSION: u32 = 3;
}

/// The Asset Id that the test names by the text.
fn id(text: &str) -> AssetId {
    AssetId::of(&[text.as_bytes()])
}

/// The part that holds `asset`.
fn data<A: Asset>(asset: &A) -> CookedAssetData {
    CookedAssetData::new(asset).expect("a record of the test content serializes")
}

/// Returns the bytes of the Bundle that holds `parts`.
///
/// The parts of a test hold one Asset Id and one name each, so the layout
/// accepts them.
fn write(data: impl IntoIterator<Item = (AssetId, CookedAssetData)>) -> Vec<u8> {
    BundleLayout::new(data)
        .expect("the parts of a test bundle hold one id and one name each")
        .write()
}

fn texture(level: u32) -> Texture {
    Texture { level }
}

fn material(ref_to: AssetRef<Texture>) -> Material {
    Material { texture: ref_to }
}

#[test]
fn a_ref_round_trips_as_a_type_id_and_an_asset_id() {
    let reference = AssetRef::new::<Texture>(id("texture"));
    let bytes = reference.write_to_vec().unwrap();

    assert_eq!(
        bytes.len(),
        REF_LEN,
        "a ref holds a type id and an asset id, and no variant byte"
    );
    assert_eq!(
        &bytes[..16],
        Texture::TYPE.as_bytes(),
        "the type comes first"
    );
    let read = AssetRef::read_from_buffer_copying_data(&bytes).unwrap();
    assert_eq!(read, reference);
    assert_eq!(
        read.asset_type(),
        Texture::TYPE,
        "a ref that came off the wire keeps the type of the Member that it names"
    );

    let other = AssetRef::new::<Texture>(id("other"))
        .write_to_vec()
        .unwrap();
    assert_eq!(&bytes[..16], &other[..16], "one asset type gives one head");
    assert_ne!(&bytes[16..], &other[16..], "the asset id ends the ref");
}

#[test]
fn a_ref_names_the_asset_id_and_the_type_that_it_reaches() {
    assert_eq!(AssetRef::new::<Texture>(id("texture")).id(), id("texture"));
    assert_eq!(AssetRef::new::<Texture>(id("other")).id(), id("other"));
    assert_eq!(
        AssetRef::new::<Texture>(id("texture")).asset_type(),
        Texture::TYPE
    );
    assert_eq!(
        AssetRef::new::<Mesh>(id("texture")).asset_type(),
        Mesh::TYPE
    );
}

#[test]
fn a_ref_whose_type_differs_from_the_one_asked_for_names_both_types() {
    let written = AssetRef::new::<Texture>(id("texture"))
        .write_to_vec()
        .unwrap();
    let reference: AssetRef<Mesh> = AssetRef::read_from_buffer_copying_data(&written).unwrap();
    let bytes = write([
        (
            id("material"),
            data(&material(AssetRef::new::<Texture>(id("texture")))),
        ),
        (id("texture"), data(&texture(4))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let error = file
        .load(reference)
        .expect_err("the bytes name a texture and the ref is read as a mesh");
    assert!(
        matches!(
            error,
            DecodeError::RefType { expected, found }
                if expected == Mesh::TYPE && found == Texture::TYPE
        ),
        "the error names the type that the ref holds and the type that it was read as, and it is {error}"
    );
    assert!(
        error.to_string().contains(&Texture::TYPE.to_string()),
        "the error names the type that the ref holds, and it is {error}"
    );
    assert!(
        error.to_string().contains(&Mesh::TYPE.to_string()),
        "the error names the type that the ref was read as, and it is {error}"
    );
}

#[test]
fn a_ref_that_names_the_zero_asset_id_decodes() {
    let mut bytes = AssetRef::new::<Texture>(id("texture"))
        .write_to_vec()
        .unwrap();
    bytes[16..].fill(0);

    let reference: AssetRef<Texture> = AssetRef::read_from_buffer_copying_data(&bytes)
        .expect("no asset id is reserved, so the zero value is an id like any other");

    let file_bytes = write([(id("texture"), data(&texture(4)))]);
    let file = AssetFile::open(&file_bytes).unwrap();
    let error = file
        .load(reference)
        .expect_err("the file holds no entry with the zero asset id");
    assert!(
        matches!(error, DecodeError::Id { .. }),
        "a zero id names an asset that the file does not hold, and it is {error}"
    );
}

#[test]
fn a_file_holds_three_entries() {
    let root = material(AssetRef::new::<Texture>(id("texture")));
    let bytes = write([
        (id("material"), data(&root)),
        (id("mesh"), data(&Mesh { vertex_count: 12 })),
        (id("texture"), data(&texture(4))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 3);
    assert_eq!(
        file.load(AssetRef::new::<Material>(id("material")))
            .unwrap(),
        root
    );
    assert_eq!(
        file.load(AssetRef::new::<Texture>(id("texture"))).unwrap(),
        texture(4)
    );
    assert_eq!(
        file.load(AssetRef::new::<Mesh>(id("mesh"))).unwrap(),
        Mesh { vertex_count: 12 }
    );
    assert!(matches!(
        file.load(AssetRef::new::<Texture>(id("mesh"))),
        Err(DecodeError::RefEntry { entry, .. }) if entry == Mesh::TYPE
    ));
}

#[test]
fn a_payload_that_refs_a_member_decodes_with_the_ref_intact() {
    let bytes = write([
        (
            id("material"),
            data(&material(AssetRef::new::<Texture>(id("second")))),
        ),
        (id("second"), data(&texture(9))),
        (id("first"), data(&texture(4))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file
        .load(AssetRef::new::<Material>(id("material")))
        .unwrap();

    assert_eq!(
        main.texture,
        AssetRef::new::<Texture>(id("second")),
        "the ref names the asset id that it reaches and not the position of its entry"
    );
    assert_eq!(
        file.load(main.texture).unwrap(),
        texture(9),
        "the payload of the ref is the Member that it names"
    );
}

#[test]
fn a_ref_that_no_entry_answers_to_gives_an_error() {
    let bytes = write([
        (
            id("material"),
            data(&material(AssetRef::new::<Texture>(id("absent")))),
        ),
        (id("texture"), data(&texture(4))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file
        .load(AssetRef::new::<Material>(id("material")))
        .unwrap();

    let error = file
        .load(main.texture)
        .expect_err("the file holds no entry with the id of the ref");
    assert!(
        matches!(error, DecodeError::Id { id: found } if found == id("absent")),
        "the error names the asset id that the file does not hold, and it is {error}"
    );
}

#[test]
fn a_ref_to_another_asset_type_gives_an_error() {
    let bytes = write([
        (
            id("material"),
            data(&material(AssetRef::new::<Texture>(id("mesh")))),
        ),
        (id("mesh"), data(&Mesh { vertex_count: 12 })),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file
        .load(AssetRef::new::<Material>(id("material")))
        .unwrap();

    let error = file
        .load(main.texture)
        .expect_err("the entry that the ref reaches holds a mesh");
    assert!(
        matches!(
            error,
            DecodeError::RefEntry { reference, entry }
                if reference == Texture::TYPE && entry == Mesh::TYPE
        ),
        "the error names the ref and the entry that disagree, and it is {error}"
    );
    assert!(
        error.to_string().contains(&Mesh::TYPE.to_string()),
        "the error names the type of the entry, and it is {error}"
    );
}

#[test]
fn a_ref_to_another_type_version_gives_an_error() {
    let bytes = write([
        (
            id("material"),
            data(&material(AssetRef::new::<Texture>(id("texture")))),
        ),
        (id("texture"), data(&TextureLayout2 { level: 4 })),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file
        .load(AssetRef::new::<Material>(id("material")))
        .unwrap();

    assert!(matches!(
        file.load(main.texture),
        Err(DecodeError::TypeVersion {
            expected,
            found: 2
        }) if expected == Texture::VERSION
    ));
}
