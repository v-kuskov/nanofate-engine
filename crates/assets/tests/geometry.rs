use std::{num::NonZeroUsize, sync::Arc};

use assets::{
    Asset, AssetError, CollisionAssetGroup, GeometryAsset, GeometryAssetId,
    GpuPackedStaticVertexAttributes, GpuPackedStaticVertexPosition, MaterialAsset, MeshAsset,
    MeshBoundsAsset, MeshDetailAsset, MeshLodAsset, MeshletAsset, MeshletAssetBounds,
    MeshletBounds, ModelAsset, NodeAsset, NodeAssetTransform, Threshold, load_asset, save_asset,
};
use async_pool::Executor;
use bytes::Bytes;
use speedy::{LittleEndian, Writable};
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

const SETTINGS: u64 = 0xdead_beef_cafe_f00d;

fn payload(meshlet_count: u32) -> GeometryAsset {
    GeometryAsset {
        positions: Vec::new(),
        attributes: Vec::new(),
        collision_vertices: Vec::new(),
        collision_indices: Vec::new(),
        indices: vec![0, 1, 2],
        materials: vec![MaterialAsset {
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
            center: [0; 3],
            radius: 32769,
            cone_apex: [0; 3],
            cone_axis: [0, 32767],
            cone_cutoff: 32767,
        }],
        meshlets: vec![MeshletAsset {
            first_vertex: 0,
            first_index: 0,
            triangle_count: 1,
            vertex_count: 3,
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
        }],
        bounds: vec![MeshBoundsAsset {
            center: [0.0; 3],
            radius: 1.0,
        }],
        collision_groups: Vec::new(),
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
            node_colliders: Vec::new(),
            first_mesh: 0,
            mesh_count: 1,
            first_collision_group: 0,
            collision_group_count: 0,
        }],
        model_names: vec!["crypt".to_owned()],
    }
}

#[test]
fn a_threshold_above_one_hundred_per_cent_is_rejected() {
    assert_eq!(Threshold::new(101), None);
    assert!(Threshold::new(100).is_some());
}

#[test]
fn a_meshlet_without_a_surface_takes_the_mesh_sphere() {
    let mesh_bounds = MeshBoundsAsset {
        center: [2.0, 0.0, 0.0],
        radius: 4.0,
    };
    let surface = MeshletBounds {
        center: [0.0; 3],
        radius: 0.0,
        cone_apex: [0.0; 3],
        cone_axis: [0.0, 0.0, 1.0],
        cone_cutoff: 0.0,
    };

    let packed = surface.pack(mesh_bounds);
    assert_eq!(packed.cone_cutoff, 32767);

    let decoded = packed.decode(mesh_bounds);
    assert_eq!(decoded.center, mesh_bounds.center);
    assert!(decoded.radius >= mesh_bounds.radius);
    assert_eq!(decoded.cone_cutoff, 1.0);

    let with_surface = MeshletBounds {
        radius: 1.0,
        cone_axis: [0.0, 0.0, 1.0],
        cone_cutoff: 0.5,
        ..surface
    };
    let packed = with_surface.pack(mesh_bounds);
    assert!(packed.cone_cutoff < 32767);
    let decoded = packed.decode(mesh_bounds);
    assert!(decoded.radius >= with_surface.radius);
    assert!(decoded.cone_cutoff <= with_surface.cone_cutoff);
}

#[test]
fn version_mismatch_is_rejected() {
    let (vfs, io) = writable_vfs();
    let id = GeometryAssetId::new(source(), SETTINGS);

    io.block_on(save_asset(&vfs, id.clone(), payload(1)))
        .unwrap();

    let cache = VfsPath::new("/cache").unwrap();
    let entries = io.block_on(vfs.read_dir(&cache)).unwrap();
    assert_eq!(entries.len(), 1);
    let path = VfsPath::new(format!("/cache/{}", entries[0].name)).unwrap();
    let mut stored = io.block_on(vfs.load(&path)).unwrap().to_vec();
    assert_eq!(&stored[..4], b"DASS");
    stored[VERSION_OFFSET..][..4].copy_from_slice(&4_u32.to_le_bytes());
    io.block_on(vfs.save(&path, Bytes::from(stored))).unwrap();

    let loaded: Result<GeometryAsset, AssetError> = io.block_on(load_asset(&vfs, id));

    assert!(matches!(
        loaded,
        Err(AssetError::VersionMismatch {
            expected: 5,
            found: 4,
        })
    ));
}

#[test]
fn payload_version_is_five() {
    assert_eq!(GeometryAsset::VERSION, 5);

    let (vfs, io) = writable_vfs();
    let id = GeometryAssetId::new(source(), SETTINGS);
    io.block_on(save_asset(&vfs, id, payload(1))).unwrap();

    let cache = VfsPath::new("/cache").unwrap();
    let entries = io.block_on(vfs.read_dir(&cache)).unwrap();
    let path = VfsPath::new(format!("/cache/{}", entries[0].name)).unwrap();
    let stored = io.block_on(vfs.load(&path)).unwrap().to_vec();

    assert_eq!(
        u32::from_le_bytes(stored[VERSION_OFFSET..][..4].try_into().unwrap()),
        5
    );
}

#[test]
fn load_does_not_validate_ranges() {
    let (vfs, io) = writable_vfs();
    let id = GeometryAssetId::new(source(), SETTINGS);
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

fn wire_bytes<W: Writable<LittleEndian>>(record: W) -> usize {
    record.write_to_vec().unwrap().len()
}

#[test]
fn record_sizes_match_the_wire_format() {
    assert_eq!(size_of::<GpuPackedStaticVertexPosition>(), 8);
    assert_eq!(size_of::<GpuPackedStaticVertexAttributes>(), 16);
    assert_eq!(size_of::<MeshletAsset>(), 16);
    assert_eq!(size_of::<MeshletAssetBounds>(), 20);
    assert_eq!(size_of::<MeshBoundsAsset>(), 16);
    assert_eq!(size_of::<CollisionAssetGroup>(), 8);

    assert_eq!(
        wire_bytes(GpuPackedStaticVertexPosition::new([0; 3])),
        6,
        "a position does not take six wire bytes"
    );
    assert_eq!(
        wire_bytes(GpuPackedStaticVertexAttributes::new(
            [0; 2], [0; 2], 1, [0; 2]
        )),
        13,
        "an attribute record does not take thirteen wire bytes"
    );
    assert_eq!(
        wire_bytes(MeshletAsset {
            first_vertex: 0,
            first_index: 0,
            triangle_count: 1,
            vertex_count: 3,
            material_index: 0,
        }),
        16,
        "a meshlet does not take sixteen wire bytes"
    );
    assert_eq!(
        wire_bytes(MeshletAssetBounds {
            center: [0; 3],
            radius: 32769,
            cone_apex: [0; 3],
            cone_axis: [0, 32767],
            cone_cutoff: 32767,
        }),
        20,
        "a meshlet bound does not take twenty wire bytes"
    );
    assert_eq!(
        wire_bytes(MeshBoundsAsset {
            center: [0.0; 3],
            radius: 1.0,
        }),
        16,
        "a mesh bound does not take sixteen wire bytes"
    );
}
