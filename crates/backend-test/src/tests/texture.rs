// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Resource Table: the slot a Texture Handle names, and the Image it reads.

use backend::{BufferDecl, BufferHandle, ComputeShader, ImageDecl, ImageHandle, ImageSize, vk};

use crate::{
    commands::{self, Commands},
    context::{Ctx, image_barrier},
    shaders,
    tests::expect_panic,
};

const SIDE: u32 = 4;
const TEXELS: usize = (SIDE * SIDE) as usize;
const CHANNELS: usize = 4;
const TEXEL_BYTES: usize = CHANNELS * std::mem::size_of::<u32>();

fn texels(base: u8) -> Vec<u8> {
    (0..TEXELS)
        .flat_map(|index| {
            let value = base.wrapping_add(index as u8);
            [value, value + 1, value + 2, value + 3]
        })
        .collect()
}

/// Creates the sampled Image that holds `bytes`, in the layout a shader reads it in.
fn uploaded_image(context: &Ctx<'_>, bytes: &[u8]) -> ImageHandle {
    let image = context
        .device
        .create_image(
            ImageDecl::new(vk::Format::R8G8B8A8_UINT, ImageSize::image2d(SIDE, SIDE))
                .sampled()
                .transfer_dst(),
        )
        .expect("a sampled Image is created");
    let upload = context.upload(bytes);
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
        let source = resolver.buffer(upload).expect("the upload Buffer is live");
        // SAFETY: `command_buffer` is recording on the device that owns `raw` and `source`,
        // the Image is in the transfer-destination layout, and `copy` outlives the call.
        unsafe {
            resolver.device().cmd_copy_buffer_to_image(
                command_buffer,
                source,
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
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        );
    });
    context.device.destroy_buffer(upload);
    image
}

/// Records one Dispatch of the fetch Pipeline into `output`.
fn fetch(context: &Ctx<'_>, pipeline: backend::ComputePipelineHandle, output: BufferHandle) {
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        let (raw, layout) = resolver
            .compute_pipeline(pipeline)
            .expect("the compute Pipeline is live");
        let size = resolver
            .buffer_size(output)
            .expect("the output Buffer is live");
        // SAFETY: `command_buffer` is recording on the device that owns `raw`.
        unsafe {
            resolver.device().cmd_bind_pipeline(
                command_buffer,
                vk::PipelineBindPoint::COMPUTE,
                raw,
            );
        }
        let info = [vk::DescriptorBufferInfo::default()
            .buffer(resolver.buffer(output).expect("the output Buffer is live"))
            .offset(0)
            .range(u64::from(size))];
        let writes = [vk::WriteDescriptorSet::default()
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .buffer_info(&info)];
        commands::bind_descriptors(
            &commands,
            resolver,
            command_buffer,
            vk::PipelineBindPoint::COMPUTE,
            layout,
            &writes,
        );
        // SAFETY: `command_buffer` is recording with the compute Pipeline bound, and the grid
        // covers the 4x4 texels the shader reads.
        unsafe { resolver.device().cmd_dispatch(command_buffer, 1, 1, 1) };
    });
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
    let first = uploaded_image(context, &texels(10));
    let second = uploaded_image(context, &texels(100));
    let texture = context
        .device
        .create_texture(first)
        .expect("the Resource Table slot is minted");
    let size = TEXELS * TEXEL_BYTES;
    let output = context
        .device
        .create_buffer(
            BufferDecl::shared(u32::try_from(size).expect("the texels fit a Buffer")).storage(),
        )
        .expect("the storage Buffer is created");
    let check = |what: &str, expected: &[u8]| {
        let words = context
            .read_bytes(output, size)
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
                    "{what}: the Resource Table returns texel {index}, channel {channel}, of the Image its handle names"
                );
            }
        }
    };
    fetch(context, pipeline, output);
    check("the first Image", &texels(10));
    context.device.update_texture(texture, second);
    fetch(context, pipeline, output);
    check("the Image the slot was updated to", &texels(100));
    context.device.destroy_texture(texture);
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_image(first);
    context.device.destroy_image(second);
    context.device.destroy_buffer(output);
}

pub fn texture_slot_refuses_a_wrong_kind_image(context: &Ctx<'_>) {
    let depth = context
        .device
        .create_image(
            ImageDecl::new(vk::Format::D32_SFLOAT, ImageSize::image2d(SIDE, SIDE))
                .depth_attachment()
                .sampled(),
        )
        .expect("a sampled depth Image is created");
    let unreadable = context
        .device
        .create_image(
            ImageDecl::new(vk::Format::R8G8B8A8_UNORM, ImageSize::image2d(SIDE, SIDE))
                .transfer_src(),
        )
        .expect("a color Image without sampled usage is created");
    let readable = uploaded_image(context, &texels(7));
    expect_panic(
        "a depth-format Image in a texture slot",
        "reads the color aspect",
        || {
            context
                .device
                .create_texture(depth)
                .expect("the Resource Table accepts a color Image");
        },
    );
    expect_panic(
        "a color Image without sampled usage in a texture slot",
        "needs a sampled Image",
        || {
            context
                .device
                .create_texture(unreadable)
                .expect("the Resource Table accepts a sampled Image");
        },
    );
    let slot = context
        .device
        .create_texture(readable)
        .expect("the Resource Table slot is minted");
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
