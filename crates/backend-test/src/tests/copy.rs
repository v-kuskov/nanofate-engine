// SPDX-License-Identifier: GPL-3.0-or-later

use backend::{
    BackendError, Barrier, BufferCopy, BufferDecl, BufferHandle, Format, ImageAccess, ImageArea,
    ImageAspect, ImageCopy, ImageDecl, ImageHandle, ImageRegion, ImageSize,
};

use crate::context::Ctx;

const SIZE: usize = 4096;
const REGION: u64 = 1024;

pub fn copy_buffer_to_buffer_regions(context: &Ctx<'_>) {
    const UNTOUCHED: u8 = 0xab;
    let source = (0..SIZE)
        .map(|index| (index * 37 + 11) as u8)
        .collect::<Vec<_>>();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.write_bytes(dst, &[UNTOUCHED; SIZE]);
    let regions = [
        BufferCopy {
            src_offset: 0,
            dst_offset: 0,
            size: REGION,
        },
        BufferCopy {
            src_offset: REGION,
            dst_offset: REGION * 2,
            size: REGION,
        },
        BufferCopy {
            src_offset: REGION * 3,
            dst_offset: REGION * 3,
            size: SIZE as u64 - REGION * 3,
        },
    ];
    context.run(|command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(src, dst, &regions)
            .expect("copy_buffer_to_buffer records three regions");
    });
    let region = REGION as usize;
    let mut expected = vec![UNTOUCHED; SIZE];
    expected[..region].copy_from_slice(&source[..region]);
    expected[region * 2..region * 3].copy_from_slice(&source[region..region * 2]);
    expected[region * 3..].copy_from_slice(&source[region * 3..]);
    let arrived = context.read_bytes(dst);
    for (index, (arrived, expected)) in arrived.iter().zip(&expected).enumerate() {
        assert_eq!(
            arrived, expected,
            "a region that names a different destination offset must copy its bytes there, and byte {index} differs"
        );
    }
    assert_eq!(
        arrived.len(),
        expected.len(),
        "copy_buffer_to_buffer must fill the whole destination Buffer"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn copy_buffer_to_image_roundtrip(context: &Ctx<'_>) {
    const WIDTH: u32 = 16;
    const HEIGHT: u32 = 8;
    let image = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(WIDTH, HEIGHT))
            .transfer_src()
            .transfer_dst(),
    );
    let copy = whole_copy(ImageAspect::Color, [WIDTH, HEIGHT, 1]);
    let source = pattern((WIDTH * HEIGHT * 4) as usize, 3);
    copy_in(context, image, ImageAccess::None, &source, copy);
    let arrived = copy_out(
        context,
        image,
        ImageAccess::TransferWrite,
        Format::R8G8B8A8Unorm,
        copy,
    );
    assert_bytes("copy_buffer_to_image", &arrived, &source);
    context.device.destroy_image(image);
}

pub fn copy_image_to_image_region(context: &Ctx<'_>) {
    const SIZE: u32 = 16;
    let source = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(SIZE, SIZE))
            .transfer_src()
            .transfer_dst(),
    );
    let target = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(SIZE, SIZE))
            .transfer_src()
            .transfer_dst(),
    );
    let whole = whole_copy(ImageAspect::Color, [SIZE, SIZE, 1]);
    let source_bytes = pattern((SIZE * SIZE * 4) as usize, 5);
    let target_bytes = pattern((SIZE * SIZE * 4) as usize, 9);
    copy_in(context, source, ImageAccess::None, &source_bytes, whole);
    copy_in(context, target, ImageAccess::None, &target_bytes, whole);
    let region = ImageRegion {
        offset: [4, 2, 0],
        extent: [8, 6, 1],
        ..ImageRegion::new(0, [8, 6, 1])
    };
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[
                Barrier::image(
                    source,
                    ImageAspect::Color,
                    ImageAccess::TransferWrite,
                    ImageAccess::TransferRead,
                ),
                Barrier::image(
                    target,
                    ImageAspect::Color,
                    ImageAccess::TransferWrite,
                    ImageAccess::TransferWrite,
                ),
            ])
            .expect("the Images reach the layouts an Image copy needs");
        command_buffer
            .copy_image_to_image(source, target, &[region])
            .expect("copy_image_to_image records one sub-region");
    });
    let arrived = copy_out(
        context,
        target,
        ImageAccess::TransferWrite,
        Format::R8G8B8A8Unorm,
        whole,
    );
    let mut expected = target_bytes.clone();
    for row in 2..8u32 {
        for column in 4..12u32 {
            let start = ((row * SIZE + column) * 4) as usize;
            expected[start..start + 4].copy_from_slice(&source_bytes[start..start + 4]);
        }
    }
    assert_bytes("copy_image_to_image", &arrived, &expected);
    assert_ne!(
        expected, target_bytes,
        "the copied sub-region must differ from what the target Image held before, or the test would pass on an empty copy"
    );
    context.device.destroy_image(source);
    context.device.destroy_image(target);
}

