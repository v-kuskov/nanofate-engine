// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle that a caller holds: one call opens it through the VFS, and the
//! value answers by name, by Asset Ref and with the member list.

use std::sync::Arc;

use assets::debug::{DebugBundleLayout, INDEX_FILE, MAGIC};
use assets::file::{BundleLayout, CookedAssetData, DecodeError};
use assets::{Asset, AssetId, AssetRef, Bundle, BundleError};
use speedy::{Readable, Writable};
use uuid::Uuid;
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

/// The path of the Bundle that a test writes.
const BUNDLE: &str = "/assets/hero.asset";

/// A record of the test content, which the Bundle stores as it stands.
#[derive(Debug, PartialEq, Eq, Readable, Writable)]
struct Hero {
    bytecode: Vec<u8>,
}

impl Asset for Hero {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0020);
    const VERSION: u32 = 1;
}

/// A second record, so a read of the wrong type reaches another Asset Type Id.
#[derive(Debug, PartialEq, Eq, Readable, Writable)]
struct Portrait {
    bytecode: Vec<u8>,
}

impl Asset for Portrait {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0021);
    const VERSION: u32 = 1;
}

/// A VFS with one writable memory source at the root, so a test writes the
/// Bundle that the reader opens.
fn vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-tests", "assets").expect("the VFS builds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the root holds"),
        sources: vec![source],
    });
    builder.build()
}

fn path(text: &str) -> VfsPath {
    VfsPath::new(text).expect("the path holds")
}

/// Writes the Bundle that holds `parts` at `BUNDLE`.
fn save(vfs: &Vfs, data: impl IntoIterator<Item = (AssetId, CookedAssetData)>) {
    let bytes = BundleLayout::new(data)
        .expect("the parts of a test bundle hold one id and one name each")
        .write();
    vfs.save(&path(BUNDLE), &bytes)
        .expect("the memory source accepts the Bundle");
}

/// The Asset Id that the test names by the text.
fn id(text: &str) -> AssetId {
    AssetId::of(&[text.as_bytes()])
}

/// The part that holds `asset`.
fn data<A: Asset>(asset: &A) -> CookedAssetData {
    CookedAssetData::new(asset).expect("a record of the test content serializes")
}

/// The part that holds `asset` under `name`.
fn named_data<A: Asset>(name: &str, asset: &A) -> CookedAssetData {
    CookedAssetData::named(name, asset).expect("a record of the test content serializes")
}

/// The parts of the Bundle and of the Debug Bundle that a test opens, which hold
/// one named Member and one Member that no name reaches.
fn entries() -> Vec<(AssetId, CookedAssetData)> {
    vec![
        (id("root"), named_data("hero", &hero(0x01))),
        (id("member"), data(&hero(0x02))),
    ]
}

/// The directory of the Debug Bundle that lies beside `BUNDLE`.
const DEBUG: &str = "/assets/hero";

/// Writes the files of the Debug Bundle that holds `parts` beside `BUNDLE`.
fn save_debug(vfs: &Vfs, data: impl IntoIterator<Item = (AssetId, CookedAssetData)>) {
    let layout = DebugBundleLayout::new(data)
        .expect("the parts of a test bundle hold one id and one name each");
    for (name, bytes) in layout.files() {
        vfs.save(&path(&format!("{DEBUG}/{name}")), &bytes)
            .expect("the memory source accepts the Debug Bundle");
    }
}

/// The bytes of a Debug Mode Asset whose header names `asset_type` and
/// `version`, and that holds `payload`.
fn debug_asset(asset_type: Uuid, version: u32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&MAGIC);
    bytes.extend_from_slice(asset_type.as_bytes());
    bytes.extend_from_slice(&version.to_le_bytes());
    bytes.extend_from_slice(payload);
    bytes
}

