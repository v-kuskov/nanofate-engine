// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the compute Pipeline and the Dispatch that runs it.

use std::mem::size_of;

use backend::{
    BufferDecl, BufferHandle, ComputePipelineHandle, ComputeShader, ImageDecl, ImageSize, Resolver,
    vk,
};

use crate::{
    commands::{self, Commands},
    context::{Ctx, color_view, image_barrier},
    gold,
    shaders::{self, Stage},
};

const COUNT: usize = 256;
const WORKGROUP: u32 = 64;
const SENTINEL: u32 = 0xDEAD_BEEF;
const SIDE: u32 = 4;

/// Compiles `source` into the compute Pipeline `name`.
fn pipeline(context: &Ctx<'_>, source: &str, name: &str) -> ComputePipelineHandle {
    let code = shaders::compile(source, Stage::Compute, name);
    context
        .device
        .create_compute_pipeline(ComputeShader::new(&code))
        .expect("the compute Pipeline is created")
}

/// Creates the shared storage Buffer the write shader fills.
fn storage(context: &Ctx<'_>) -> BufferHandle {
    let bytes = COUNT * size_of::<u32>();
    context
        .device
        .create_buffer(
            BufferDecl::shared(u32::try_from(bytes).expect("the values fit a Buffer"))
                .storage()
                .transfer_src(),
        )
        .expect("the storage Buffer is created")
}

/// Binds `pipeline` with `writes` at set one, and records one Dispatch over `grid`.
fn bind_compute(
    commands: &Commands,
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    pipeline: ComputePipelineHandle,
    writes: &[vk::WriteDescriptorSet<'_>],
    grid: [u32; 3],
) {
    let (raw, layout) = resolver
        .compute_pipeline(pipeline)
        .expect("the compute Pipeline is live");
    // SAFETY: `command_buffer` is recording on the device that owns `raw`.
    unsafe {
        resolver
            .device()
            .cmd_bind_pipeline(command_buffer, vk::PipelineBindPoint::COMPUTE, raw);
    }
    commands::bind_descriptors(
        commands,
        resolver,
        command_buffer,
        vk::PipelineBindPoint::COMPUTE,
        layout,
        writes,
    );
    // SAFETY: `command_buffer` is recording with the compute Pipeline bound, and `grid` is the
    // grid the test asks the shader to run over.
    unsafe {
        resolver
            .device()
            .cmd_dispatch(command_buffer, grid[0], grid[1], grid[2]);
    }
}

/// The storage Buffer Descriptor of `target` at binding zero of set one.
fn storage_descriptor(resolver: &Resolver, target: BufferHandle) -> [vk::DescriptorBufferInfo; 1] {
    let size = resolver
        .buffer_size(target)
        .expect("the storage Buffer is live");
    [vk::DescriptorBufferInfo::default()
        .buffer(resolver.buffer(target).expect("the storage Buffer is live"))
        .offset(0)
        .range(u64::from(size))]
}

/// Reads the u32 values of the storage Buffer.
fn read_values(context: &Ctx<'_>, buffer: BufferHandle) -> Vec<u32> {
    context
        .read_bytes(buffer, COUNT * size_of::<u32>())
        .as_chunks::<4>()
        .0
        .iter()
        .map(|value| u32::from_ne_bytes(*value))
        .collect()
}

fn sentinel_bytes() -> Vec<u8> {
    (0..COUNT).flat_map(|_| SENTINEL.to_ne_bytes()).collect()
}

pub fn compute_pipeline_create_and_destroy(context: &Ctx<'_>) {
    let target = storage(context);
    context.write_bytes(target, &sentinel_bytes());
    let first = pipeline(
        context,
        shaders::compute::WRITE_PATTERN,
        "compute_pipeline_create_and_destroy",
    );
    let survivor = pipeline(
        context,
        shaders::compute::WRITE_PATTERN,
        "compute_pipeline_create_and_destroy",
    );
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        let info = storage_descriptor(resolver, target);
        let writes = [vk::WriteDescriptorSet::default()
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .buffer_info(&info)];
        bind_compute(
            &commands,
            resolver,
            command_buffer,
            first,
            &writes,
            [COUNT as u32 / WORKGROUP, 1, 1],
        );
    });
    assert_eq!(
        read_values(context, target)[1],
        10,
        "a live compute Pipeline dispatches the work its shader describes"
    );

    context.device.destroy_compute_pipeline(first);
    context.write_bytes(target, &sentinel_bytes());
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        let info = storage_descriptor(resolver, target);
        let writes = [vk::WriteDescriptorSet::default()
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .buffer_info(&info)];
        bind_compute(
            &commands,
            resolver,
            command_buffer,
            survivor,
            &writes,
            [COUNT as u32 / WORKGROUP, 1, 1],
        );
    });
    for (index, value) in read_values(context, target).iter().enumerate() {
        assert_eq!(
            *value,
            index as u32 * 7 + 3,
            "destroying one Pipeline leaves the other live, and that Pipeline dispatches, but value {index} differs"
        );
    }

    context.device.destroy_compute_pipeline(survivor);
    context.device.destroy_compute_pipeline(survivor);
    context.device.destroy_buffer(target);
}

pub fn compute_dispatch_writes_storage_buffer(context: &Ctx<'_>) {
    let pipeline = pipeline(
        context,
        shaders::compute::WRITE_PATTERN,
        "compute_dispatch_writes_storage_buffer",
    );
    let target = storage(context);
    context.write_bytes(target, &sentinel_bytes());
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        let info = storage_descriptor(resolver, target);
        let writes = [vk::WriteDescriptorSet::default()
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .buffer_info(&info)];
        bind_compute(
            &commands,
            resolver,
            command_buffer,
            pipeline,
            &writes,
            [COUNT as u32 / WORKGROUP, 1, 1],
        );
    });
    for (index, value) in read_values(context, target).iter().enumerate() {
        assert_eq!(
            *value,
            index as u32 * 7 + 3,
            "the Dispatch writes index * 7 + 3 at every invocation, and value {index} differs"
        );
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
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
            ImageDecl::new(vk::Format::R8G8B8A8_UNORM, ImageSize::image2d(SIDE, SIDE))
                .storage()
                .transfer_src(),
        )
        .expect("the storage Image is created");
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        let raw = resolver.image(image).expect("the storage Image is live");
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::GENERAL,
        );
        let info = [vk::DescriptorImageInfo::default()
            .image_view(color_view(resolver, image))
            .image_layout(vk::ImageLayout::GENERAL)];
        let writes = [vk::WriteDescriptorSet::default()
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
            .image_info(&info)];
        bind_compute(
            &commands,
            resolver,
            command_buffer,
            pipeline,
            &writes,
            [SIDE, SIDE, 1],
        );
    });
    let rgba = context.read_rgba8(image, SIDE, SIDE, vk::ImageLayout::GENERAL);
    gold::assert_matches_gold("compute_storage_image_write", SIDE, SIDE, &rgba, 0);
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_image(image);
}
