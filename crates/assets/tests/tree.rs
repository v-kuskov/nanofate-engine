// SPDX-License-Identifier: GPL-3.0-or-later

//! The Member Tree of a Bundle: the Asset Refs that the payloads of its Members
//! hold, each with the slot that reached it.

use std::sync::Arc;

use assets::file::{BundleLayout, CookedAssetData};
use assets::{
    Asset, AssetId, AssetRef, Bundle, BundleMember, ImageAsset, MaterialAsset, MemberTree,
    ModelAsset, ModelCollectionAsset, ModelCollectionEntry,
};
use speedy::{Readable, Writable};
use uuid::Uuid;
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

/// The path of the Bundle that a test writes.
const BUNDLE: &str = "/assets/hero.asset";

/// An asset that holds no Asset Ref, so it adds no edge to the tree.
#[derive(Debug, Readable, Writable)]
struct Note {
    text: Vec<u8>,
}

impl Asset for Note {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0030);
    const VERSION: u32 = 1;
}

/// A VFS with one writable memory source at the root, so a test writes the
/// Bundle that the tree reads.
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
fn save(vfs: &Vfs, parts: Vec<(AssetId, CookedAssetData)>) {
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
fn data<A: Asset>(asset: &A) -> CookedAssetData {
    CookedAssetData::new(asset).expect("a record of the test content serializes")
}

/// A Model that holds `materials` and the names of those materials.
fn model(materials: Vec<MaterialAsset>, names: Vec<&str>) -> ModelAsset {
    ModelAsset {
        positions: Vec::new(),
        attributes: Vec::new(),
        collision_vertices: Vec::new(),
        collision_indices: Vec::new(),
        indices: Vec::new(),
        materials,
        material_names: names.into_iter().map(String::from).collect(),
        meshlet_bounds: Vec::new(),
        meshlets: Vec::new(),
        details: Vec::new(),
        meshes: Vec::new(),
        bounds: Vec::new(),
        collision_groups: Vec::new(),
        collision_meshes: Vec::new(),
        nodes: Vec::new(),
        transformations: Vec::new(),
        node_names: Vec::new(),
        node_meshes: Vec::new(),
        node_colliders: Vec::new(),
    }
}

/// A material whose five texture slots hold the images that `maps` names, or no
/// image where an entry is `None`.
fn material(maps: [Option<AssetId>; 5]) -> MaterialAsset {
    MaterialAsset {
        base_color: [0.0; 4],
        metallic: 0.0,
        roughness: 0.0,
        emissive_color: [0.0; 3],
        emissive_power: 0.0,
        base_color_map: maps[0].map(AssetRef::new::<ImageAsset>),
        metallic_roughness_map: maps[1].map(AssetRef::new::<ImageAsset>),
        normal_map: maps[2].map(AssetRef::new::<ImageAsset>),
        occlusion_map: maps[3].map(AssetRef::new::<ImageAsset>),
        emissive_map: maps[4].map(AssetRef::new::<ImageAsset>),
    }
}

/// The Member of `bundle` that `id` names.
fn member(bundle: &Bundle, id: AssetId) -> BundleMember {
    bundle
        .members()
        .into_iter()
        .find(|member| member.id() == id)
        .expect("the Bundle holds the Member")
}

/// The edges that leave the Member `id`, each as the slot that holds it and the
/// Asset Id that it reaches.
fn edges(tree: &MemberTree, bundle: &Bundle, id: AssetId) -> Vec<(String, AssetId)> {
    tree.refs(&member(bundle, id))
        .expect("the payload of the Member decodes")
        .into_iter()
        .map(|(slot, reference)| (slot, reference.id()))
        .collect()
}

#[test]
fn a_collection_names_its_models_and_a_model_names_the_image_of_every_texture_slot() {
    let vfs = vfs();
    let collection = id("collection");
    let hero = id("hero");
    let rock = id("rock");
    let maps = [
        id("base color"),
        id("metallic roughness"),
        id("normal"),
        id("occlusion"),
        id("emissive"),
    ];
    save(
        &vfs,
        vec![
            (
                collection,
                data(&ModelCollectionAsset {
                    models: vec![
                        ModelCollectionEntry {
                            name: String::from("hero"),
                            model: AssetRef::new::<ModelAsset>(hero),
                        },
                        ModelCollectionEntry {
                            name: String::from("rock"),
                            model: AssetRef::new::<ModelAsset>(rock),
                        },
                    ],
                }),
            ),
            (
                hero,
                data(&model(vec![material(maps.map(Some))], vec!["skin"])),
            ),
            (
                rock,
                data(&model(
                    vec![material([Some(maps[0]), None, None, None, None])],
                    Vec::new(),
                )),
            ),
        ],
    );
    let bundle = Bundle::open(&vfs, &path(BUNDLE)).expect("the Bundle opens");
    let tree = MemberTree::new(&bundle);

    assert_eq!(
        edges(&tree, &bundle, collection),
        vec![(String::from("hero"), hero), (String::from("rock"), rock)],
    );
    assert_eq!(
        edges(&tree, &bundle, hero),
        vec![
            (String::from("skin/base_color_map"), maps[0]),
            (String::from("skin/metallic_roughness_map"), maps[1]),
            (String::from("skin/normal_map"), maps[2]),
            (String::from("skin/occlusion_map"), maps[3]),
            (String::from("skin/emissive_map"), maps[4]),
        ],
    );
    assert_eq!(
        edges(&tree, &bundle, rock),
        vec![(String::from("material/base_color_map"), maps[0])],
    );
}

#[test]
fn a_payload_that_holds_no_asset_ref_holds_no_edge() {
    let vfs = vfs();
    let note = id("note");
    save(&vfs, vec![(note, data(&Note { text: vec![1, 2] }))]);
    let bundle = Bundle::open(&vfs, &path(BUNDLE)).expect("the Bundle opens");
    let tree = MemberTree::new(&bundle);

    assert!(edges(&tree, &bundle, note).is_empty());
}
