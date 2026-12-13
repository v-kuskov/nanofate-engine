// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the host side of an Image: the texels a Buffer carries into it, and the texels it
//! carries back out.

use backend::{ImageDecl, ImageHandle, ImageSize, vk};

use crate::context::{Ctx, image_barrier};

const SIDE: u32 = 4;

/// The texels of the test Image: a distinct RGBA8 value per texel.
fn texels() -> Vec<u8> {
    (0..SIDE * SIDE)
        .flat_map(|index| {
            let value = (index * 13) as u8;
            [value, value.wrapping_add(20), value.wrapping_add(40), 255]
        })
        .collect()
}

/// Creates an Image a Buffer can fill and a copy can read.
fn target(context: &Ctx<'_>) -> ImageHandle {
    context
        .device
        .create_image(
            ImageDecl::new(vk::Format::R8G8B8A8_UNORM, ImageSize::image2d(SIDE, SIDE))
                .sampled()
                .transfer_dst()
                .transfer_src(),
        )
        .expect("the copy Image is created")
}

pub fn copy_buffer_to_image_roundtrip(context: &Ctx<'_>) {
    let pattern = texels();
    let image = target(context);
    let upload = context.upload(&pattern);
    context.run(move |command_buffer, resolver| {
        let raw = resolver.image(image).expect("the Image is live");
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        );
        let copy = vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(vk::Extent3D::default().width(SIDE).height(SIDE).depth(1));
        // SAFETY: `command_buffer` is recording on the device that owns both objects, the Image
        // is in the transfer-destination layout, and `copy` outlives the call.
        unsafe {
            resolver.device().cmd_copy_buffer_to_image(
                command_buffer,
                resolver.buffer(upload).expect("the upload Buffer is live"),
                raw,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                std::slice::from_ref(&copy),
            );
        }
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        );
    });
    assert_eq!(
        context.read_rgba8(image, SIDE, SIDE, vk::ImageLayout::TRANSFER_SRC_OPTIMAL),
        pattern,
        "the texels a Buffer carries into an Image must come back out of it unchanged"
    );
    context.device.destroy_buffer(upload);
    context.device.destroy_image(image);
}

pub fn copy_image_to_image_region(context: &Ctx<'_>) {
    let pattern = texels();
    let source = target(context);
    let destination = target(context);
    let upload = context.upload(&pattern);
    context.run(move |command_buffer, resolver| {
        let src = resolver.image(source).expect("the source Image is live");
        let dst = resolver
            .image(destination)
            .expect("the destination Image is live");
        image_barrier(
            resolver,
            command_buffer,
            src,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        );
        image_barrier(
            resolver,
            command_buffer,
            dst,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        );
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        let clear = vk::ClearColorValue {
            float32: [0.0, 0.0, 0.0, 0.0],
        };
        // SAFETY: `command_buffer` is recording on the device that owns `dst`, the Image is in
        // the transfer-destination layout, and `range` and `clear` outlive the call.
        unsafe {
            resolver.device().cmd_clear_color_image(
                command_buffer,
                dst,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &clear,
                std::slice::from_ref(&range),
            );
        }
        // The clear wrote every texel of `dst`, and the copy below writes it again, so the two
        // writes have to be ordered.
        image_barrier(
            resolver,
            command_buffer,
            dst,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        );
        let fill = vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(vk::Extent3D::default().width(SIDE).height(SIDE).depth(1));
        // SAFETY: `command_buffer` is recording on the device that owns both Images, the source
        // Image is in the transfer-destination layout, and `fill` outlives the call.
        unsafe {
            resolver.device().cmd_copy_buffer_to_image(
                command_buffer,
                resolver.buffer(upload).expect("the upload Buffer is live"),
                src,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                std::slice::from_ref(&fill),
            );
        }
        image_barrier(
            resolver,
            command_buffer,
            src,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        );
        let region = vk::ImageCopy::default()
            .src_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .dst_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .src_offset(vk::Offset3D { x: 1, y: 1, z: 0 })
            .dst_offset(vk::Offset3D { x: 1, y: 1, z: 0 })
            .extent(vk::Extent3D::default().width(2).height(2).depth(1));
        // SAFETY: `command_buffer` is recording on the device that owns both Images, each is in
        // the layout the copy names, and `region` outlives the call.
        unsafe {
            resolver.device().cmd_copy_image(
                command_buffer,
                src,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                dst,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                std::slice::from_ref(&region),
            );
        }
        image_barrier(
            resolver,
            command_buffer,
            dst,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        );
    });
    let copied = context.read_rgba8(
        destination,
        SIDE,
        SIDE,
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
    );
    for y in 0..SIDE {
        for x in 0..SIDE {
            let offset = ((y * SIDE + x) * 4) as usize;
            let inside = (1..3).contains(&x) && (1..3).contains(&y);
            let expected = if inside {
                &pattern[offset..offset + 4]
            } else {
                &[0, 0, 0, 0]
            };
            assert_eq!(
                &copied[offset..offset + 4],
                expected,
                "a copy of a 2x2 region must reach the texel at ({x}, {y}) and no other"
            );
        }
    }
    context.device.destroy_buffer(upload);
    context.device.destroy_image(source);
    context.device.destroy_image(destination);
}
