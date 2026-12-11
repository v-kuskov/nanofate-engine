// SPDX-License-Identifier: GPL-3.0-or-later

use std::mem::size_of;

use crate::shaders::Stage;
use backend::{
    Barrier, BufferAccess, BufferDecl, BufferSlice, ComputeShader, Descriptor, Format, ImageAccess,
    ImageAspect, ImageDecl, ImageSize, SamplerDecl,
};

use crate::{
    context::Ctx,
    shaders,
    tests::copy::{assert_bytes, copy_in, copy_out, pattern, whole_copy},
    tests::expect_panic,
};

const COUNT: usize = 256;
const WIDTH: u32 = 8;
const HEIGHT: u32 = 8;

pub fn barrier_repeated_image_subresource_panics(context: &Ctx<'_>) {
    let image = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(WIDTH, HEIGHT))
                .color_attachment()
                .sampled(),
        )
        .expect("the color Image is created");
    let buffer = context
        .device
        .create_buffer(
            BufferDecl::device(COUNT as u32)
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the Buffer is created");
    let slice = BufferSlice {
        buffer,
        offset: 0,
        size: COUNT as u32,
    };
    let command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens");
    expect_panic(
        "a batch that names one Image subresource twice",
        "one Image subresource twice",
        || {
            drop(command_buffer.barrier(&[
                Barrier::image(
                    image,
                    ImageAspect::Color,
                    ImageAccess::None,
                    ImageAccess::TransferWrite,
                ),
                Barrier::image(
                    image,
                    ImageAspect::Color,
                    ImageAccess::TransferWrite,
                    ImageAccess::SampledComputeShaderRead,
                ),
            ]));
        },
    );
    command_buffer
        .barrier(&[
            Barrier::buffer(
                slice,
                BufferAccess::TransferWrite,
                BufferAccess::TransferRead,
            ),
            Barrier::buffer(
                slice,
                BufferAccess::TransferWrite,
                BufferAccess::TransferRead,
            ),
        ])
        .expect("a batch accepts one Buffer region named twice");
    drop(command_buffer);
    context.device.destroy_buffer(buffer);
    context.device.destroy_image(image);
}

pub fn barrier_buffer_read_write_transition(context: &Ctx<'_>) {
    let bytes = COUNT * size_of::<u32>();
    let data = context
        .device
        .create_buffer(
            BufferDecl::shared(bytes as u32)
                .storage()
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the written storage Buffer is created");
    let result = context
        .device
        .create_buffer(
            BufferDecl::shared(bytes as u32)
                .storage()
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the read storage Buffer is created");
    let writer = create_pipeline(
        context,
        shaders::copy::WRITE_PATTERN,
        "barrier_buffer_read_write_transition write",
    );
    let reader = create_pipeline(
        context,
        shaders::copy::TRANSFORM_PATTERN,
        "barrier_buffer_read_write_transition read",
    );
    let data_slice = BufferSlice {
        buffer: data,
        offset: 0,
        size: bytes as u32,
    };
    let result_slice = BufferSlice {
        buffer: result,
        offset: 0,
        size: bytes as u32,
    };
    context.run(|command_buffer| {
        {
            let dispatches = command_buffer
                .bind_compute(writer, &[Descriptor::StorageBuffer(data_slice)])
                .expect("the writing Pipeline binds the storage Buffer");
            dispatches.dispatch([COUNT as u32, 1, 1]);
        }
        command_buffer
            .barrier(&[Barrier::buffer(
                data_slice,
                BufferAccess::ComputeStorageWrite,
                BufferAccess::ComputeStorageRead,
            )])
            .expect("the storage Buffer reaches the read usage the second Dispatch needs");
        {
            let dispatches = command_buffer
                .bind_compute(
                    reader,
                    &[
                        Descriptor::StorageBuffer(data_slice),
                        Descriptor::StorageBuffer(result_slice),
                    ],
                )
                .expect("the reading Pipeline binds both storage Buffers");
            dispatches.dispatch([COUNT as u32, 1, 1]);
        }
    });
    let written = context.read_bytes(result);
    let values = written
        .as_chunks::<4>()
        .0
        .iter()
        .map(|value| u32::from_ne_bytes(*value))
        .collect::<Vec<_>>();
    assert_eq!(
        values.len(),
        COUNT,
        "the read Dispatch must write one storage Buffer element per invocation"
    );
    for (index, value) in values.iter().enumerate() {
        assert_eq!(
            *value,
            (index as u32 * 3 + 1) * 2 + 7,
            "the barrier must order the writing Dispatch before the reading one, and value {index} differs"
        );
    }
    context.device.destroy_compute_pipeline(writer);
    context.device.destroy_compute_pipeline(reader);
    context.device.destroy_buffer(data);
    context.device.destroy_buffer(result);
}

pub fn barrier_image_transfer_to_sampled_roundtrip(context: &Ctx<'_>) {
    let source = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(WIDTH, HEIGHT))
                .sampled()
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the sampled Image is created");
    let target = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(WIDTH, HEIGHT))
                .storage()
                .transfer_src(),
        )
        .expect("the storage Image is created");
    let copy = whole_copy(ImageAspect::Color, [WIDTH, HEIGHT, 1]);
    let source_bytes = pattern((WIDTH * HEIGHT * 4) as usize, 71);
    copy_in(context, source, ImageAccess::None, &source_bytes, copy);
    let pipeline = create_pipeline(
        context,
        shaders::copy::SAMPLE_TO_IMAGE,
        "barrier_image_transfer_to_sampled_roundtrip",
    );
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[
                Barrier::image(
                    source,
                    ImageAspect::Color,
                    ImageAccess::TransferWrite,
                    ImageAccess::SampledComputeShaderRead,
                ),
                Barrier::image(
                    target,
                    ImageAspect::Color,
                    ImageAccess::None,
                    ImageAccess::ComputeShaderWrite,
                ),
            ])
            .expect("the sampled Image reaches shader-read layout and the storage Image reaches general layout");
        let dispatches = command_buffer
            .bind_compute(
                pipeline,
                &[
                    Descriptor::CombinedColorImageSampler(source, SamplerDecl::nearest()),
                    Descriptor::StorageImage(target),
                ],
            )
            .expect("the sampling Pipeline binds both Images");
        dispatches.dispatch([WIDTH, HEIGHT, 1]);
    });
    let arrived = copy_out(
        context,
        target,
        ImageAccess::ComputeShaderWrite,
        Format::R8G8B8A8Unorm,
        copy,
    );
    assert_bytes(
        "a Dispatch that samples an Image a transfer wrote",
        &arrived,
        &source_bytes,
    );
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_image(source);
    context.device.destroy_image(target);
}

