// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    mem::size_of,
    panic::{AssertUnwindSafe, catch_unwind},
};

use crate::shaders::Stage;
use backend::{
    BackendError, Barrier, BufferCopy, BufferDecl, BufferHandle, BufferSlice,
    ComputePipelineHandle, ComputeShader, Descriptor, Format, ImageAccess, ImageAspect, ImageCopy,
    ImageDecl, ImageSize, SamplerDecl,
};

use crate::{context::Ctx, gold, shaders};

const COUNT: usize = 256;
const WORKGROUP: u32 = 64;
const SENTINEL: u32 = 0xDEAD_BEEF;
const TEXELS: u32 = 16;
const SIDE: u32 = 4;

fn pipeline(context: &Ctx<'_>, source: &str, name: &str) -> ComputePipelineHandle {
    let code = shaders::compile(source, Stage::Compute, name);
    context
        .device
        .create_compute_pipeline(ComputeShader::new(&code))
        .expect("the compute Pipeline is created")
}

fn storage_buffer(context: &Ctx<'_>, size: usize) -> BufferHandle {
    context
        .device
        .create_buffer(
            BufferDecl::shared(size as u32)
                .storage()
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the storage Buffer is created")
}

fn slice(buffer: BufferHandle, size: usize) -> BufferSlice {
    BufferSlice {
        buffer,
        offset: 0,
        size: size as u32,
    }
}

fn read_values(context: &Ctx<'_>, buffer: BufferHandle) -> Vec<u32> {
    context
        .read_bytes(buffer)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|value| u32::from_ne_bytes(*value))
        .collect()
}

fn sentinel_bytes(count: usize) -> Vec<u8> {
    (0..count).flat_map(|_| SENTINEL.to_ne_bytes()).collect()
}

fn dispatch_pattern(
    context: &Ctx<'_>,
    pipeline: ComputePipelineHandle,
    target: BufferHandle,
    grid: [u32; 3],
) {
    let size = context
        .device
        .buffer_size(target)
        .expect("the storage Buffer is live") as usize;
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(pipeline, &[Descriptor::StorageBuffer(slice(target, size))])
            .expect("the compute Pipeline binds its storage Buffer");
        dispatches.dispatch(grid);
    });
}

fn texel(x: u32, y: u32) -> [u8; 4] {
    [(20 + 60 * x) as u8, (20 + 60 * y) as u8, 40, 255]
}

pub fn compute_pipeline_create_and_destroy(context: &Ctx<'_>) {
    let bytes = COUNT * size_of::<u32>();
    let target = storage_buffer(context, bytes);
    context.write_bytes(target, &sentinel_bytes(COUNT));
    let first = pipeline(
        context,
        shaders::compute::WRITE_PATTERN,
        "compute_pipeline_create_and_destroy",
    );
    dispatch_pattern(context, first, target, [COUNT as u32, 1, 1]);
    assert_eq!(
        read_values(context, target)[1],
        10,
        "a live compute Pipeline dispatches the work its shader describes"
    );

    let survivor = pipeline(
        context,
        shaders::compute::WRITE_PATTERN,
        "compute_pipeline_create_and_destroy",
    );
    context.device.destroy_compute_pipeline(first);
    context.pump();

    context.write_bytes(target, &sentinel_bytes(COUNT));
    dispatch_pattern(context, survivor, target, [COUNT as u32, 1, 1]);
    let values = read_values(context, target);
    for (index, value) in values.iter().enumerate() {
        assert_eq!(
            *value,
            index as u32 * 7 + 3,
            "destroying one Pipeline leaves the other live, and that Pipeline dispatches, but value {index} differs"
        );
    }

    context.device.destroy_compute_pipeline(survivor);
    context.device.destroy_compute_pipeline(survivor);
    context.device.destroy_buffer(target);
    context.pump();
}

