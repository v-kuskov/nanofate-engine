// SPDX-License-Identifier: GPL-3.0-or-later

use assets::{Asset, ImageAsset, ImageAssetFormat};
use backend::{ImageSize, vk};
use speedy::{Readable, Writable};

fn round_trip(asset: ImageAsset) -> ImageAsset {
    let payload = asset.write_to_vec().unwrap();
    ImageAsset::read_from_buffer_copying_data(&payload).unwrap()
}

/// Returns the reason a payload was rejected.
fn rejection(payload: &[u8]) -> String {
    ImageAsset::read_from_buffer_copying_data(payload)
        .unwrap_err()
        .to_string()
}

/// Returns texel data of `lengths` mips, where each byte holds its offset in the
/// whole chain, so a slice names the mip it came from.
fn chain(lengths: &[usize]) -> Vec<u8> {
    (0..lengths.iter().sum()).map(|index| index as u8).collect()
}

/// Returns a payload that holds the metadata as the writer of an asset writes it,
/// so a test can store parts that no asset can hold.
fn payload(
    format: ImageAssetFormat,
    mip_count: u8,
    width: u32,
    height: u32,
    layer_count: u32,
    texel_data: &[u8],
) -> Vec<u8> {
    let mut payload = format.write_to_vec().unwrap();
    payload.extend(mip_count.write_to_vec().unwrap());
    payload.extend(width.write_to_vec().unwrap());
    payload.extend(height.write_to_vec().unwrap());
    payload.extend(layer_count.write_to_vec().unwrap());
    payload.extend((texel_data.len() as u64).to_le_bytes());
    payload.extend_from_slice(texel_data);
    payload
}

#[test]
fn image_survives_its_payload() {
    let texel_data = chain(&[8 * 8 * 4]);

    let loaded = round_trip(ImageAsset::new(
        ImageAssetFormat::Rgba8Unorm,
        1,
        8,
        8,
        1,
        texel_data.clone(),
    ));

    assert_eq!(loaded.size(), ImageSize::image2d(8, 8));
    assert_eq!(loaded.layer_count(), 1);
    assert_eq!(loaded.format(), vk::Format::R8G8B8A8_UNORM);
    assert_eq!(loaded.mip_count(), 1);
    assert_eq!(loaded.get(0, 0), Some(texel_data.as_slice()));
}

#[test]
fn a_compressed_mip_chain_survives_its_payload() {
    let texel_data = chain(&[64, 16, 16, 16]);

    let loaded = round_trip(ImageAsset::new(
        ImageAssetFormat::Bc7RgbaUnormSrgb,
        4,
        8,
        8,
        1,
        texel_data.clone(),
    ));

    assert_eq!(loaded.size(), ImageSize::image2d(8, 8));
    assert_eq!(loaded.format(), vk::Format::BC7_SRGB_BLOCK);
    assert_eq!(loaded.mip_count(), 4);
    assert_eq!(loaded.get(0, 0), Some(&texel_data[0..64]));
    assert_eq!(loaded.get(0, 3), Some(&texel_data[96..112]));
}

#[test]
fn image_reports_its_shape() {
    let asset = ImageAsset::new(
        ImageAssetFormat::Rgba8Unorm,
        1,
        3,
        2,
        1,
        chain(&[3 * 2 * 4]),
    );

    assert_eq!(asset.size(), ImageSize::image2d(3, 2));
    assert_eq!(asset.format(), vk::Format::R8G8B8A8_UNORM);
    assert_eq!(asset.mip_count(), 1);
    assert_eq!(asset.get(0, 0).map(<[u8]>::len), Some(3 * 2 * 4));
    assert_eq!(asset.get(1, 0), None);
    assert_eq!(asset.get(0, 1), None);
}

