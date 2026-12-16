// SPDX-License-Identifier: GPL-3.0-or-later

use std::{io::Cursor, sync::Arc};

use assets::{AssetId, ImageAssetPurpose};
use assets_pipeline::{
    AssetImportError, AssetProcessingError,
    content::{
        ContentImporter, EmbeddedImageImporter, GeometryImporter, ImageContent, ImageData,
        ImageImporter, Reads,
    },
    dependency::DependencyContext,
    processor::{ContentProcessor, ImageProcessor, ImageSettings},
};
use backend::{ImageSize, vk};
use bcn_decode::{Format as BcFormat, decode_rgba_f32, decode_rgba8};
use image::{
    DynamicImage, GenericImageView, GrayAlphaImage, GrayImage, ImageFormat, Rgb32FImage, RgbImage,
    Rgba32FImage, RgbaImage,
};
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

fn dependencies() -> DependencyContext {
    DependencyContext::new(
        VfsPath::new("/content/source.gltf").unwrap(),
        AssetId::of(&[b"source"]),
    )
}

fn writable_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    builder.build()
}

fn save(vfs: &Vfs, path: &str, data: Vec<u8>) -> VfsPath {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, &data).unwrap();
    path
}

fn processor(purpose: ImageAssetPurpose, mips: bool, compression: bool) -> ImageProcessor {
    ImageProcessor::new(ImageSettings {
        purpose,
        mips,
        compression,
    })
}

fn png(image: DynamicImage) -> Vec<u8> {
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Png).unwrap();
    data.into_inner()
}

fn rgba_image(width: u32, height: u32) -> DynamicImage {
    DynamicImage::ImageRgba8(RgbaImage::from_fn(width, height, |x, y| {
        image::Rgba([x as u8, y as u8, 7, 255])
    }))
}

fn glb(images: &[(Option<&str>, Vec<u8>)]) -> Vec<u8> {
    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut entries = Vec::new();

    for (name, data) in images {
        let offset = bin.len();
        bin.extend_from_slice(data);
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        views.push(format!(
            "{{\"buffer\":0,\"byteOffset\":{offset},\"byteLength\":{}}}",
            data.len()
        ));
        let name = name.map_or_else(String::new, |name| format!("\"name\":\"{name}\","));
        entries.push(format!(
            "{{{name}\"bufferView\":{},\"mimeType\":\"image/png\"}}",
            views.len() - 1
        ));
    }

    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\"}},\"buffers\":[{{\"byteLength\":{}}}],\"bufferViews\":[{}],\"images\":[{}]}}",
        bin.len(),
        views.join(","),
        entries.join(",")
    );
    glb_container(&json, &bin)
}

fn glb_container(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut json = json.as_bytes().to_vec();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut bin = bin.to_vec();
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let has_bin = !bin.is_empty();

    let total = 12 + 8 + json.len() + if has_bin { 8 + bin.len() } else { 0 };
    let mut data = Vec::with_capacity(total);
    data.extend_from_slice(b"glTF");
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(&(total as u32).to_le_bytes());
    data.extend_from_slice(&(json.len() as u32).to_le_bytes());
    data.extend_from_slice(b"JSON");
    data.extend_from_slice(&json);
    if has_bin {
        data.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        data.extend_from_slice(b"BIN\0");
        data.extend_from_slice(&bin);
    }
    data
}

fn decode_bc(format: BcFormat, data: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut output = vec![0u8; width * height * 4];
    decode_rgba8(format, data, width, height, &mut output).unwrap();
    output
}

#[test]
fn png_imports_through_the_vfs() {
    let vfs = writable_vfs();
    let path = save(&vfs, "/textures/albedo.png", png(rgba_image(4, 4)));

    let content = ImageImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(content.image(0).dimensions(), (4, 4));
}