pub fn compute_dispatch_writes_storage_buffer(context: &Ctx<'_>) {
    let code = shaders::compile(
        shaders::compute::WRITE_PATTERN,
        Stage::Compute,
        "compute_dispatch_writes_storage_buffer",
    );
    let pipeline = context
        .device
        .create_compute_pipeline(ComputeShader::new(&code))
        .expect("the compute Pipeline is created");
    let bytes = COUNT * size_of::<u32>();
    let target = context
        .device
        .create_buffer(
            BufferDecl::shared(bytes as u32)
                .storage()
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the storage Buffer is created");
    let slice = BufferSlice {
        buffer: target,
        offset: 0,
        size: bytes as u32,
    };
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(pipeline, &[Descriptor::StorageBuffer(slice)])
            .expect("the compute Pipeline binds its storage Buffer");
        dispatches.dispatch([COUNT as u32, 1, 1]);
    });
    let written = context.read_bytes(target);
    let values = written
        .as_chunks::<4>()
        .0
        .iter()
        .map(|value| u32::from_ne_bytes(*value))
        .collect::<Vec<_>>();
    for (index, value) in values.iter().enumerate() {
        assert_eq!(
            *value,
            index as u32 * 7 + 3,
            "the dispatch writes index * 7 + 3 at every invocation, and value {index} differs"
        );
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
}

pub fn compute_dispatch_rounds_up_workgroups(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::WRITE_PATTERN,
        "compute_dispatch_rounds_up_workgroups",
    );
    let bytes = COUNT * size_of::<u32>();
    let target = storage_buffer(context, bytes);
    context.write_bytes(target, &sentinel_bytes(COUNT));

    let invocations = 130u32;
    let covered = invocations.div_ceil(WORKGROUP) as usize * WORKGROUP as usize;
    dispatch_pattern(context, pipeline, target, [invocations, 1, 1]);

    let values = read_values(context, target);
    for (index, value) in values.iter().enumerate().take(covered) {
        assert_eq!(
            *value,
            index as u32 * 7 + 3,
            "a grid of {invocations} invocations rounds up to {covered} invocations, so index {index} is written"
        );
    }
    for (index, value) in values.iter().enumerate().skip(covered) {
        assert_eq!(
            *value, SENTINEL,
            "a grid of {invocations} invocations runs no invocation past {covered}, so index {index} keeps the sentinel"
        );
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
}

pub fn compute_dispatch_indirect(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::WRITE_PATTERN,
        "compute_dispatch_indirect",
    );
    let bytes = COUNT * size_of::<u32>();
    let target = storage_buffer(context, bytes);
    context.write_bytes(target, &sentinel_bytes(COUNT));

    let arguments_size = size_of::<u32>() * 3;
    let arguments = context
        .device
        .create_buffer(
            BufferDecl::device(arguments_size as u32)
                .indirect()
                .transfer_dst(),
        )
        .expect("the indirect arguments Buffer is created");
    let grid = [2u32, 1, 1];
    let upload = context.upload(
        &grid
            .iter()
            .flat_map(|value| value.to_ne_bytes())
            .collect::<Vec<u8>>(),
    );
    context.run(|command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(
                upload,
                arguments,
                &[BufferCopy {
                    src_offset: 0,
                    dst_offset: 0,
                    size: arguments_size as u64,
                }],
            )
            .expect("the indirect arguments copy into the device Buffer");
    });

    let covered = grid[0] as usize * WORKGROUP as usize;
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(pipeline, &[Descriptor::StorageBuffer(slice(target, bytes))])
            .expect("the compute Pipeline binds its storage Buffer");
        dispatches
            .dispatch_indirect(slice(arguments, arguments_size))
            .expect("the indirect Dispatch reads one grid from its arguments Buffer");
    });

    let values = read_values(context, target);
    for (index, value) in values.iter().enumerate().take(covered) {
        assert_eq!(
            *value,
            index as u32 * 7 + 3,
            "the Dispatch runs the two workgroups its arguments Buffer names, so index {index} is written"
        );
    }
    for (index, value) in values.iter().enumerate().skip(covered) {
        assert_eq!(
            *value, SENTINEL,
            "the Dispatch runs only the two workgroups its arguments Buffer names, so index {index} keeps the sentinel"
        );
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
    context.device.destroy_buffer(arguments);
    context.device.destroy_buffer(upload);
}

