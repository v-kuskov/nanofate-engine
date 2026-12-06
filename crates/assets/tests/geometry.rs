use std::{num::NonZeroUsize, sync::Arc};

use assets::{
    AssetError, GeometryAsset, GeometryAssetId, MaterialAsset, MeshAsset, MeshBoundsAsset,
    MeshDetailAsset, MeshLodAsset, MeshletAsset, MeshletAssetBounds, ModelAsset, NodeAsset,
    NodeAssetTransform, Threshold, load_asset, save_asset,
};
use async_pool::Executor;
use bytes::Bytes;
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

const VERSION_OFFSET: usize = 4 + 16;

fn writable_vfs() -> (Vfs, Executor) {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder(Executor::new(NonZeroUsize::new(2).unwrap()));
    builder
        .mount(Mount {
            point: MountPoint::new("/").unwrap(),
            source,
            priority: 0,
            writable: true,
        })
        .unwrap();
    (
        builder.build(),
        Executor::new(NonZeroUsize::new(1).unwrap()),
    )
}

fn source() -> VfsPath {
    VfsPath::new("/models/crypt.glb").unwrap()
}

#[derive(Debug, Hash)]
struct ImportSettings {
    overdraw_threshold_bits: u32,
}

fn settings() -> ImportSettings {
    ImportSettings {
        overdraw_threshold_bits: 1.05_f32.to_bits(),
    }
}

fn payload(meshlet_count: u32) -> GeometryAsset {
    GeometryAsset {
        positions: Vec::new(),
        attributes: Vec::new(),
        collision_vertices: Vec::new(),
        collision_indices: Vec::new(),
        indices: vec![0, 1, 2],
        materials: vec![MaterialAsset {
            name_index: 0,
            base_color: [0.5, 0.5, 0.5, 1.0],
            metallic: 0.0,
            roughness: 0.5,
            emissive_color: [0.0; 3],
            emissive_power: 1.0,
            base_color_map: None,
            metallic_roughness_map: None,
            normal_map: None,
            occlusion_map: None,
            emissive_map: None,
        }],
        material_names: vec!["wall".to_owned()],
        meshlet_bounds: vec![MeshletAssetBounds {
            center: [0.0; 3],
            radius: 1.0,
            cone_apex: [0.0; 3],
            cone_axis: [0.0, 0.0, 1.0],
            cone_cutoff: 1.0,
        }],
        meshlets: vec![MeshletAsset {
            first_vertex: 0,
            first_index: 0,
            triangle_count: 1,
            material_index: 0,
        }],
        details: vec![MeshDetailAsset {
            threshold: 0,
            lod: Some(MeshLodAsset {
                first_meshlet: 0,
                meshlet_count,
                position_scale: 1.0,
                uv_scale: 1.0,
            }),
        }],
        meshes: vec![MeshAsset {
            first_detail: 0,
            detail_count: 1,
            collision_index: None,
            collision_count: 0,
            name_index: 0,
        }],
        mesh_names: vec!["wall".to_owned()],
        bounds: vec![MeshBoundsAsset {
            center: [0.0; 3],
            radius: 1.0,
        }],
        collision_meshes: Vec::new(),
        models: vec![ModelAsset {
            roots: vec![0],
            nodes: vec![NodeAsset {
                next_sibling: NodeAsset::NONE,
                first_child: NodeAsset::NONE,
            }],
            transformations: vec![NodeAssetTransform {
                translate: [0.0; 3],
                rotate: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
            }],
            node_names: vec!["wall".to_owned()],
            node_meshes: vec![(0, 0)],
            first_mesh: 0,
            mesh_count: 1,
        }],
        model_names: vec!["crypt".to_owned()],
    }
}

#[test]
fn a_threshold_above_one_hundred_per_cent_is_rejected() {
    assert_eq!(Threshold::new(101), None);
    assert!(Threshold::new(100).is_some());
    assert_eq!(Threshold::ZERO.get(), 0);
}

#[test]
fn version_mismatch_is_rejected() {
    let (vfs, io) = writable_vfs();
    let id = GeometryAssetId::new(source(), &settings());

    io.block_on(save_asset(&vfs, id.clone(), payload(1)))
        .unwrap();

    let cache = VfsPath::new("/cache").unwrap();
    let entries = io.block_on(vfs.read_dir(&cache)).unwrap();
    assert_eq!(entries.len(), 1);
    let path = VfsPath::new(format!("/cache/{}", entries[0].name)).unwrap();
    let mut stored = io.block_on(vfs.load(&path)).unwrap().to_vec();
    assert_eq!(&stored[..4], b"DASS");
    stored[VERSION_OFFSET..][..4].copy_from_slice(&2_u32.to_le_bytes());
    io.block_on(vfs.save(&path, Bytes::from(stored))).unwrap();

    let loaded: Result<GeometryAsset, AssetError> = io.block_on(load_asset(&vfs, id));

    assert!(matches!(loaded, Err(AssetError::Malformed(_))));
}

#[test]
fn load_does_not_validate_ranges() {
    let (vfs, io) = writable_vfs();
    let id = GeometryAssetId::new(source(), &settings());
    let declared_meshlets = 2_u32;

    io.block_on(save_asset(&vfs, id.clone(), payload(declared_meshlets)))
        .unwrap();
    let loaded = io.block_on(load_asset::<GeometryAsset, _>(&vfs, id));

    let loaded = loaded.unwrap();
    assert_eq!(loaded.meshlets.len(), 1);
    assert_eq!(
        loaded.details[0].lod.unwrap().meshlet_count,
        declared_meshlets
    );
}