#[test]
fn jpeg_imports_through_the_vfs() {
    let vfs = writable_vfs();
    let image = DynamicImage::ImageRgb8(RgbImage::from_fn(4, 4, |x, y| {
        image::Rgb([x as u8 * 10, y as u8 * 10, 128])
    }));
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Jpeg).unwrap();
    let path = save(&vfs, "/textures/albedo.jpg", data.into_inner());

    let content = ImageImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(content.image(0).dimensions(), (4, 4));
}

#[test]
fn hdr_file_imports_through_the_vfs() {
    let vfs = writable_vfs();
    let image = DynamicImage::ImageRgb32F(Rgb32FImage::from_fn(4, 4, |x, y| {
        image::Rgb([x as f32, y as f32, 2.0])
    }));
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Hdr).unwrap();
    let path = save(&vfs, "/textures/sky.hdr", data.into_inner());

    let content = ImageImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(content.image(0).dimensions(), (4, 4));
}

#[test]
fn exr_file_imports_through_the_vfs() {
    let vfs = writable_vfs();
    let image = DynamicImage::ImageRgb32F(Rgb32FImage::from_fn(4, 4, |x, y| {
        image::Rgb([x as f32, y as f32, 2.0])
    }));
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::OpenExr).unwrap();
    let path = save(&vfs, "/textures/sky.exr", data.into_inner());

    let content = ImageImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(content.image(0).dimensions(), (4, 4));
}

#[test]
fn texture_rgba_compresses_to_bc7_srgb_with_mips() {
    let asset = processor(ImageAssetPurpose::Texture, true, true)
        .process(Arc::new(rgba_image(8, 8).into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::BC7_SRGB_BLOCK);
    assert_eq!(asset.size(), ImageSize::image2d(8, 8));
    assert_eq!(asset.mip_count(), 4);
    assert_eq!(asset.get(0, 0).unwrap().len(), 64);
    assert_eq!(asset.get(0, 1).unwrap().len(), 16);
    assert_eq!(asset.get(0, 2).unwrap().len(), 16);
    assert_eq!(asset.get(0, 3).unwrap().len(), 16);
    assert_eq!(asset.get(0, 4), None);
}

#[test]
fn texture_rgba_without_compression_is_rgba8_srgb() {
    let asset = processor(ImageAssetPurpose::Texture, false, false)
        .process(Arc::new(rgba_image(8, 8).into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::R8G8B8A8_SRGB);
    assert_eq!(asset.mip_count(), 1);
    assert_eq!(asset.get(0, 0).unwrap().len(), 8 * 8 * 4);
}

#[test]
fn grayscale_non_color_compresses_to_bc4() {
    let image = DynamicImage::ImageLuma8(GrayImage::from_fn(8, 8, |x, y| {
        image::Luma([(x + y) as u8])
    }));
    let asset = processor(ImageAssetPurpose::NonColor, true, true)
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::BC4_UNORM_BLOCK);
    assert_eq!(asset.mip_count(), 4);
    assert_eq!(asset.get(0, 0).unwrap().len(), 32);
    assert_eq!(asset.get(0, 1).unwrap().len(), 8);
    assert_eq!(asset.get(0, 2).unwrap().len(), 8);
    assert_eq!(asset.get(0, 3).unwrap().len(), 8);
}

#[test]
fn grayscale_alpha_non_color_keeps_alpha() {
    let image = DynamicImage::ImageLumaA8(GrayAlphaImage::from_fn(8, 8, |x, y| {
        image::LumaA([(x + y) as u8, x as u8])
    }));
    let asset = processor(ImageAssetPurpose::NonColor, false, true)
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::BC7_UNORM_BLOCK);
}

#[test]
fn normal_rgb_compresses_to_bc5() {
    let image = DynamicImage::ImageRgb8(RgbImage::from_fn(8, 8, |x, y| {
        image::Rgb([x as u8, y as u8, 128])
    }));
    let asset = processor(ImageAssetPurpose::Normal, true, true)
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::BC5_UNORM_BLOCK);
    assert_eq!(asset.mip_count(), 4);
    assert_eq!(asset.get(0, 0).unwrap().len(), 64);
    assert_eq!(asset.get(0, 1).unwrap().len(), 16);
}