pub fn compute_dispatch_grid_limit_panics(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::SINGLE_INVOCATION,
        "compute_dispatch_grid_limit_panics",
    );
    let bytes = COUNT * size_of::<u32>();
    let target = storage_buffer(context, bytes);
    let limit = context.limits.max_compute_grid[0];
    let invocations = limit.saturating_add(1);
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let mut command_buffer = context
            .device
            .command_buffer()
            .expect("a Command Buffer opens");
        let dispatches = command_buffer
            .bind_compute(pipeline, &[Descriptor::StorageBuffer(slice(target, bytes))])
            .expect("the compute Pipeline binds its storage Buffer");
        dispatches.dispatch([invocations, 1, 1]);
    }));
    assert!(
        outcome.is_err(),
        "a Dispatch over {invocations} invocations starts more than the {limit} workgroups max_compute_grid[0] allows, so it must panic"
    );
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
}

pub fn compute_uniform_buffer_read(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::UNIFORM_PARAMS,
        "compute_uniform_buffer_read",
    );
    let base = 5u32;
    let scale = 3u32;
    let params = context
        .device
        .create_buffer(BufferDecl::shared(16).uniform())
        .expect("the uniform Buffer is created");
    let mut written = [0u8; 16];
    written[..4].copy_from_slice(&base.to_ne_bytes());
    written[4..8].copy_from_slice(&scale.to_ne_bytes());
    context.write_bytes(params, &written);

    let bytes = COUNT * size_of::<u32>();
    let target = storage_buffer(context, bytes);
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(
                pipeline,
                &[
                    Descriptor::UniformBuffer(slice(params, 16)),
                    Descriptor::StorageBuffer(slice(target, bytes)),
                ],
            )
            .expect("the compute Pipeline binds its uniform and storage Buffers");
        dispatches.dispatch([COUNT as u32, 1, 1]);
    });

    let values = read_values(context, target);
    for (index, value) in values.iter().enumerate() {
        assert_eq!(
            *value,
            base + index as u32 * scale,
            "a UniformBuffer Descriptor reads the values the host wrote, so index {index} is base + index * scale"
        );
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(params);
    context.device.destroy_buffer(target);
}

pub fn compute_sampled_image_read(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::SAMPLED_IMAGE,
        "compute_sampled_image_read",
    );
    let image = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(SIDE, SIDE))
                .sampled()
                .transfer_dst(),
        )
        .expect("the sampled Image is created");
    let pixels = (0..TEXELS)
        .flat_map(|index| texel(index % SIDE, index / SIDE))
        .collect::<Vec<u8>>();
    let upload = context.upload(&pixels);
    let copy = ImageCopy {
        buffer_offset: 0,
        buffer_row_length: None,
        buffer_image_height: None,
        aspect: ImageAspect::Color,
        mip_level: 0,
        base_array_layer: 0,
        layer_count: 1,
        offset: [0, 0, 0],
        extent: [SIDE, SIDE, 1],
    };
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

    let samples = 53;
    let bytes = 64 * size_of::<u32>();
    let output = storage_buffer(context, bytes);
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(
                pipeline,
                &[
                    Descriptor::CombinedColorImageSampler(image, SamplerDecl::nearest()),
                    Descriptor::CombinedColorImageSampler(image, SamplerDecl::linear()),
                    Descriptor::CombinedColorImageSampler(image, SamplerDecl::nearest().repeat()),
                    Descriptor::CombinedColorImageSampler(image, SamplerDecl::nearest().clamp()),
                    Descriptor::CombinedColorImageSampler(
                        image,
                        SamplerDecl::nearest().clamp_to_border(),
                    ),
                    Descriptor::Sampler(SamplerDecl::nearest()),
                    Descriptor::SampledColorImage(image),
                    Descriptor::StorageBuffer(slice(output, bytes)),
                ],
            )
            .expect("the compute Pipeline binds its samplers, images and storage Buffer");
        dispatches.dispatch([samples, 1, 1]);
    });

    let values = read_values(context, output);
    let mut expected = Vec::new();
    for index in 0..TEXELS {
        expected.push((
            index,
            texel(index % SIDE, index / SIDE),
            0u8,
            "a CombinedColorImageSampler with nearest filtering returns the texel a centre uv names",
        ));
    }
    for index in 0..TEXELS {
        expected.push((
            TEXELS + index,
            texel(index % SIDE, index / SIDE),
            0u8,
            "a CombinedColorImageSampler with linear filtering returns the texel a centre uv names",
        ));
    }
    for index in 0..TEXELS {
        expected.push((
            2 * TEXELS + index,
            texel(index % SIDE, index / SIDE),
            0u8,
            "a Sampler and a SampledColorImage bound separately return the texel a centre uv names",
        ));
    }
    expected.push((
        48,
        texel(3, 0),
        0,
        "repeat wraps a u below the Image to its last column",
    ));
    expected.push((
        49,
        texel(0, 0),
        0,
        "clamp holds the first column for a u below the Image",
    ));
    expected.push((
        50,
        [0, 0, 0, 0],
        0,
        "clamp_to_border reads the border colour for a u outside the Image",
    ));
    expected.push((
        51,
        texel(0, 0),
        0,
        "repeat wraps a u above the Image to its first column",
    ));
    expected.push((
        52,
        [110, 110, 40, 255],
        1,
        "linear filtering halfway between two texels averages them",
    ));
    for (index, colour, tolerance, message) in expected {
        let channels = values[index as usize].to_le_bytes();
        for channel in 0..4 {
            assert!(
                channels[channel].abs_diff(colour[channel]) <= tolerance,
                "{message}: sample {index} channel {channel} is {} but the Image holds {}",
                channels[channel],
                colour[channel]
            );
        }
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_image(image);
    context.device.destroy_buffer(output);
    context.device.destroy_buffer(upload);
}

