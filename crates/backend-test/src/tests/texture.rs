// SPDX-License-Identifier: GPL-3.0-or-later

use std::mem::size_of;

use backend::{
    Barrier, BufferDecl, BufferSlice, ComputeShader, Descriptor, Format, ImageAccess, ImageAspect,
    ImageCopy, ImageDecl, ImageHandle, ImageSize,
};

use crate::{context::Ctx, shaders, tests::expect_panic};

const SIDE: u32 = 4;
const TEXELS: usize = (SIDE * SIDE) as usize;
const CHANNELS: usize = 4;

fn texels(base: u8) -> Vec<u8> {
    (0..TEXELS)
        .flat_map(|index| {
            let value = base.wrapping_add(index as u8);
            [value, value + 1, value + 2, value + 3]
        })
        .collect()
}

fn image(context: &Ctx<'_>, bytes: &[u8]) -> ImageHandle {
    let image = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Uint, ImageSize::image2d(SIDE, SIDE))
                .sampled()
                .transfer_dst(),
        )
        .expect("a sampled Image is created");
    let upload = context.upload(bytes);
    let copy = ImageCopy::whole_mip(ImageAspect::Color, [SIDE, SIDE, 1]);
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::TransferWrite,
            )])
            .expect("the Image reaches transfer-destination layout");
        command_buffer
            .copy_buffer_to_image(upload, image, &[copy])
            .expect("the texels copy into the Image");
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::TransferWrite,
                ImageAccess::SampledComputeShaderRead,
            )])
            .expect("the Image reaches shader-read-only layout");
    });
    context.device.destroy_buffer(upload);
    image
}

pub fn texture_slot_refuses_a_wrong_kind_image(context: &Ctx<'_>) {
    let depth = context
        .device
        .create_image(
            ImageDecl::new(Format::Depth32Float, ImageSize::image2d(SIDE, SIDE))
                .depth_attachment()
                .sampled(),
        )
        .expect("a sampled depth Image is created");
    let unreadable = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(SIDE, SIDE)).transfer_src(),
        )
        .expect("a color Image without sampled usage is created");
    let readable = image(context, &texels(7));
    expect_panic(
        "a depth-format Image in a texture slot",
        "reads the color aspect",
        || {
            context.device.create_texture(depth);
        },
    );
    expect_panic(
        "a color Image without sampled usage in a texture slot",
        "needs a sampled Image",
        || {
            context.device.create_texture(unreadable);
        },
    );
    let slot = context.device.create_texture(readable);
    expect_panic(
        "an update of a texture slot to a depth-format Image",
        "reads the color aspect",
        || context.device.update_texture(slot, depth),
    );
    context.device.destroy_texture(slot);
    for image in [depth, unreadable, readable] {
        context.device.destroy_image(image);
    }
}

pub fn texture_resource_table_returns_the_image_it_names(context: &Ctx<'_>) {
    let code = shaders::compile(
        shaders::texture::FETCH_TEXELS,
        shaders::Stage::Compute,
        "texture_resource_table_returns_the_image_it_names",
    );
    let pipeline = context
        .device
        .create_compute_pipeline(ComputeShader::new(&code))
        .expect("the compute Pipeline is created");
    let first = image(context, &texels(10));
    let second = image(context, &texels(100));
    let texture = context.device.create_texture(first);
    let size = TEXELS * CHANNELS * size_of::<u32>();
    let output = context
        .device
        .create_buffer(BufferDecl::shared(size as u32).storage())
        .expect("the storage Buffer is created");
    let fetch = |expected: &[u8]| {
        context.run(|command_buffer| {
            let dispatches = command_buffer
                .bind_compute(
                    pipeline,
                    &[Descriptor::StorageBuffer(BufferSlice::whole(
                        output,
                        size as u32,
                    ))],
                )
                .expect("the compute Pipeline binds its storage Buffer");
            dispatches.dispatch([1, 1, 1]);
        });
        let words = context
            .read_bytes(output)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| u32::from_ne_bytes(*word))
            .collect::<Vec<_>>();
        for index in 0..TEXELS {
            for channel in 0..CHANNELS {
                assert_eq!(
                    words[index * CHANNELS + channel],
                    u32::from(expected[index * CHANNELS + channel]),
                    "the Resource Table returns texel {index}, channel {channel}, of the Image its \
                     handle names"
                );
            }
        }
    };
    fetch(&texels(10));
    context.device.update_texture(texture, second);
    fetch(&texels(100));
    context.device.destroy_texture(texture);
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_image(first);
    context.device.destroy_image(second);
    context.device.destroy_buffer(output);
    context.pump();
}