#[test]
fn hdr_rgb_compresses_to_bc6h() {
    let image = DynamicImage::ImageRgb32F(Rgb32FImage::from_fn(8, 8, |x, y| {
        image::Rgb([x as f32, y as f32, 0.5])
    }));
    let asset = processor(ImageAssetPurpose::Texture, true, true)
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::BC6H_UFLOAT_BLOCK);
    assert_eq!(asset.mip_count(), 4);
    assert_eq!(asset.get(0, 0).unwrap().len(), 64);
}

#[test]
fn hdr_rgba_with_compression_is_stored_uncompressed() {
    let image = DynamicImage::ImageRgba32F(Rgba32FImage::from_fn(8, 8, |x, y| {
        image::Rgba([x as f32, y as f32, 0.5, 1.0])
    }));
    let asset = processor(ImageAssetPurpose::Texture, false, true)
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::R16G16B16A16_SFLOAT);
    assert_eq!(asset.get(0, 0).unwrap().len(), 8 * 8 * 8);
}

#[test]
fn bc7_data_decodes_to_the_source_color() {
    let image = DynamicImage::ImageRgba8(RgbaImage::from_pixel(
        4,
        4,
        image::Rgba([200, 100, 50, 255]),
    ));
    let asset = processor(ImageAssetPurpose::Texture, false, true)
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    let decoded = decode_bc(BcFormat::Bc7, asset.get(0, 0).unwrap(), 4, 4);
    for pixel in decoded.as_chunks::<4>().0 {
        assert!((pixel[0] as i32 - 200).abs() <= 8);
        assert!((pixel[1] as i32 - 100).abs() <= 8);
        assert!((pixel[2] as i32 - 50).abs() <= 8);
        assert!((pixel[3] as i32 - 255).abs() <= 2);
    }
}

#[test]
fn bc4_data_decodes_to_the_source_value() {
    let image = DynamicImage::ImageLuma8(GrayImage::from_pixel(4, 4, image::Luma([128])));
    let asset = processor(ImageAssetPurpose::NonColor, false, true)
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    let decoded = decode_bc(BcFormat::Bc4, asset.get(0, 0).unwrap(), 4, 4);
    for pixel in decoded.as_chunks::<4>().0 {
        assert!((pixel[0] as i32 - 128).abs() <= 2);
        assert_eq!(pixel[1], 0);
        assert_eq!(pixel[2], 0);
        assert_eq!(pixel[3], 255);
    }
}

#[test]
fn bc5_data_decodes_to_the_source_channels() {
    let image = DynamicImage::ImageRgb8(RgbImage::from_pixel(4, 4, image::Rgb([128, 200, 0])));
    let asset = processor(ImageAssetPurpose::Normal, false, true)
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    let decoded = decode_bc(BcFormat::Bc5, asset.get(0, 0).unwrap(), 4, 4);
    for pixel in decoded.as_chunks::<4>().0 {
        assert!((pixel[0] as i32 - 128).abs() <= 2);
        assert!((pixel[1] as i32 - 200).abs() <= 2);
        assert_eq!(pixel[2], 0);
        assert_eq!(pixel[3], 255);
    }
}

#[test]
fn bc6h_data_decodes_to_the_source_color() {
    let image =
        DynamicImage::ImageRgb32F(Rgb32FImage::from_pixel(4, 4, image::Rgb([2.0, 0.5, 0.25])));
    let asset = processor(ImageAssetPurpose::Texture, false, true)
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    let mut decoded = vec![0f32; 4 * 4 * 4];
    decode_rgba_f32(
        BcFormat::Bc6hUf16,
        asset.get(0, 0).unwrap(),
        4,
        4,
        &mut decoded,
    )
    .unwrap();
    for pixel in decoded.as_chunks::<4>().0 {
        assert!((pixel[0] - 2.0).abs() < 0.15);
        assert!((pixel[1] - 0.5).abs() < 0.05);
        assert!((pixel[2] - 0.25).abs() < 0.05);
        assert_eq!(pixel[3], 1.0);
    }
}