/// Writes a Debug Bundle whose one Member is named `hero` and holds the header
/// that the test forges.
fn save_forged_debug(vfs: &Vfs, asset_type: Uuid, version: u32) {
    let payload = hero(0x01).write_to_vec().expect("the payload serializes");
    vfs.save(
        &path(&format!("{DEBUG}/{}", id("root"))),
        &debug_asset(asset_type, version, &payload),
    )
    .expect("the memory source accepts the Debug Mode Asset");
    vfs.save(
        &path(&format!("{DEBUG}/{INDEX_FILE}")),
        format!("\"hero\" = \"{}\"\n", id("root")).as_bytes(),
    )
    .expect("the memory source accepts the Name Index");
}

fn hero(byte: u8) -> Hero {
    Hero {
        bytecode: vec![byte, 0x03, 0x07, 0x00],
    }
}

/// One call opens the Bundle that the VFS holds, and the value answers by name,
/// by Asset Ref and with the member list.
#[test]
fn one_call_opens_a_bundle_and_answers_by_name_by_ref_and_with_the_member_list() {
    let root = hero(0x01);
    let member = hero(0x02);
    let vfs = vfs();
    save(
        &vfs,
        [
            (id("root"), named_data("hero", &root)),
            (id("member"), data(&member)),
        ],
    );

    let bundle = Bundle::open(&vfs, &path(BUNDLE)).expect("the VFS holds the Bundle");

    let reference = bundle
        .get::<Hero>("hero")
        .expect("the name table reaches the member of that name");
    assert_eq!(reference.id(), id("root"), "the ref names the member");
    assert_eq!(
        reference.asset_type(),
        Hero::TYPE,
        "the ref carries the type that the payload table records"
    );
    assert_eq!(
        bundle.load(reference).expect("the payload decodes"),
        root,
        "the ref that the name gives back reaches the payload of that name"
    );
    assert_eq!(
        bundle
            .load(AssetRef::new::<Hero>(id("member")))
            .expect("the payload decodes"),
        member,
        "an entry that no name reaches stays reachable by its asset id"
    );

    let members = bundle.members();
    assert_eq!(members.len(), 2, "the value reports every member");
    let named = members
        .iter()
        .find(|member| member.name().is_some())
        .expect("the bundle holds the member that its name reaches");
    assert_eq!(named.name(), Some("hero"));
    assert_eq!(named.id(), id("root"));
    assert_eq!(named.asset_type(), Hero::TYPE);
    assert_eq!(named.version(), Hero::VERSION);
    let unnamed = members
        .iter()
        .find(|member| member.name().is_none())
        .expect("the bundle holds the member that no name reaches");
    assert_eq!(unnamed.id(), id("member"));
}

/// The Asset Ref of a name reaches the payload that the name holds, and a name
/// that the Bundle does not hold reaches nothing.
#[test]
fn the_asset_ref_of_a_name_reaches_the_payload_that_the_name_holds() {
    let root = hero(0x01);
    let vfs = vfs();
    save(&vfs, [(id("root"), named_data("hero", &root))]);

    let bundle = Bundle::open(&vfs, &path(BUNDLE)).expect("the VFS holds the Bundle");

    let reference = bundle
        .get::<Hero>("hero")
        .expect("the name table reaches the member of that name");
    assert_eq!(
        bundle.load(reference).expect("the payload decodes"),
        root,
        "the ref that the name gives back reaches the payload of that name"
    );
    assert!(
        bundle.get::<Hero>("absent").is_none(),
        "a name that no member answers is a name that the bundle does not hold"
    );
}

/// A name that reaches a member of another type answers no ref of the type
/// that the caller asks for.
#[test]
fn a_name_that_reaches_another_type_answers_no_ref() {
    let vfs = vfs();
    save(&vfs, [(id("root"), named_data("hero", &hero(0x01)))]);
    let bundle = Bundle::open(&vfs, &path(BUNDLE)).expect("the VFS holds the Bundle");

    assert!(
        bundle.get::<Portrait>("hero").is_none(),
        "the member holds a Hero, so the name reaches no Portrait"
    );
}