#[test]
fn the_mip_chain_is_mip_major_and_tightly_packed() {
    let texel_data = chain(&[64, 16, 4]);

    let asset = ImageAsset::new(ImageAssetFormat::Rgba8Unorm, 3, 4, 4, 1, texel_data.clone());

    assert_eq!(asset.mip_count(), 3);
    assert_eq!(asset.get(0, 0), Some(&texel_data[0..64]));
    assert_eq!(asset.get(0, 1), Some(&texel_data[64..80]));
    assert_eq!(asset.get(0, 2), Some(&texel_data[80..84]));
    assert_eq!(asset.get(0, 3), None);
}

#[test]
fn a_mip_of_a_compressed_image_holds_whole_blocks() {
    let asset = ImageAsset::new(ImageAssetFormat::Bc7RgbaUnorm, 1, 5, 3, 1, chain(&[2 * 16]));

    assert_eq!(asset.format(), vk::Format::BC7_UNORM_BLOCK);
    assert_eq!(asset.get(0, 0).map(<[u8]>::len), Some(2 * 16));
}

#[test]
fn every_format_reports_its_renderer_format_and_block() {
    let cases = [
        (ImageAssetFormat::Gray8Unorm, vk::Format::R8_UNORM, 1),
        (ImageAssetFormat::GrayAlpha8Unorm, vk::Format::R8G8_UNORM, 2),
        (ImageAssetFormat::Rgba8Unorm, vk::Format::R8G8B8A8_UNORM, 4),
        (
            ImageAssetFormat::Rgba8UnormSrgb,
            vk::Format::R8G8B8A8_SRGB,
            4,
        ),
        (
            ImageAssetFormat::Rgba16Sfloat,
            vk::Format::R16G16B16A16_SFLOAT,
            8,
        ),
        (
            ImageAssetFormat::Bc4GrayUnorm,
            vk::Format::BC4_UNORM_BLOCK,
            8,
        ),
        (
            ImageAssetFormat::Bc5GrayAlphaUnorm,
            vk::Format::BC5_UNORM_BLOCK,
            16,
        ),
        (
            ImageAssetFormat::Bc6hRgbUfloat,
            vk::Format::BC6H_UFLOAT_BLOCK,
            16,
        ),
        (
            ImageAssetFormat::Bc7RgbaUnorm,
            vk::Format::BC7_UNORM_BLOCK,
            16,
        ),
        (
            ImageAssetFormat::Bc7RgbaUnormSrgb,
            vk::Format::BC7_SRGB_BLOCK,
            16,
        ),
    ];

    for (format, renderer, block) in cases {
        let asset = ImageAsset::new(format, 1, 1, 1, 1, chain(&[block]));

        assert_eq!(asset.format(), renderer, "{format:?}");
        assert_eq!(asset.get(0, 0).map(<[u8]>::len), Some(block), "{format:?}");
    }
}

#[test]
fn the_payload_is_the_third_version_of_the_image_asset() {
    assert_eq!(ImageAsset::VERSION, 3);
}

#[test]
fn an_unknown_format_is_rejected() {
    let mut payload = 200_u8.write_to_vec().unwrap();
    payload.extend(1_u8.write_to_vec().unwrap());
    payload.extend(1_u32.write_to_vec().unwrap());
    payload.extend(1_u32.write_to_vec().unwrap());
    payload.extend(1_u32.write_to_vec().unwrap());
    payload.extend(1_u64.to_le_bytes());
    payload.extend([0]);

    assert_eq!(rejection(&payload), "invalid enum variant");
}

#[test]
fn a_mip_count_the_extents_do_not_allow_is_rejected() {
    let payload = payload(
        ImageAssetFormat::Rgba8Unorm,
        4,
        4,
        4,
        1,
        &chain(&[64, 16, 4, 4]),
    );

    assert_eq!(
        rejection(&payload),
        "the mip count is longer than the extents allow"
    );
}

#[test]
fn a_mip_count_of_zero_is_rejected() {
    let payload = payload(ImageAssetFormat::Rgba8Unorm, 0, 4, 4, 1, &[]);

    assert_eq!(rejection(&payload), "the mip count is zero");
}

#[test]
fn a_zero_extent_is_rejected() {
    let payload = payload(ImageAssetFormat::Rgba8Unorm, 1, 0, 4, 1, &[]);

    assert_eq!(rejection(&payload), "an extent is zero");
}