#[test]
fn mips_are_off_by_default() {
    let asset = processor(ImageAssetPurpose::Texture, false, true)
        .process(Arc::new(rgba_image(8, 8).into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.mip_count(), 1);
}

#[test]
fn purpose_mips_and_compression_are_processor_parameters() {
    let asset = processor(ImageAssetPurpose::Texture, true, true)
        .process(Arc::new(rgba_image(8, 8).into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::BC7_SRGB_BLOCK);
    assert_eq!(asset.size(), ImageSize::image2d(8, 8));
    assert_eq!(asset.mip_count(), 4);
    assert_eq!(asset.get(0, 0).unwrap().len(), 64);
}

#[test]
fn compression_pads_partial_blocks() {
    let asset = processor(ImageAssetPurpose::Texture, true, true)
        .process(Arc::new(rgba_image(5, 3).into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::BC7_SRGB_BLOCK);
    assert_eq!(asset.size(), ImageSize::image2d(5, 3));
    assert_eq!(asset.mip_count(), 3);
    assert_eq!(asset.get(0, 0).unwrap().len(), 2 * 16);
    assert_eq!(asset.get(0, 1).unwrap().len(), 16);
    assert_eq!(asset.get(0, 2).unwrap().len(), 16);
}

#[test]
fn empty_image_is_rejected() {
    let error = processor(ImageAssetPurpose::Texture, false, false)
        .process(
            Arc::new(DynamicImage::ImageRgba8(RgbaImage::new(0, 0)).into()),
            &mut dependencies(),
        )
        .unwrap_err();

    assert!(matches!(error, AssetProcessingError::Empty));
}

#[test]
fn embedded_image_imports_by_name() {
    let vfs = writable_vfs();
    let data = glb(&[(Some("albedo"), png(rgba_image(4, 4)))]);
    let path = save(&vfs, "/models/thing.glb", data);

    let content = EmbeddedImageImporter::new(&vfs, "albedo")
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(content.image(0).dimensions(), (4, 4));
}

#[test]
fn embedded_image_yields_the_pixels_of_the_same_bytes() {
    let vfs = writable_vfs();
    let bytes = png(rgba_image(4, 4));
    let source = save(
        &vfs,
        "/models/thing.glb",
        glb(&[(Some("albedo"), bytes.clone())]),
    );
    let file = save(&vfs, "/textures/albedo.png", bytes);

    let embedded = EmbeddedImageImporter::new(&vfs, "albedo")
        .import(&source, &Reads::new())
        .unwrap();
    let direct = ImageImporter::new(&vfs)
        .import(&file, &Reads::new())
        .unwrap();

    assert_eq!(
        embedded.image(0).to_rgba8().into_raw(),
        direct.image(0).to_rgba8().into_raw(),
        "the embedded image does not decode to the pixels of the same bytes"
    );
}

#[test]
fn unnamed_embedded_image_imports_by_its_generated_name() {
    let vfs = writable_vfs();
    let data = glb(&[
        (Some("albedo"), png(rgba_image(4, 4))),
        (None, png(rgba_image(2, 2))),
    ]);
    let path = save(&vfs, "/models/thing.glb", data);

    let content = EmbeddedImageImporter::new(&vfs, "thing_image_1")
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(content.image(0).dimensions(), (2, 2));
}

#[test]
fn glb_numeric_name_does_not_select_by_index() {
    let vfs = writable_vfs();
    let data = glb(&[
        (Some("albedo"), png(rgba_image(4, 4))),
        (None, png(rgba_image(2, 2))),
    ]);
    let path = save(&vfs, "/models/thing.glb", data);

    let error = EmbeddedImageImporter::new(&vfs, "1")
        .import(&path, &Reads::new())
        .unwrap_err();

    assert!(matches!(error, AssetImportError::MissingData));
}

#[test]
fn glb_external_image_uri_is_resolved() {
    let vfs = writable_vfs();
    let json = r#"{"asset":{"version":"2.0"},"images":[{"name":"albedo","uri":"../textures/alb%65do.png","mimeType":"image/png"}]}"#;
    let path = save(&vfs, "/models/thing.glb", glb_container(json, &[]));
    save(&vfs, "/textures/albedo.png", png(rgba_image(4, 4)));

    let content = EmbeddedImageImporter::new(&vfs, "albedo")
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(content.image(0).dimensions(), (4, 4));
}

#[test]
fn glb_data_uri_image_is_decoded() {
    let vfs = writable_vfs();
    let encoded = base64::encode(png(rgba_image(2, 2)));
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"images":[{{"name":"albedo","uri":"data:image/png;base64,{encoded}"}}]}}"#
    );
    let path = save(&vfs, "/models/thing.glb", glb_container(&json, &[]));

    let content = EmbeddedImageImporter::new(&vfs, "albedo")
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(content.image(0).dimensions(), (2, 2));
}

