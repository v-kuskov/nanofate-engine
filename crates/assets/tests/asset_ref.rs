//! The Asset Ref: what a payload stores to reach a Dependent Asset.

use std::sync::Arc;

use assets::file::{AssetFile, DecodeError, Part, write_asset_file};
use assets::{Asset, AssetRef, Resolved};
use speedy::{Readable, Writable};
use uuid::Uuid;
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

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

/// A mesh of the test content, a Subasset of another type.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
struct Mesh {
    vertex_count: u32,
}

impl Asset for Mesh {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0002);
    const VERSION: u32 = 7;
}

/// The Main Asset of the test file: it holds a ref to a texture.
#[derive(Debug, Clone, PartialEq, Eq, Readable, Writable)]
struct Material {
    texture: AssetRef<Texture>,
}

impl Asset for Material {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0003);
    const VERSION: u32 = 3;
}

fn texture(level: u32) -> Texture {
    Texture { level }
}

fn material(ref_to: AssetRef<Texture>) -> Material {
    Material { texture: ref_to }
}

fn vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-tests", "assets").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    builder.build()
}

#[test]
fn a_ref_survives_a_payload_round_trip() {
    let subasset = AssetRef::<Texture>::subasset(2);
    let bytes = subasset.write_to_vec().unwrap();
    assert_eq!(
        AssetRef::<Texture>::read_from_buffer_copying_data(&bytes).unwrap(),
        subasset
    );

    let path = VfsPath::new("/textures/wood.asset").unwrap();
    let main_asset = AssetRef::<Texture>::main_asset(path);
    let bytes = main_asset.write_to_vec().unwrap();
    assert_eq!(
        AssetRef::<Texture>::read_from_buffer_copying_data(&bytes).unwrap(),
        main_asset
    );
}

#[test]
fn a_ref_read_as_another_asset_type_names_the_type_of_the_ref() {
    let local = AssetRef::<Texture>::subasset(1).write_to_vec().unwrap();
    assert_ne!(local, AssetRef::<Mesh>::subasset(1).write_to_vec().unwrap());

    let path = VfsPath::new("/textures/wood.asset").unwrap();
    let file = AssetRef::<Texture>::main_asset(path.clone())
        .write_to_vec()
        .unwrap();
    assert_ne!(
        file,
        AssetRef::<Mesh>::main_asset(path).write_to_vec().unwrap()
    );

    let bytes = write_asset_file(&[]);
    let empty = AssetFile::open(&bytes).unwrap();
    let read = AssetRef::<Mesh>::read_from_buffer_copying_data(&file).unwrap();
    let error = read.resolve(&empty).unwrap_err();
    assert!(
        matches!(error, DecodeError::RefType { found } if found == Texture::TYPE),
        "the ref names the type that it was built with, and the error is {error}"
    );
}

#[test]
#[should_panic(expected = "a subasset index is above the main asset")]
fn a_subasset_ref_never_names_the_main_asset() {
    let _ = AssetRef::<Texture>::subasset(0);
}

#[test]
fn a_ref_that_names_the_main_asset_as_a_subasset_does_not_decode() {
    let mut bytes = AssetRef::<Texture>::subasset(1).write_to_vec().unwrap();
    let index = bytes.len() - 4;
    bytes[index..].copy_from_slice(&0u32.to_le_bytes());

    let error = AssetRef::<Texture>::read_from_buffer_copying_data(&bytes).unwrap_err();
    assert!(
        error.to_string().contains("main asset as a subasset"),
        "the ref rejected index 0, and the error is {error}"
    );
}

#[test]
fn a_local_ref_names_the_entry_that_it_reaches() {
    assert_eq!(AssetRef::<Texture>::subasset(1).local_index(), Some(1));
    assert_eq!(AssetRef::<Texture>::subasset(4).local_index(), Some(4));
}

#[test]
fn a_ref_to_another_file_names_no_local_entry() {
    let path = VfsPath::new("/textures/wood.asset").unwrap();
    assert_eq!(AssetRef::<Texture>::main_asset(path).local_index(), None);
}