pub fn compute_storage_image_write(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::STORAGE_IMAGE_WRITE,
        "compute_storage_image_write",
    );
    let image = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(SIDE, SIDE))
                .storage()
                .transfer_src(),
        )
        .expect("the storage Image is created");
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ComputeShaderWrite,
            )])
            .expect("the Image reaches general layout");
        let dispatches = command_buffer
            .bind_compute(pipeline, &[Descriptor::StorageImage(image)])
            .expect("the compute Pipeline binds its storage Image");
        dispatches.dispatch([SIDE, SIDE, 1]);
    });
    let rgba = context.read_back(image, ImageAccess::ComputeShaderWrite, SIDE, SIDE);
    gold::assert_matches_gold("compute_storage_image_write", SIDE, SIDE, &rgba, 0);
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_image(image);
}

pub fn compute_descriptor_gap_preserves_binding(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::DESCRIPTOR_GAP,
        "compute_descriptor_gap_preserves_binding",
    );
    let count = 64usize;
    let bytes = count * size_of::<u32>();
    let input = storage_buffer(context, bytes);
    let output = storage_buffer(context, bytes);
    let written = (0..count as u32)
        .flat_map(|index| (index * 3).to_ne_bytes())
        .collect::<Vec<u8>>();
    context.write_bytes(input, &written);
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(
                pipeline,
                &[
                    Descriptor::StorageBuffer(slice(input, bytes)),
                    Descriptor::None,
                    Descriptor::StorageBuffer(slice(output, bytes)),
                ],
            )
            .expect("the compute Pipeline binds its storage Buffers around a gap");
        dispatches.dispatch([count as u32, 1, 1]);
    });
    let values = read_values(context, output);
    for (index, value) in values.iter().enumerate() {
        assert_eq!(
            *value,
            index as u32 * 6 + 1,
            "Descriptor::None leaves binding 1 empty, so the third Descriptor lands at binding 2 and index {index} is read and written"
        );
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(input);
    context.device.destroy_buffer(output);
}

pub fn buffer_slice_offsets(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::WRITE_PATTERN,
        "buffer_slice_offsets",
    );
    let bytes = COUNT * size_of::<u32>();
    let target = storage_buffer(context, bytes);
    context.write_bytes(target, &sentinel_bytes(COUNT));
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(
                pipeline,
                &[Descriptor::StorageBuffer(BufferSlice::whole(
                    target,
                    bytes as u32,
                ))],
            )
            .expect("the compute Pipeline binds the whole Buffer");
        dispatches.dispatch([COUNT as u32, 1, 1]);
    });
    for (index, value) in read_values(context, target).iter().enumerate() {
        assert_eq!(
            *value,
            index as u32 * 7 + 3,
            "BufferSlice::whole names every element, so element {index} is written"
        );
    }

    let alignment = usize::try_from(context.limits.storage_buffer_offset_alignment)
        .expect("the storage Buffer alignment fits a usize");
    let offset = alignment.max(size_of::<u32>());
    assert!(
        offset < bytes,
        "a storage Buffer of {bytes} bytes holds a slice that starts at the {offset}-byte alignment"
    );
    let size = bytes - offset;
    context.write_bytes(target, &sentinel_bytes(COUNT));
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(
                pipeline,
                &[Descriptor::StorageBuffer(BufferSlice {
                    buffer: target,
                    offset: offset as u32,
                    size: size as u32,
                })],
            )
            .expect("the compute Pipeline binds a slice of the Buffer");
        dispatches.dispatch([(size / size_of::<u32>()) as u32, 1, 1]);
    });
    let first = offset / size_of::<u32>();
    for (index, value) in read_values(context, target).iter().enumerate() {
        if index < first {
            assert_eq!(
                *value, SENTINEL,
                "a slice that starts at byte {offset} leaves element {index} before it untouched"
            );
        } else {
            assert_eq!(
                *value,
                (index - first) as u32 * 7 + 3,
                "a slice that starts at byte {offset} starts the shader's array at element {first}, so element {index} is invocation {}",
                index - first
            );
        }
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
}