#[test]
fn glb_image_view_ignores_an_unrelated_missing_buffer() {
    let vfs = writable_vfs();
    let data = png(rgba_image(4, 4));
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}},{{"byteLength":4,"uri":"geometry.bin"}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{}}}],"images":[{{"name":"albedo","bufferView":0,"mimeType":"image/png"}}]}}"#,
        data.len(),
        data.len()
    );
    let path = save(&vfs, "/models/thing.glb", glb_container(&json, &data));

    let content = EmbeddedImageImporter::new(&vfs, "albedo")
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(content.image(0).dimensions(), (4, 4));
}

#[test]
fn glb_image_view_and_data_uri_hold_the_same_bytes() {
    let vfs = writable_vfs();
    let data = png(rgba_image(4, 4));
    let encoded = base64::encode(&data);
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"name":"root"}}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{}}}],"images":[{{"name":"view","bufferView":0,"mimeType":"image/png"}},{{"name":"uri","uri":"data:image/png;base64,{encoded}"}}]}}"#,
        data.len(),
        data.len()
    );
    let path = save(&vfs, "/models/thing.glb", glb_container(&json, &data));

    let content = GeometryImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();
    let bytes = content
        .images()
        .iter()
        .map(|image| match &image.data {
            ImageData::Embedded(bytes) => bytes.clone(),
            ImageData::File(path) => panic!("image {} is the file {path:?}", image.name),
        })
        .collect::<Vec<_>>();
    assert_eq!(bytes.len(), 2);
    assert_eq!(bytes[0], data, "the view image does not carry its bytes");
    assert_eq!(
        bytes[1], data,
        "the data URI image does not carry its bytes"
    );

    for name in ["view", "uri"] {
        let image = EmbeddedImageImporter::new(&vfs, name)
            .import(&path, &Reads::new())
            .unwrap();
        assert_eq!(
            image.image(0).to_rgba8().into_raw(),
            rgba_image(4, 4).to_rgba8().into_raw(),
            "image {name} does not decode to the source pixels"
        );
    }
}

#[test]
fn glb_missing_image_is_reported() {
    let vfs = writable_vfs();
    let data = glb(&[(Some("albedo"), png(rgba_image(4, 4)))]);
    let path = save(&vfs, "/models/thing.glb", data);

    let error = EmbeddedImageImporter::new(&vfs, "normal")
        .import(&path, &Reads::new())
        .unwrap_err();

    assert!(matches!(error, AssetImportError::MissingData));
}