#[test]
fn a_ref_with_a_path_the_rules_reject_does_not_decode() {
    let path = VfsPath::new("/textures/wood.asset").unwrap();
    let mut bytes = AssetRef::<Texture>::main_asset(path)
        .write_to_vec()
        .unwrap();
    bytes.make_ascii_uppercase();

    let error = AssetRef::<Texture>::read_from_buffer_copying_data(&bytes).unwrap_err();
    assert!(
        error.to_string().contains("invalid byte"),
        "the path rules rejected the path, and the error is {error}"
    );
}

#[test]
fn a_file_holds_a_main_asset_and_two_subassets() {
    let main = material(AssetRef::subasset(1));
    let bytes = write_asset_file(&[
        Part::new(&main),
        Part::new(&texture(4)),
        Part::new(&Mesh { vertex_count: 12 }),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 3);
    assert_eq!(file.decode::<Material>(0).unwrap(), main);
    assert_eq!(file.decode::<Texture>(1).unwrap(), texture(4));
    assert_eq!(file.decode::<Mesh>(2).unwrap(), Mesh { vertex_count: 12 });
    assert!(matches!(
        file.decode::<Texture>(2),
        Err(DecodeError::Type { found }) if found == Mesh::TYPE
    ));
}

#[test]
fn a_payload_that_refs_a_subasset_decodes_with_the_ref_intact() {
    let bytes = write_asset_file(&[
        Part::new(&material(AssetRef::subasset(2))),
        Part::new(&texture(4)),
        Part::new(&texture(9)),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file.decode(0).unwrap();

    assert_eq!(main.texture, AssetRef::subasset(2));
    assert_eq!(
        main.texture.resolve(&file).unwrap(),
        Resolved::Subasset(texture(9))
    );
}

#[test]
fn a_ref_past_the_table_gives_an_error() {
    let bytes = write_asset_file(&[
        Part::new(&material(AssetRef::subasset(2))),
        Part::new(&texture(4)),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file.decode(0).unwrap();

    assert!(matches!(
        main.texture.resolve(&file),
        Err(DecodeError::Index { index: 2 })
    ));
}

#[test]
fn a_ref_to_another_asset_type_gives_an_error() {
    let bytes = write_asset_file(&[
        Part::new(&material(AssetRef::subasset(1))),
        Part::new(&Mesh { vertex_count: 12 }),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file.decode(0).unwrap();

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
        Part::new(&material(AssetRef::subasset(1))),
        Part::new(&TextureLayout2 { level: 4 }),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let main: Material = file.decode(0).unwrap();

    assert!(matches!(
        main.texture.resolve(&file),
        Err(DecodeError::TypeVersion { found: 2 })
    ));
}

#[test]
fn a_ref_to_another_file_reaches_the_main_asset_of_that_file() {
    let vfs = vfs();
    let texture_path = VfsPath::new("/textures/wood.asset").unwrap();
    let texture_file = write_asset_file(&[Part::new(&texture(4))]);
    vfs.save(&texture_path, &texture_file).unwrap();

    let main_file = write_asset_file(&[Part::new(&material(AssetRef::main_asset(
        texture_path.clone(),
    )))]);
    let file = AssetFile::open(&main_file).unwrap();
    let main: Material = file.decode(0).unwrap();

    let Resolved::File(path) = main.texture.resolve(&file).unwrap() else {
        panic!("a ref to another file names the file to open");
    };
    assert_eq!(path, texture_path);

    let bytes = vfs.load(&path).unwrap();
    let dependent = AssetFile::open(&bytes).unwrap();
    assert_eq!(dependent.decode::<Texture>(0).unwrap(), texture(4));
}

#[test]
fn a_ref_to_a_file_that_does_not_exist_names_the_file_to_open() {
    let vfs = vfs();
    let missing = VfsPath::new("/textures/stone.asset").unwrap();

    let main_file =
        write_asset_file(&[Part::new(&material(AssetRef::main_asset(missing.clone())))]);
    let file = AssetFile::open(&main_file).unwrap();
    let main: Material = file.decode(0).unwrap();

    let Resolved::File(path) = main.texture.resolve(&file).unwrap() else {
        panic!("a ref to another file names the file to open");
    };
    assert_eq!(path, missing);
    assert_eq!(
        vfs.load(&path).unwrap_err().kind(),
        std::io::ErrorKind::NotFound
    );
}
