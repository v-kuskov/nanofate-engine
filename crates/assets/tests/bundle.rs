// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle that a caller holds: one call opens it through the VFS, and the
//! value answers by name, by Asset Ref and with the member list.

use std::sync::Arc;

use assets::file::{BundleLayout, Part};
use assets::{Asset, AssetId, AssetRef, Bundle, BundleError, BundleMember};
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
fn save(vfs: &Vfs, parts: impl IntoIterator<Item = (AssetId, Part)>) {
    let bytes = BundleLayout::new(parts)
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
fn part<A: Asset>(asset: &A) -> Part {
    Part::new(asset).expect("a record of the test content serializes")
}

/// The part that holds `asset` under `name`.
fn named_part<A: Asset>(name: &str, asset: &A) -> Part {
    Part::named(name, asset).expect("a record of the test content serializes")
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
            (id("root"), named_part("hero", &root)),
            (id("member"), part(&member)),
        ],
    );

    let bundle = Bundle::open(&vfs, &path(BUNDLE)).expect("the VFS holds the Bundle");

    let reference = bundle
        .get("hero")
        .expect("the name table reaches the member of that name");
    assert_eq!(reference.id(), id("root"), "the ref names the member");
    assert_eq!(
        reference.asset_type(),
        Hero::TYPE,
        "the ref carries the type that the payload table records"
    );
    assert_eq!(
        bundle.load::<Hero>(reference).expect("the payload decodes"),
        root,
        "the ref that the name gives back reaches the payload of that name"
    );
    assert_eq!(
        bundle
            .load::<Hero>(AssetRef::new::<Hero>(id("member")))
            .expect("the payload decodes"),
        member,
        "an entry that no name reaches stays reachable by its asset id"
    );

    let members: Vec<BundleMember> = bundle.members();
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
    save(&vfs, [(id("root"), named_part("hero", &root))]);

    let bundle = Bundle::open(&vfs, &path(BUNDLE)).expect("the VFS holds the Bundle");

    let reference = bundle
        .get("hero")
        .expect("the name table reaches the member of that name");
    assert_eq!(
        bundle.load::<Hero>(reference).expect("the payload decodes"),
        root,
        "the ref that the name gives back reaches the payload of that name"
    );
    assert!(
        bundle.get("absent").is_none(),
        "a name that no member answers is a name that the bundle does not hold"
    );
}

/// A read of a member as another type fails, and the failure names the type that
/// the member holds and the type that the read asked for.
#[test]
fn a_read_as_the_wrong_type_names_both_types() {
    let vfs = vfs();
    save(&vfs, [(id("root"), named_part("hero", &hero(0x01)))]);
    let bundle = Bundle::open(&vfs, &path(BUNDLE)).expect("the VFS holds the Bundle");
    let reference = bundle
        .get("hero")
        .expect("the name table reaches the member of that name");

    let error = bundle
        .load::<Portrait>(reference)
        .expect_err("the member holds a Hero, so it does not read as a Portrait");

    let message = error.to_string();
    assert!(
        message.contains(&Hero::TYPE.to_string()),
        "the failure names the type that the member holds: {message}"
    );
    assert!(
        message.contains(&Portrait::TYPE.to_string()),
        "the failure names the type that the read asked for: {message}"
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

/// Bytes that the writer does not produce are not a Bundle, so they do not open.
#[test]
fn bytes_that_are_not_a_bundle_do_not_open() {
    let vfs = vfs();
    vfs.save(&path(BUNDLE), b"not a Bundle")
        .expect("the memory source accepts the bytes");

    let error = Bundle::open(&vfs, &path(BUNDLE)).expect_err("the bytes are not a Bundle");

    assert!(matches!(&error, BundleError::Open(_)), "{error:?}");
}
