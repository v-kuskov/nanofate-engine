use std::{num::NonZeroUsize, sync::Arc};

use assets::{Asset, AssetError, AssetId, load_asset, save_asset};
use async_pool::Executor;
use speedy::{Readable, Writable};
use uuid::Uuid;
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsError};

const LEVEL_TYPE: Uuid = Uuid::from_u128(0x5eed_0000_0000_0000_0000_0000_0000_0001);

#[derive(Debug, PartialEq, Readable, Writable)]
struct Level {
    width: u32,
    name: String,
}

impl Asset for Level {
    const EXTENSION: &'static str = "lvl";
    const TYPE: Uuid = LEVEL_TYPE;
    const VERSION: u32 = 3;
}

#[derive(Debug, PartialEq, Readable, Writable)]
struct OtherLevel {
    width: u32,
}

impl Asset for OtherLevel {
    const EXTENSION: &'static str = "lvl";
    const TYPE: Uuid = Uuid::from_u128(0x5eed_0000_0000_0000_0000_0000_0000_0002);
    const VERSION: u32 = 3;
}

#[derive(Debug, PartialEq, Readable, Writable)]
struct FutureLevel {
    width: u32,
}

impl Asset for FutureLevel {
    const EXTENSION: &'static str = "lvl";
    const TYPE: Uuid = LEVEL_TYPE;
    const VERSION: u32 = 4;
}

#[derive(Debug, Hash)]
struct LevelId(u32);

impl AssetId<Level> for LevelId {}

#[derive(Debug, Hash)]
struct OtherLevelId(u32);

impl AssetId<OtherLevel> for OtherLevelId {}

#[derive(Debug, Hash)]
struct FutureLevelId(u32);

impl AssetId<FutureLevel> for FutureLevelId {}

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

#[test]
fn saved_asset_loads_back() {
    let (vfs, io) = writable_vfs();
    let level = Level {
        width: 64,
        name: "crypt".to_owned(),
    };

    io.block_on(save_asset(&vfs, LevelId(7), level)).unwrap();
    let loaded: Level = io.block_on(load_asset(&vfs, LevelId(7))).unwrap();

    assert_eq!(
        loaded,
        Level {
            width: 64,
            name: "crypt".to_owned(),
        }
    );
}

#[test]
fn save_overwrites_the_previous_payload() {
    let (vfs, io) = writable_vfs();
    let level = |width| Level {
        width,
        name: "hall".to_owned(),
    };

    io.block_on(save_asset(&vfs, LevelId(1), level(1))).unwrap();
    io.block_on(save_asset(&vfs, LevelId(1), level(2))).unwrap();

    let loaded: Level = io.block_on(load_asset(&vfs, LevelId(1))).unwrap();
    assert_eq!(loaded.width, 2);
}

#[test]
fn ids_name_distinct_payloads() {
    let (vfs, io) = writable_vfs();
    let level = |name: &str| Level {
        width: 1,
        name: name.to_owned(),
    };

    io.block_on(save_asset(&vfs, LevelId(1), level("first")))
        .unwrap();
    io.block_on(save_asset(&vfs, LevelId(2), level("second")))
        .unwrap();

    let first: Level = io.block_on(load_asset(&vfs, LevelId(1))).unwrap();
    let second: Level = io.block_on(load_asset(&vfs, LevelId(2))).unwrap();
    assert_eq!(first.name, "first");
    assert_eq!(second.name, "second");
}

#[test]
fn missing_asset_reports_not_found() {
    let (vfs, io) = writable_vfs();
    let error = io
        .block_on(load_asset::<Level, _>(&vfs, LevelId(1)))
        .unwrap_err();
    assert!(matches!(error, AssetError::Vfs(VfsError::NotFound)));
}

#[test]
fn payload_of_another_type_is_rejected() {
    let (vfs, io) = writable_vfs();
    io.block_on(save_asset(&vfs, OtherLevelId(1), OtherLevel { width: 3 }))
        .unwrap();

    let error = io
        .block_on(load_asset::<Level, _>(&vfs, LevelId(1)))
        .unwrap_err();
    assert!(matches!(error, AssetError::Malformed(_)));
}

#[test]
fn payload_of_another_version_is_rejected() {
    let (vfs, io) = writable_vfs();
    io.block_on(save_asset(&vfs, FutureLevelId(1), FutureLevel { width: 3 }))
        .unwrap();

    let error = io
        .block_on(load_asset::<Level, _>(&vfs, LevelId(1)))
        .unwrap_err();
    assert!(matches!(
        error,
        AssetError::VersionMismatch {
            expected: 3,
            found: 4,
        }
    ));
}
