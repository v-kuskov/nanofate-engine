//! The Asset Ref: what a payload stores to reach a Member of its bundle.

use assets::file::{AssetFile, DecodeError, Part, write_asset_file};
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

/// A later layout of the texture type, to prove that a ref checks the version.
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

fn texture(level: u32) -> Texture {
    Texture { level }
}

fn material(ref_to: AssetRef<Texture>) -> Material {
    Material { texture: ref_to }
}

#[test]
fn a_ref_round_trips_as_a_type_id_and_an_asset_id() {
    let reference = AssetRef::<Texture>::new(id("texture"));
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
    assert_eq!(
        AssetRef::<Texture>::read_from_buffer_copying_data(&bytes).unwrap(),
        reference
    );

    let other = AssetRef::<Texture>::new(id("other"))
        .write_to_vec()
        .unwrap();
    assert_eq!(&bytes[..16], &other[..16], "one asset type gives one head");
    assert_ne!(&bytes[16..], &other[16..], "the asset id ends the ref");
}

#[test]
fn a_ref_names_the_asset_id_that_it_reaches() {
    assert_eq!(AssetRef::<Texture>::new(id("texture")).id(), id("texture"));
    assert_eq!(AssetRef::<Texture>::new(id("other")).id(), id("other"));
}

#[test]
fn a_ref_read_as_another_asset_type_names_both_types() {
    let written = AssetRef::<Texture>::new(id("texture"))
        .write_to_vec()
        .unwrap();
    let read = AssetRef::<Mesh>::read_from_buffer_copying_data(&written).unwrap();

    let bytes = write_asset_file(&[(
        id("material"),
        Part::new(&material(AssetRef::new(id("texture")))),
    )]);
    let file = AssetFile::open(&bytes).unwrap();

    let error = read.resolve(&file).unwrap_err();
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
    let mut bytes = AssetRef::<Texture>::new(id("texture"))
        .write_to_vec()
        .unwrap();
    bytes[16..].fill(0);

    let reference = AssetRef::<Texture>::read_from_buffer_copying_data(&bytes)
        .expect("no asset id is reserved, so the zero value is an id like any other");

    let file_bytes = write_asset_file(&[(id("texture"), Part::new(&texture(4)))]);
    let file = AssetFile::open(&file_bytes).unwrap();
    let error = reference.resolve(&file).unwrap_err();
    assert!(
        matches!(error, DecodeError::Id { .. }),
        "a zero id names an asset that the file does not hold, and it is {error}"
    );
}

#[test]
fn a_file_holds_three_entries() {
    let root = material(AssetRef::new(id("texture")));
    let bytes = write_asset_file(&[
        (id("material"), Part::new(&root)),
        (id("mesh"), Part::new(&Mesh { vertex_count: 12 })),
        (id("texture"), Part::new(&texture(4))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 3);
    assert_eq!(file.decode_id::<Material>(id("material")).unwrap(), root);
    assert_eq!(
        file.decode_id::<Texture>(id("texture")).unwrap(),
        texture(4)
    );
    assert_eq!(
        file.decode_id::<Mesh>(id("mesh")).unwrap(),
        Mesh { vertex_count: 12 }
    );
    assert!(matches!(
        file.decode_id::<Texture>(id("mesh")),
        Err(DecodeError::Type { found }) if found == Mesh::TYPE
    ));
}

#[test]
fn a_payload_that_refs_a_member_decodes_with_the_ref_intact() {
    let bytes = write_asset_file(&[
        (
            id("material"),
            Part::new(&material(AssetRef::new(id("second")))),
        ),
        (id("second"), Part::new(&texture(9))),
        (id("first"), Part::new(&texture(4))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file.decode_id(id("material")).unwrap();

    assert_eq!(
        main.texture,
        AssetRef::new(id("second")),
        "the ref names the asset id that it reaches and not the position of its entry"
    );
    assert_eq!(main.texture.resolve(&file).unwrap(), texture(9));
}

#[test]
fn a_ref_that_no_entry_answers_to_gives_an_error() {
    let bytes = write_asset_file(&[
        (
            id("material"),
            Part::new(&material(AssetRef::new(id("absent")))),
        ),
        (id("texture"), Part::new(&texture(4))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file.decode_id(id("material")).unwrap();

    let error = main.texture.resolve(&file).unwrap_err();
    assert!(
        matches!(error, DecodeError::Id { id: found } if found == id("absent")),
        "the error names the asset id that the file does not hold, and it is {error}"
    );
}

#[test]
fn a_ref_to_another_asset_type_gives_an_error() {
    let bytes = write_asset_file(&[
        (
            id("material"),
            Part::new(&material(AssetRef::new(id("mesh")))),
        ),
        (id("mesh"), Part::new(&Mesh { vertex_count: 12 })),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file.decode_id(id("material")).unwrap();

    let error = main.texture.resolve(&file).unwrap_err();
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
    let bytes = write_asset_file(&[
        (
            id("material"),
            Part::new(&material(AssetRef::new(id("texture")))),
        ),
        (id("texture"), Part::new(&TextureLayout2 { level: 4 })),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file.decode_id(id("material")).unwrap();

    assert!(matches!(
        main.texture.resolve(&file),
        Err(DecodeError::TypeVersion { found: 2 })
    ));
}