pub fn copy_image_mips(context: &Ctx<'_>) {
    let image = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(16, 16))
            .mip_levels(2)
            .transfer_src()
            .transfer_dst(),
    );
    let base = whole_copy(ImageAspect::Color, [16, 16, 1]);
    let level_one = ImageCopy {
        mip_level: 1,
        extent: [8, 8, 1],
        ..base
    };
    let level_zero_bytes = pattern(16 * 16 * 4, 21);
    let level_one_bytes = pattern(8 * 8 * 4, 47);
    copy_in(context, image, ImageAccess::None, &level_zero_bytes, base);
    copy_in(
        context,
        image,
        ImageAccess::TransferWrite,
        &level_one_bytes,
        level_one,
    );
    let arrived_zero = copy_out(
        context,
        image,
        ImageAccess::TransferWrite,
        Format::R8G8B8A8Unorm,
        base,
    );
    let arrived_one = copy_out(
        context,
        image,
        ImageAccess::TransferRead,
        Format::R8G8B8A8Unorm,
        level_one,
    );
    assert_bytes("a copy into mip 0", &arrived_zero, &level_zero_bytes);
    assert_bytes("a copy into mip 1", &arrived_one, &level_one_bytes);
    context.device.destroy_image(image);
}

pub fn copy_image_array_layers(context: &Ctx<'_>) {
    const LAYER: u32 = 8 * 4 * 4;
    let image = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d_array(8, 4, 3))
            .transfer_src()
            .transfer_dst(),
    );
    let whole = whole_copy(ImageAspect::Color, [8, 4, 1]);
    let first_two = pattern((LAYER * 2) as usize, 13);
    let last = pattern(LAYER as usize, 61);
    copy_in(
        context,
        image,
        ImageAccess::None,
        &first_two,
        ImageCopy {
            layer_count: 2,
            ..whole
        },
    );
    copy_in(
        context,
        image,
        ImageAccess::TransferWrite,
        &last,
        ImageCopy {
            base_array_layer: 2,
            ..whole
        },
    );
    let arrived = copy_out(
        context,
        image,
        ImageAccess::TransferWrite,
        Format::R8G8B8A8Unorm,
        ImageCopy {
            layer_count: 3,
            ..whole
        },
    );
    let mut expected = first_two;
    expected.extend_from_slice(&last);
    assert_bytes("a copy into every array layer", &arrived, &expected);
    context.device.destroy_image(image);
}

pub fn copy_image_cube_faces(context: &Ctx<'_>) {
    const FACE: usize = 4 * 4 * 4;
    let image = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image_cube(4, 4))
            .transfer_src()
            .transfer_dst(),
    );
    let source = (0..6u8)
        .flat_map(|face| pattern(FACE, face.wrapping_mul(41).wrapping_add(1)))
        .collect::<Vec<_>>();
    let copy = ImageCopy {
        layer_count: 6,
        ..whole_copy(ImageAspect::Color, [4, 4, 1])
    };
    copy_in(context, image, ImageAccess::None, &source, copy);
    let arrived = copy_out(
        context,
        image,
        ImageAccess::TransferWrite,
        Format::R8G8B8A8Unorm,
        copy,
    );
    assert_bytes("a copy into all six cube faces", &arrived, &source);
    context.device.destroy_image(image);
}

pub fn copy_image_1d_and_3d(context: &Ctx<'_>) {
    let line = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image1d(32))
            .transfer_src()
            .transfer_dst(),
    );
    let line_copy = whole_copy(ImageAspect::Color, [32, 1, 1]);
    let line_bytes = pattern(32 * 4, 7);
    copy_in(context, line, ImageAccess::None, &line_bytes, line_copy);
    let arrived_line = copy_out(
        context,
        line,
        ImageAccess::TransferWrite,
        Format::R8G8B8A8Unorm,
        line_copy,
    );
    assert_bytes("a copy into a 1D Image", &arrived_line, &line_bytes);
    let volume = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image3d(4, 2, 4))
            .transfer_src()
            .transfer_dst(),
    );
    let volume_copy = whole_copy(ImageAspect::Color, [4, 2, 4]);
    let volume_bytes = pattern(4 * 2 * 4 * 4, 29);
    copy_in(
        context,
        volume,
        ImageAccess::None,
        &volume_bytes,
        volume_copy,
    );
    let arrived_volume = copy_out(
        context,
        volume,
        ImageAccess::TransferWrite,
        Format::R8G8B8A8Unorm,
        volume_copy,
    );
    assert_bytes("a copy into a 3D Image", &arrived_volume, &volume_bytes);
    context.device.destroy_image(line);
    context.device.destroy_image(volume);
}

