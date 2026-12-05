use std::{num::NonZeroUsize, sync::Arc};

use assets::{Asset, AssetError, AssetId, ImageAsset, load_asset, save_asset};
use async_pool::Executor;
use backend::{Format, ImageSize};
use ddsfile::{AlphaMode, D3D10ResourceDimension, Dds, DxgiFormat, NewDxgiParams};
use speedy::{Readable, Writable};
use vfs::{MemorySource, Mount, MountPoint, Vfs};

#[derive(Debug, Hash)]
struct TextureId(u32);

impl AssetId<ImageAsset> for TextureId {}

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

fn new_texture(
    width: u32,
    height: u32,
    format: DxgiFormat,
    mipmap_levels: u32,
    array_layers: u32,
    is_cubemap: bool,
) -> Dds {
    let mut dds = Dds::new_dxgi(NewDxgiParams {
        height,
        width,
        depth: None,
        format,
        mipmap_levels: Some(mipmap_levels),
        array_layers: Some(array_layers),
        caps2: None,
        is_cubemap,
        resource_dimension: D3D10ResourceDimension::Texture2D,
        alpha_mode: AlphaMode::Unknown,
    })
    .unwrap();
    for (index, byte) in dds.data.iter_mut().enumerate() {
        *byte = index as u8;
    }
    dds
}

fn texture() -> Dds {
    new_texture(3, 2, DxgiFormat::R8G8B8A8_UNorm, 1, 1, false)
}

#[test]
fn saved_texture_loads_back() {
    let (vfs, io) = writable_vfs();
    let dds = texture();

    io.block_on(save_asset(&vfs, TextureId(1), ImageAsset(dds.clone())))
        .unwrap();
    let loaded: ImageAsset = io.block_on(load_asset(&vfs, TextureId(1))).unwrap();

    assert_eq!(loaded.0.header.width, 3);
    assert_eq!(loaded.0.header.height, 2);
    assert_eq!(loaded.0.data, dds.data);
}

#[test]
fn loaded_texture_reports_its_shape() {
    let (vfs, io) = writable_vfs();
    let dds = texture();

    io.block_on(save_asset(&vfs, TextureId(1), ImageAsset(dds.clone())))
        .unwrap();
    let loaded: ImageAsset = io.block_on(load_asset(&vfs, TextureId(1))).unwrap();

    assert_eq!(loaded.size(), ImageSize::image2d(3, 2));
    assert_eq!(loaded.format(), Format::R8G8B8A8Unorm);
    assert_eq!(loaded.mip_count(), 1);
    assert_eq!(loaded.get(0, 0), Some(&dds.data[..]));
    assert_eq!(loaded.get(1, 0), None);
    assert_eq!(loaded.get(0, 1), None);
}

#[test]
fn mip_chain_is_addressed_per_array_layer() {
    let (vfs, io) = writable_vfs();
    let dds = new_texture(4, 4, DxgiFormat::R8G8B8A8_UNorm, 3, 2, false);

    io.block_on(save_asset(&vfs, TextureId(1), ImageAsset(dds.clone())))
        .unwrap();
    let loaded: ImageAsset = io.block_on(load_asset(&vfs, TextureId(1))).unwrap();

    assert_eq!(loaded.mip_count(), 3);
    assert_eq!(loaded.get(0, 0), Some(&dds.data[0..64]));
    assert_eq!(loaded.get(0, 1), Some(&dds.data[64..80]));
    assert_eq!(loaded.get(0, 2), Some(&dds.data[80..84]));
    assert_eq!(loaded.get(1, 0), Some(&dds.data[84..148]));
    assert_eq!(loaded.get(1, 1), Some(&dds.data[148..164]));
    assert_eq!(loaded.get(1, 2), Some(&dds.data[164..168]));
    assert_eq!(loaded.get(2, 0), None);
    assert_eq!(loaded.get(0, 3), None);
}

#[test]
fn cubemap_reports_cube_shape() {
    let asset = ImageAsset(new_texture(8, 8, DxgiFormat::R8G8B8A8_UNorm, 1, 6, true));

    assert_eq!(asset.size(), ImageSize::image_cube(8, 8));
    assert_eq!(asset.get(5, 0).map(<[u8]>::len), Some(8 * 8 * 4));
    assert_eq!(asset.get(6, 0), None);
}

#[test]
fn unsupported_format_is_rejected() {
    let (vfs, io) = writable_vfs();
    let dds = new_texture(2, 2, DxgiFormat::R10G10B10A2_UNorm, 1, 1, false);

    io.block_on(save_asset(&vfs, TextureId(1), ImageAsset(dds)))
        .unwrap();
    let loaded: Result<ImageAsset, AssetError> = io.block_on(load_asset(&vfs, TextureId(1)));

    assert!(matches!(loaded, Err(AssetError::Malformed(_))));
}

#[test]
fn texture_shorter_than_its_mip_chains_is_rejected() {
    let mut dds = texture();
    dds.data.truncate(8);

    let payload = ImageAsset(dds).write_to_vec().unwrap();

    assert!(ImageAsset::read_from_buffer_copying_data(&payload).is_err());
}

#[test]
fn payload_shorter_than_its_length_is_rejected() {
    let mut payload = Vec::new();
    payload.extend_from_slice(b"DASS");
    payload.extend_from_slice(&ImageAsset::TYPE.as_u128().to_le_bytes());
    payload.extend_from_slice(&ImageAsset::VERSION.to_le_bytes());
    payload.extend_from_slice(&64_u64.to_le_bytes());
    payload.extend_from_slice(&[0; 8]);

    assert!(ImageAsset::read_from_buffer_copying_data(&payload).is_err());
}
