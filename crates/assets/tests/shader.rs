use std::{num::NonZeroUsize, sync::Arc};

use assets::{Asset, AssetId, ShaderAsset, ShaderAssetType, load_asset, save_asset};
use async_pool::Executor;
use vfs::{MemorySource, Mount, MountPoint, Vfs};

#[derive(Debug, Hash)]
struct ShaderId(u32);

impl AssetId<ShaderAsset> for ShaderId {}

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

fn round_trip(io: &Executor, vfs: &Vfs, id: u32, asset: ShaderAsset) -> ShaderAsset {
    io.block_on(save_asset(vfs, ShaderId(id), asset)).unwrap();
    io.block_on(load_asset(vfs, ShaderId(id))).unwrap()
}

#[test]
fn round_trip_preserves_stage_and_bytes() {
    let (vfs, io) = writable_vfs();

    let loaded = round_trip(
        &io,
        &vfs,
        1,
        ShaderAsset {
            stage: ShaderAssetType::Fragment,
            bytecode: vec![0x03, 0x02, 0x23],
        },
    );

    assert_eq!(loaded.stage, ShaderAssetType::Fragment);
    assert_eq!(loaded.bytecode, vec![0x03, 0x02, 0x23]);
}

#[test]
fn type_identifier_and_version() {
    assert_eq!(ShaderAsset::EXTENSION, "shader");
    assert_eq!(
        ShaderAsset::TYPE.to_string(),
        "0f4c026f-e30b-420a-a0de-eec1cf64e698"
    );
    assert_eq!(ShaderAsset::VERSION, 1);
}

#[test]
fn every_stage_round_trips() {
    let stages = [
        ShaderAssetType::Vertex,
        ShaderAssetType::Fragment,
        ShaderAssetType::Task,
        ShaderAssetType::Mesh,
        ShaderAssetType::Compute,
        ShaderAssetType::RayGen,
        ShaderAssetType::AnyHit,
        ShaderAssetType::ClosestHit,
        ShaderAssetType::Miss,
        ShaderAssetType::Intersection,
        ShaderAssetType::Callable,
    ];
    assert_eq!(stages.len(), 11);

    let (vfs, io) = writable_vfs();
    for (index, stage) in stages.into_iter().enumerate() {
        let id = u32::try_from(index).unwrap();
        let loaded = round_trip(
            &io,
            &vfs,
            id,
            ShaderAsset {
                stage,
                bytecode: vec![index as u8, 0x07],
            },
        );

        assert_eq!(loaded.stage, stage);
        assert_eq!(loaded.bytecode, vec![index as u8, 0x07]);
    }
}