pub fn compute_depth_image_sampled(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::DEPTH_SAMPLE,
        "compute_depth_image_sampled",
    );
    let image = context
        .device
        .create_image(
            ImageDecl::new(Format::Depth32Float, ImageSize::image2d(SIDE, SIDE))
                .sampled()
                .transfer_dst(),
        )
        .expect("the sampled depth Image is created");
    let depths = (0..TEXELS)
        .map(|index| 0.25 + 0.5 * index as f32)
        .collect::<Vec<_>>();
    let upload = context.upload(
        &depths
            .iter()
            .flat_map(|depth| depth.to_ne_bytes())
            .collect::<Vec<u8>>(),
    );
    let copy = ImageCopy {
        buffer_offset: 0,
        buffer_row_length: None,
        buffer_image_height: None,
        aspect: ImageAspect::Depth,
        mip_level: 0,
        base_array_layer: 0,
        layer_count: 1,
        offset: [0, 0, 0],
        extent: [SIDE, SIDE, 1],
    };
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Depth,
                ImageAccess::None,
                ImageAccess::TransferWrite,
            )])
            .expect("the depth Image reaches transfer-destination layout");
        command_buffer
            .copy_buffer_to_image(upload, image, &[copy])
            .expect("the depths copy into the Image");
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Depth,
                ImageAccess::TransferWrite,
                ImageAccess::SampledComputeShaderRead,
            )])
            .expect("the depth Image reaches shader-read layout");
    });

    let output_bytes = TEXELS as usize * 2 * size_of::<u32>();
    let output = storage_buffer(context, output_bytes);
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(
                pipeline,
                &[
                    Descriptor::CombinedDepthImageSampler(image, SamplerDecl::nearest()),
                    Descriptor::Sampler(SamplerDecl::nearest()),
                    Descriptor::SampledDepthImage(image),
                    Descriptor::StorageBuffer(BufferSlice::whole(output, output_bytes as u32)),
                ],
            )
            .expect("the compute Pipeline binds its depth Images");
        dispatches.dispatch([SIDE, SIDE, 1]);
    });

    let values = read_values(context, output);
    for (index, depth) in depths.iter().enumerate() {
        assert_eq!(
            values[index * 2],
            depth.to_bits(),
            "a CombinedDepthImageSampler reads the depth a transfer wrote at texel {index}"
        );
        assert_eq!(
            values[index * 2 + 1],
            depth.to_bits(),
            "a Sampler and a SampledDepthImage read the depth a transfer wrote at texel {index}"
        );
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_image(image);
    context.device.destroy_buffer(output);
    context.device.destroy_buffer(upload);
}

pub fn compute_bind_invalid_pipeline_errors(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::WRITE_PATTERN,
        "compute_bind_invalid_pipeline_errors",
    );
    context.device.destroy_compute_pipeline(pipeline);
    context.pump();
    let mut command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens");
    match command_buffer.bind_compute(pipeline, &[]) {
        Err(BackendError::InvalidComputePipelineHandle(handle)) => assert_eq!(
            handle, pipeline,
            "bind_compute reports the Pipeline handle that is no longer live"
        ),
        Err(other) => panic!(
            "bind_compute on a destroyed Pipeline must report InvalidComputePipelineHandle, not {other:?}"
        ),
        Ok(_) => panic!("bind_compute on a destroyed Pipeline must not bind anything"),
    }
}