#[test]
fn gltf_data_uri_buffer_image_view_is_decoded() {
    let vfs = writable_vfs();
    let data = png(rgba_image(4, 4));
    let encoded = base64::encode(&data);
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{},"uri":"data:application/octet-stream;base64,{encoded}"}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{}}}],"images":[{{"name":"albedo","bufferView":0,"mimeType":"image/png"}}]}}"#,
        data.len(),
        data.len()
    );
    let path = save(&vfs, "/models/thing.gltf", json.into_bytes());

    let image = EmbeddedImageImporter::new(&vfs, "albedo")
        .import(&path, &Reads::new())
        .unwrap();

    assert_eq!(image.image(0).dimensions(), (4, 4));
}

#[test]
fn two_layer_content_cooks_to_one_two_layer_asset() {
    let first = rgba_image(8, 8);
    let second = DynamicImage::ImageRgba8(RgbaImage::from_pixel(
        8,
        8,
        image::Rgba([200, 100, 50, 255]),
    ));
    let content = ImageContent::with_layers(vec![first.clone(), second.clone()]);

    let asset = processor(ImageAssetPurpose::Texture, true, false)
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    assert_eq!(asset.layer_count(), 2);
    assert_eq!(asset.size(), ImageSize::image2d_array(8, 8, 2));
    assert_eq!(asset.mip_count(), 4);
    assert_eq!(
        asset.get(0, 0),
        Some(first.to_rgba8().into_raw().as_slice())
    );
    assert_eq!(
        asset.get(1, 0),
        Some(second.to_rgba8().into_raw().as_slice())
    );
    assert_eq!(asset.get(0, 1).unwrap().len(), 4 * 4 * 4);
    assert_eq!(asset.get(1, 1).unwrap().len(), 4 * 4 * 4);
    assert_eq!(asset.get(0, 3).unwrap().len(), 4);
    assert_eq!(asset.get(1, 3).unwrap().len(), 4);
    assert_eq!(asset.get(0, 4), None);
    assert_eq!(asset.get(2, 0), None);
}

#[test]
#[should_panic(expected = "image layer size 4x4 differs from the first layer size 8x8")]
fn a_layer_of_another_size_panics_naming_both() {
    let _ = ImageContent::with_layers(vec![rgba_image(8, 8), rgba_image(4, 4)]);
}

#[test]
#[should_panic(
    expected = "image layer color type Rgb8 differs from the first layer color type Rgba8"
)]
fn a_layer_of_another_color_type_panics_naming_both() {
    let gray = DynamicImage::ImageRgb8(RgbImage::from_pixel(8, 8, image::Rgb([1, 2, 3])));
    let _ = ImageContent::with_layers(vec![rgba_image(8, 8), gray]);
}

#[test]
fn a_float_normal_map_clamps_to_eight_bits() {
    let source = Rgb32FImage::from_fn(4, 4, |x, y| image::Rgb([x as f32, y as f32, 1.0]));

    let asset = processor(ImageAssetPurpose::Normal, false, false)
        .process(
            Arc::new(DynamicImage::ImageRgb32F(source).into()),
            &mut dependencies(),
        )
        .unwrap();

    assert_eq!(asset.format(), vk::Format::R8G8_UNORM);
    assert_eq!(asset.get(0, 0).unwrap().len(), 4 * 4 * 2);

    let compressed_source =
        Rgb32FImage::from_fn(4, 4, |x, y| image::Rgb([x as f32, y as f32, 1.0]));
    let asset = processor(ImageAssetPurpose::Normal, false, true)
        .process(
            Arc::new(DynamicImage::ImageRgb32F(compressed_source).into()),
            &mut dependencies(),
        )
        .unwrap();

    assert_eq!(asset.format(), vk::Format::BC5_UNORM_BLOCK);
    assert_eq!(asset.get(0, 0).unwrap().len(), 16);
}