/// A path that the VFS gives no bytes for is a Bundle that does not open.
#[test]
fn a_bundle_that_the_vfs_does_not_hold_does_not_open() {
    let vfs = vfs();

    let error = Bundle::open(&vfs, &path(BUNDLE)).expect_err("the VFS holds no file at the path");

    assert!(
        matches!(&error, BundleError::Read { path: failed, .. } if failed == &path(BUNDLE)),
        "{error:?}"
    );
    assert!(error.to_string().contains(BUNDLE), "{error}");
}

/// The reader answers a Debug Bundle and a Bundle of the same config through one
/// call, with the same names, the same Asset Ids and equal payloads.
#[test]
fn a_debug_bundle_and_a_bundle_answer_the_same_names_ids_and_payloads() {
    let bundle_vfs = vfs();
    save(&bundle_vfs, entries());
    let debug_vfs = vfs();
    save_debug(&debug_vfs, entries());

    let bundle = Bundle::open(&bundle_vfs, &path(BUNDLE)).expect("the VFS holds the Bundle");
    let debug = Bundle::open(&debug_vfs, &path(DEBUG)).expect("the VFS holds the Debug Bundle");

    assert_eq!(
        debug.get::<Hero>("hero"),
        bundle.get::<Hero>("hero"),
        "a name reaches the same Asset Ref in both forms"
    );
    assert_eq!(
        debug.members(),
        bundle.members(),
        "both forms report the same Members, with the same names and Asset Ids"
    );

    let named = debug
        .get::<Hero>("hero")
        .expect("the Name Index reaches the member of that name");
    assert_eq!(
        debug.load(named).expect("the payload decodes"),
        bundle
            .load(named)
            .expect("the payload of the Bundle decodes"),
        "one name reaches an equal payload in both forms"
    );
    let unnamed = AssetRef::new::<Hero>(id("member"));
    assert_eq!(
        debug.load(unnamed).expect("the payload decodes"),
        bundle
            .load(unnamed)
            .expect("the payload of the Bundle decodes"),
        "a Member that no name reaches answers to its Asset Id in both forms"
    );
}

/// A caller names the artifact that it reads: the location of a Bundle serves
/// the Debug Bundle that lies there, and the path of a Bundle file serves that
/// file.
#[test]
fn a_location_serves_the_debug_bundle_that_lies_there_and_a_file_path_serves_the_file() {
    let vfs = vfs();
    let shipped = hero(0x01);
    save(&vfs, [(id("root"), named_data("hero", &shipped))]);
    let debug = hero(0x02);
    save_debug(&vfs, [(id("root"), named_data("hero", &debug))]);

    let location = Bundle::open(&vfs, &path(DEBUG)).expect("the VFS holds the Debug Bundle");
    let reference = location
        .get::<Hero>("hero")
        .expect("the Name Index reaches the member of that name");
    assert_eq!(
        location.load(reference).expect("the payload decodes"),
        debug,
        "a location serves the Debug Bundle that lies there"
    );

    let file = Bundle::open(&vfs, &path(BUNDLE)).expect("the VFS holds the Bundle file");
    let reference = file
        .get::<Hero>("hero")
        .expect("the name table reaches the member of that name");
    assert_eq!(
        file.load(reference).expect("the payload decodes"),
        shipped,
        "the path of a Bundle file serves that file and not the Debug Bundle beside it"
    );
}

/// A location that holds no Debug Bundle serves the Bundle file beside it.
#[test]
fn a_location_that_holds_no_debug_bundle_serves_the_bundle_file_beside_it() {
    let root = hero(0x01);
    let vfs = vfs();
    save(&vfs, [(id("root"), named_data("hero", &root))]);

    let bundle = Bundle::open(&vfs, &path(DEBUG)).expect("the VFS holds the Bundle file");

    let reference = bundle
        .get::<Hero>("hero")
        .expect("the name table reaches the member of that name");
    assert_eq!(
        bundle.load(reference).expect("the payload decodes"),
        root,
        "a location with no Debug Bundle serves the file beside it"
    );
}