pub fn barrier_read_read_keeps_contents(context: &Ctx<'_>) {
    let bytes = WIDTH * HEIGHT * 4;
    let source = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(WIDTH, HEIGHT))
                .sampled()
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the sampled Image is created");
    let first = context
        .device
        .create_buffer(
            BufferDecl::shared(bytes)
                .storage()
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the first output Buffer is created");
    let second = context
        .device
        .create_buffer(
            BufferDecl::shared(bytes)
                .storage()
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the second output Buffer is created");
    let copy = whole_copy(ImageAspect::Color, [WIDTH, HEIGHT, 1]);
    let source_bytes = pattern(bytes as usize, 103);
    copy_in(context, source, ImageAccess::None, &source_bytes, copy);
    let pipeline = create_pipeline(
        context,
        shaders::copy::SAMPLE_TO_BUFFER,
        "barrier_read_read_is_elided",
    );
    let first_slice = BufferSlice {
        buffer: first,
        offset: 0,
        size: bytes,
    };
    let second_slice = BufferSlice {
        buffer: second,
        offset: 0,
        size: bytes,
    };
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                source,
                ImageAspect::Color,
                ImageAccess::TransferWrite,
                ImageAccess::SampledComputeShaderRead,
            )])
            .expect("the Image reaches shader-read layout");
        {
            let dispatches = command_buffer
                .bind_compute(
                    pipeline,
                    &[
                        Descriptor::CombinedColorImageSampler(source, SamplerDecl::nearest()),
                        Descriptor::StorageBuffer(first_slice),
                    ],
                )
                .expect("the sampling Pipeline binds the first output Buffer");
            dispatches.dispatch([WIDTH, HEIGHT, 1]);
        }
        command_buffer
            .barrier(&[Barrier::image(
                source,
                ImageAspect::Color,
                ImageAccess::SampledComputeShaderRead,
                ImageAccess::SampledComputeShaderRead,
            )])
            .expect(
                "a second read-only barrier needs no transition and must keep the Image readable",
            );
        {
            let dispatches = command_buffer
                .bind_compute(
                    pipeline,
                    &[
                        Descriptor::CombinedColorImageSampler(source, SamplerDecl::nearest()),
                        Descriptor::StorageBuffer(second_slice),
                    ],
                )
                .expect("the sampling Pipeline binds the second output Buffer");
            dispatches.dispatch([WIDTH, HEIGHT, 1]);
        }
    });
    let expected = source_bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|texel| u32::from_le_bytes(*texel))
        .collect::<Vec<_>>();
    for (name, buffer) in [("first", first), ("second", second)] {
        let read = context.read_bytes(buffer);
        let values = read
            .as_chunks::<4>()
            .0
            .iter()
            .map(|value| u32::from_ne_bytes(*value))
            .collect::<Vec<_>>();
        assert_eq!(
            values, expected,
            "the {name} Dispatch must sample the Image unchanged, because the read-only barrier between the two reads changes nothing"
        );
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(first);
    context.device.destroy_buffer(second);
    context.device.destroy_image(source);
}

fn create_pipeline(context: &Ctx<'_>, source: &str, name: &str) -> backend::ComputePipelineHandle {
    let code = shaders::compile(source, Stage::Compute, name);
    context
        .device
        .create_compute_pipeline(ComputeShader::new(&code))
        .expect("the compute Pipeline is created")
}