#[test]
fn texel_data_shorter_than_the_chain_is_rejected() {
    let payload = payload(ImageAssetFormat::Rgba8Unorm, 1, 4, 4, 1, &chain(&[63]));

    assert_eq!(
        rejection(&payload),
        "the texel data is not the length of the mip chain"
    );
}

#[test]
fn texel_data_longer_than_the_chain_is_rejected() {
    let payload = payload(ImageAssetFormat::Rgba8Unorm, 1, 4, 4, 1, &chain(&[65]));

    assert_eq!(
        rejection(&payload),
        "the texel data is not the length of the mip chain"
    );
}

#[test]
fn texel_data_shorter_than_its_own_length_is_rejected() {
    let mut bytes = payload(ImageAssetFormat::Rgba8Unorm, 1, 4, 4, 1, &chain(&[64]));
    bytes.truncate(bytes.len() - 8);

    assert_eq!(
        rejection(&bytes),
        "image texel data is shorter than its length"
    );
}

#[test]
fn a_two_layer_image_reports_a_second_dimension_array_and_reaches_both_layers() {
    let texel_data = chain(&[64, 16, 64, 16]);

    let loaded = round_trip(ImageAsset::new(
        ImageAssetFormat::Rgba8Unorm,
        2,
        4,
        4,
        2,
        texel_data.clone(),
    ));

    assert_eq!(loaded.size(), ImageSize::image2d_array(4, 4, 2));
    assert_eq!(loaded.layer_count(), 2);
    assert_eq!(loaded.get(0, 0), Some(&texel_data[0..64]));
    assert_eq!(loaded.get(0, 1), Some(&texel_data[64..80]));
    assert_eq!(loaded.get(1, 0), Some(&texel_data[80..144]));
    assert_eq!(loaded.get(1, 1), Some(&texel_data[144..160]));
    assert_eq!(loaded.get(2, 0), None);
}

#[test]
fn the_texel_data_of_a_multi_layer_image_is_layer_major() {
    let layer_len = 4 * 4 * 4 + 2 * 2 * 4;
    let texel_data = chain(&[layer_len, layer_len, layer_len]);

    let loaded = round_trip(ImageAsset::new(
        ImageAssetFormat::Rgba8Unorm,
        2,
        4,
        4,
        3,
        texel_data.clone(),
    ));

    assert_eq!(loaded.size(), ImageSize::image2d_array(4, 4, 3));
    assert_eq!(loaded.layer_count(), 3);
    assert_eq!(loaded.get(0, 0), Some(&texel_data[0..64]));
    assert_eq!(loaded.get(0, 1), Some(&texel_data[64..80]));
    assert_eq!(loaded.get(1, 0), Some(&texel_data[80..144]));
    assert_eq!(loaded.get(1, 1), Some(&texel_data[144..160]));
    assert_eq!(loaded.get(2, 0), Some(&texel_data[160..224]));
    assert_eq!(loaded.get(2, 1), Some(&texel_data[224..240]));
    assert_eq!(loaded.get(3, 0), None);
}

#[test]
fn a_zero_layer_count_is_rejected() {
    let payload = payload(ImageAssetFormat::Rgba8Unorm, 1, 4, 4, 0, &[]);

    assert_eq!(rejection(&payload), "the layer count is zero");
}

#[test]
fn texel_data_shorter_than_the_layer_chains_is_rejected() {
    let payload = payload(ImageAssetFormat::Rgba8Unorm, 1, 4, 4, 2, &chain(&[64]));

    assert_eq!(
        rejection(&payload),
        "the texel data is not the length of the mip chain"
    );
}

#[test]
#[should_panic(expected = "the mip count is longer than the extents allow")]
fn an_asset_does_not_hold_a_mip_count_its_extents_do_not_allow() {
    let _ = ImageAsset::new(
        ImageAssetFormat::Rgba8Unorm,
        4,
        4,
        4,
        1,
        chain(&[64, 16, 4, 4]),
    );
}