/// A Debug Mode Asset whose header names another type than the one that the read
/// asks for fails, and the failure names both types.
#[test]
fn a_debug_mode_asset_of_another_type_fails_and_names_both_types() {
    let vfs = vfs();
    save_forged_debug(&vfs, Portrait::TYPE, Hero::VERSION);
    let bundle = Bundle::open(&vfs, &path(DEBUG)).expect("the VFS holds the Debug Bundle");

    let error = bundle
        .load(AssetRef::new::<Hero>(id("root")))
        .expect_err("the header names a Portrait, so the Member does not read as a Hero");

    let message = error.to_string();
    assert!(
        message.contains(&Portrait::TYPE.to_string()),
        "the failure names the type that the header names: {message}"
    );
    assert!(
        message.contains(&Hero::TYPE.to_string()),
        "the failure names the type that the read asked for: {message}"
    );
}

/// A Debug Mode Asset whose header names another version than the one that the
/// read asks for fails, and the failure names both versions.
#[test]
fn a_debug_mode_asset_of_another_version_fails_and_names_both_versions() {
    let vfs = vfs();
    save_forged_debug(&vfs, Hero::TYPE, Hero::VERSION + 1);
    let bundle = Bundle::open(&vfs, &path(DEBUG)).expect("the VFS holds the Debug Bundle");

    let error = bundle
        .load(AssetRef::new::<Hero>(id("root")))
        .expect_err("the header names another version, so the Member does not read as a Hero");

    let message = error.to_string();
    assert!(
        message.contains(&(Hero::VERSION + 1).to_string()),
        "the failure names the version that the header names: {message}"
    );
    assert!(
        message.contains(&Hero::VERSION.to_string()),
        "the failure names the version that the read asked for: {message}"
    );
}

/// A file of a Debug Bundle that is not a Debug Mode Asset does not open, so the
/// two forms refuse each other at the first byte.
#[test]
fn a_debug_bundle_that_holds_a_bundle_file_does_not_open() {
    let vfs = vfs();
    let bytes = BundleLayout::new([(id("root"), named_data("hero", &hero(0x01)))])
        .expect("the parts of a test bundle hold one id and one name each")
        .write();
    vfs.save(&path(&format!("{DEBUG}/{}", id("root"))), &bytes)
        .expect("the memory source accepts the bytes");
    vfs.save(
        &path(&format!("{DEBUG}/{INDEX_FILE}")),
        format!("\"hero\" = \"{}\"\n", id("root")).as_bytes(),
    )
    .expect("the memory source accepts the Name Index");

    let error =
        Bundle::open(&vfs, &path(DEBUG)).expect_err("a Bundle file is not a Debug Mode Asset");

    assert!(matches!(&error, BundleError::Asset { .. }), "{error:?}");
    assert!(
        error
            .to_string()
            .contains(&format!("{DEBUG}/{}", id("root"))),
        "the failure names the file: {error}"
    );
}

/// A Debug Bundle whose Name Index gives a name no Asset Id does not open.
#[test]
fn a_debug_bundle_whose_name_index_names_no_asset_id_does_not_open() {
    let vfs = vfs();
    save_debug(&vfs, [(id("root"), named_data("hero", &hero(0x01)))]);
    vfs.save(
        &path(&format!("{DEBUG}/{INDEX_FILE}")),
        b"\"hero\" = \"not an asset id\"\n",
    )
    .expect("the memory source accepts the Name Index");

    let error =
        Bundle::open(&vfs, &path(DEBUG)).expect_err("the Name Index gives a name no Asset Id");

    assert!(matches!(&error, BundleError::IndexId { .. }), "{error:?}");
    assert!(error.to_string().contains(INDEX_FILE), "{error}");
}