pub fn image_area_barrier_transitions_one_layer(context: &Ctx<'_>) {
    const LAYER: u32 = 8 * 4 * 4;
    let image = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d_array(8, 4, 2))
            .transfer_src()
            .transfer_dst(),
    );
    let whole = whole_copy(ImageAspect::Color, [8, 4, 1]);
    let first = pattern(LAYER as usize, 17);
    let second = pattern(LAYER as usize, 71);
    copy_in(context, image, ImageAccess::None, &first, whole);
    let upload = context.upload(&second);
    let area = ImageArea::whole(ImageAspect::Color)
        .base_mip_level(0)
        .level_count(1)
        .base_array_layer(1)
        .layer_count(1);
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image_area(
                image,
                area,
                ImageAccess::TransferWrite,
                ImageAccess::TransferWrite,
            )])
            .expect("the barrier covers the second array layer of the Image");
        command_buffer
            .copy_buffer_to_image(
                upload,
                image,
                &[ImageCopy {
                    base_array_layer: 1,
                    ..whole
                }],
            )
            .expect("the Buffer copies into the second array layer");
    });
    let arrived = copy_out(
        context,
        image,
        ImageAccess::TransferWrite,
        Format::R8G8B8A8Unorm,
        ImageCopy {
            layer_count: 2,
            ..whole
        },
    );
    let mut expected = first;
    expected.extend_from_slice(&second);
    assert_bytes(
        "a copy into one array layer behind an area barrier",
        &arrived,
        &expected,
    );
    context.device.destroy_image(image);
    context.device.destroy_buffer(upload);
}

pub fn copy_depth_image_to_buffer(context: &Ctx<'_>) {
    const WIDTH: u32 = 8;
    const HEIGHT: u32 = 4;
    let image = create_image(
        context,
        ImageDecl::new(Format::Depth32Float, ImageSize::image2d(WIDTH, HEIGHT))
            .depth_attachment()
            .transfer_src()
            .transfer_dst(),
    );
    let values = (0..WIDTH * HEIGHT)
        .map(|index| index as f32 * 0.5 + 0.25)
        .collect::<Vec<_>>();
    let bytes = values
        .iter()
        .flat_map(|value| value.to_ne_bytes())
        .collect::<Vec<_>>();
    let copy = whole_copy(ImageAspect::Depth, [WIDTH, HEIGHT, 1]);
    copy_in(context, image, ImageAccess::None, &bytes, copy);
    let arrived = copy_out(
        context,
        image,
        ImageAccess::TransferWrite,
        Format::Depth32Float,
        copy,
    );
    let arrived_values = arrived
        .as_chunks::<4>()
        .0
        .iter()
        .map(|value| f32::from_ne_bytes(*value))
        .collect::<Vec<_>>();
    assert_eq!(
        arrived_values.len(),
        values.len(),
        "a depth copy must write one Depth32Float value per texel"
    );
    for (index, (arrived, expected)) in arrived_values.iter().zip(&values).enumerate() {
        assert_eq!(
            arrived, expected,
            "a depth copy must copy the Depth32Float value at index {index} unchanged"
        );
    }
    context.device.destroy_image(image);
}

pub fn copy_invalid_handles_error(context: &Ctx<'_>) {
    let live_buffer = context
        .device
        .create_buffer(BufferDecl::upload(16).transfer_src().transfer_dst())
        .expect("the live Buffer is created");
    let live_image = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(4, 4))
            .transfer_src()
            .transfer_dst(),
    );
    let dead_buffer = context
        .device
        .create_buffer(BufferDecl::device(16).transfer_src().transfer_dst())
        .expect("the Buffer the test invalidates is created");
    let dead_image = create_image(
        context,
        ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(4, 4))
            .transfer_src()
            .transfer_dst(),
    );
    context.device.destroy_buffer(dead_buffer);
    context.device.destroy_image(dead_image);
    context.pump();
    context.run(|command_buffer| {
        assert_invalid_buffer(
            command_buffer.copy_buffer_to_buffer(dead_buffer, live_buffer, &[]),
            dead_buffer,
            "copy_buffer_to_buffer must report an invalid source Buffer",
        );
        assert_invalid_buffer(
            command_buffer.copy_buffer_to_buffer(live_buffer, dead_buffer, &[]),
            dead_buffer,
            "copy_buffer_to_buffer must report an invalid destination Buffer",
        );
        assert_invalid_buffer(
            command_buffer.copy_buffer_to_image(dead_buffer, live_image, &[]),
            dead_buffer,
            "copy_buffer_to_image must report an invalid source Buffer",
        );
        assert_invalid_image(
            command_buffer.copy_buffer_to_image(live_buffer, dead_image, &[]),
            dead_image,
            "copy_buffer_to_image must report an invalid destination Image",
        );
        assert_invalid_image(
            command_buffer.copy_image_to_buffer(dead_image, live_buffer, &[]),
            dead_image,
            "copy_image_to_buffer must report an invalid source Image",
        );
        assert_invalid_buffer(
            command_buffer.copy_image_to_buffer(live_image, dead_buffer, &[]),
            dead_buffer,
            "copy_image_to_buffer must report an invalid destination Buffer",
        );
        assert_invalid_image(
            command_buffer.copy_image_to_image(dead_image, live_image, &[]),
            dead_image,
            "copy_image_to_image must report an invalid source Image",
        );
        assert_invalid_image(
            command_buffer.copy_image_to_image(live_image, dead_image, &[]),
            dead_image,
            "copy_image_to_image must report an invalid destination Image",
        );
    });
    context.device.destroy_buffer(live_buffer);
    context.device.destroy_image(live_image);
}