/// A Debug Bundle holds no payload bytes after open: a query reads the one
/// Debug Mode Asset that it needs, so a change to that file reaches the next
/// query while the roster keeps what open prepared.
#[test]
fn a_debug_bundle_reads_the_debug_mode_asset_that_a_query_needs() {
    let vfs = vfs();
    save_debug(&vfs, [(id("root"), named_data("hero", &hero(0x01)))]);
    let bundle = Bundle::open(&vfs, &path(DEBUG)).expect("the VFS holds the Debug Bundle");
    let reference = bundle
        .get::<Hero>("hero")
        .expect("the Name Index reaches the member of that name");
    let before = bundle
        .payload_hash(id("root"))
        .expect("the Debug Mode Asset hashes");
    let size = bundle.members()[0].storage().stored_size();

    let replacement = Hero {
        bytecode: vec![0x02; 8],
    };
    let payload = replacement.write_to_vec().expect("the payload serializes");
    vfs.save(
        &path(&format!("{DEBUG}/{}", id("root"))),
        &debug_asset(Hero::TYPE, Hero::VERSION, &payload),
    )
    .expect("the memory source accepts the Debug Mode Asset");

    assert_eq!(
        bundle.load(reference).expect("the payload decodes"),
        replacement,
        "the query reads the Debug Mode Asset that lies there now"
    );
    assert_ne!(
        bundle
            .payload_hash(id("root"))
            .expect("the Debug Mode Asset hashes"),
        before,
        "the hash reads the Debug Mode Asset that lies there now"
    );
    assert_eq!(
        bundle.members()[0].storage().stored_size(),
        size,
        "the roster keeps the size that open prepared"
    );
}

/// A Debug Bundle checks the header of the Debug Mode Asset that it reads
/// against the type and the version that open prepared.
#[test]
fn a_debug_mode_asset_whose_header_changed_after_open_does_not_read() {
    let vfs = vfs();
    save_debug(&vfs, [(id("root"), named_data("hero", &hero(0x01)))]);
    let bundle = Bundle::open(&vfs, &path(DEBUG)).expect("the VFS holds the Debug Bundle");
    let payload = hero(0x01).write_to_vec().expect("the payload serializes");
    vfs.save(
        &path(&format!("{DEBUG}/{}", id("root"))),
        &debug_asset(Portrait::TYPE, Hero::VERSION, &payload),
    )
    .expect("the memory source accepts the Debug Mode Asset");

    let error = bundle
        .load(AssetRef::new::<Hero>(id("root")))
        .expect_err("the header names a Portrait, so the Member does not read as a Hero");

    assert!(matches!(error, DecodeError::RefEntry { .. }), "{error:?}");
}

/// A Bundle file answers every query from the bytes and the tables that open
/// prepared, so a change to the file after open reaches no query.
#[test]
fn a_bundle_answers_every_query_from_the_state_that_open_prepared() {
    let vfs = vfs();
    save(&vfs, [(id("root"), named_data("hero", &hero(0x01)))]);
    let bundle = Bundle::open(&vfs, &path(BUNDLE)).expect("the VFS holds the Bundle");
    let reference = bundle
        .get::<Hero>("hero")
        .expect("the name table reaches the member of that name");
    let before = bundle
        .payload_hash(id("root"))
        .expect("the Bundle holds the payload");

    save(&vfs, [(id("root"), named_data("hero", &hero(0x02)))]);

    assert_eq!(
        bundle.load(reference).expect("the payload decodes"),
        hero(0x01),
        "the value reads the payload out of the bytes that it opened with"
    );
    assert_eq!(
        bundle
            .payload_hash(id("root"))
            .expect("the Bundle holds the payload"),
        before,
        "the hash reads the payload out of the bytes that it opened with"
    );
    assert_eq!(
        bundle.get::<Hero>("hero"),
        Some(reference),
        "the name table answers from the state that open prepared"
    );
}

/// Bytes that the writer does not produce are not a Bundle, so they do not open.
#[test]
fn bytes_that_are_not_a_bundle_do_not_open() {
    let vfs = vfs();
    vfs.save(&path(BUNDLE), b"not a Bundle")
        .expect("the memory source accepts the bytes");

    let error = Bundle::open(&vfs, &path(BUNDLE)).expect_err("the bytes are not a Bundle");

    assert!(matches!(&error, BundleError::Open(_)), "{error:?}");
}