fn assert_invalid_buffer(result: Result<(), BackendError>, handle: BufferHandle, what: &str) {
    match result {
        Err(BackendError::InvalidBufferHandle(reported)) => {
            assert_eq!(reported, handle, "{what} with the handle it was given");
        }
        Err(other) => panic!("{what}, not {other:?}"),
        Ok(()) => panic!("{what}"),
    }
}

fn assert_invalid_image(result: Result<(), BackendError>, handle: ImageHandle, what: &str) {
    match result {
        Err(BackendError::InvalidImageHandle(reported)) => {
            assert_eq!(reported, handle, "{what} with the handle it was given");
        }
        Err(other) => panic!("{what}, not {other:?}"),
        Ok(()) => panic!("{what}"),
    }
}

fn create_image(context: &Ctx<'_>, decl: ImageDecl<'_>) -> ImageHandle {
    context
        .device
        .create_image(decl)
        .expect("the Image is created")
}

pub(crate) fn whole_copy(aspect: ImageAspect, extent: [u32; 3]) -> ImageCopy {
    ImageCopy {
        buffer_offset: 0,
        buffer_row_length: None,
        buffer_image_height: None,
        aspect,
        mip_level: 0,
        base_array_layer: 0,
        layer_count: 1,
        offset: [0, 0, 0],
        extent,
    }
}

pub(crate) fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|index| {
            (index as u32)
                .wrapping_mul(2_654_435_761)
                .wrapping_add(u32::from(seed)) as u8
        })
        .collect()
}

pub(crate) fn texel_size(format: Format) -> u32 {
    match format {
        Format::R8G8B8A8Unorm | Format::R32Sfloat | Format::Depth32Float => 4,
        other => panic!("the copy tests cover 4-byte texel formats, not {other:?}"),
    }
}

fn extent_volume(extent: [u32; 3]) -> u64 {
    u64::from(extent[0]) * u64::from(extent[1]) * u64::from(extent[2])
}

pub(crate) fn copy_in(
    context: &Ctx<'_>,
    image: ImageHandle,
    from: ImageAccess,
    bytes: &[u8],
    copy: ImageCopy,
) {
    let buffer = context.upload(bytes);
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                copy.aspect,
                from,
                ImageAccess::TransferWrite,
            )])
            .expect("the Image reaches transfer-destination layout");
        command_buffer
            .copy_buffer_to_image(buffer, image, &[copy])
            .expect("the Buffer copies into the Image");
    });
    context.device.destroy_buffer(buffer);
}

pub(crate) fn copy_out(
    context: &Ctx<'_>,
    image: ImageHandle,
    from: ImageAccess,
    format: Format,
    copy: ImageCopy,
) -> Vec<u8> {
    let size = (u64::from(copy.layer_count)
        * extent_volume(copy.extent)
        * u64::from(texel_size(format))) as usize;
    let buffer = context.download(size);
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                copy.aspect,
                from,
                ImageAccess::TransferRead,
            )])
            .expect("the Image reaches transfer-source layout");
        command_buffer
            .copy_image_to_buffer(image, buffer, &[copy])
            .expect("the Image copies into the download Buffer");
    });
    let bytes = context.read_bytes(buffer);
    context.device.destroy_buffer(buffer);
    bytes
}

pub(crate) fn assert_bytes(what: &str, arrived: &[u8], expected: &[u8]) {
    assert_eq!(
        arrived.len(),
        expected.len(),
        "{what} must copy every byte of the region"
    );
    for (index, (arrived, expected)) in arrived.iter().zip(expected).enumerate() {
        assert_eq!(
            arrived, expected,
            "{what} must copy every byte, and byte {index} differs"
        );
    }
}
