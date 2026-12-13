// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the recording: the Copy and the Dispatch a Frame runs on the Gpu.

use backend::{BufferDecl, BufferHandle, ComputeShader, Resolver, vk};

use crate::{
    commands::{self, Commands},
    context::{Ctx, buffer_barrier},
    shaders::{self, Stage},
};

const SIZE: usize = 64 * 1024;
const VALUES: u32 = 256;
const PREVIOUS: u8 = 0xab;

pub fn command_buffer_records_copy_and_dispatch(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    context.run(move |command_buffer, resolver| {
        copy(resolver, command_buffer, src, dst);
    });
    assert_eq!(
        context.read_bytes(dst, SIZE),
        source,
        "a copy recorded in a Frame must run on the Gpu"
    );

    let code = shaders::compile(
        shaders::compute::WRITE_PATTERN,
        Stage::Compute,
        "command_buffer_records_copy_and_dispatch",
    );
    let pipeline = context
        .device
        .create_compute_pipeline(ComputeShader::new(&code))
        .expect("the compute Pipeline is created");
    let target = storage(context, VALUES);
    let commands = context.commands.clone();
    context.run(move |command_buffer, resolver| {
        dispatch(&commands, resolver, command_buffer, pipeline, target);
    });
    assert_eq!(
        read_values(context, target)[1],
        10,
        "a Dispatch recorded in a Frame must run on the Gpu"
    );

    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    context.run(move |command_buffer, resolver| {
        copy(resolver, command_buffer, src, dst);
    });
    assert_eq!(
        context.read_bytes(dst, SIZE),
        source,
        "a copy recorded in a second Frame must run on the Gpu"
    );
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}
/// Records the copy of the whole of `src` into `dst`.
fn copy(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    src: BufferHandle,
    dst: BufferHandle,
) {
    let region = vk::BufferCopy::default().size(SIZE as u64);
    let source = resolver.buffer(src).expect("the source Buffer is live");
    let target = resolver
        .buffer(dst)
        .expect("the destination Buffer is live");
    // SAFETY: `command_buffer` is recording on the device that owns both Buffers, and `region`
    // outlives the call.
    unsafe {
        resolver.device().cmd_copy_buffer(
            command_buffer,
            source,
            target,
            std::slice::from_ref(&region),
        );
    }
}

/// Creates a shared storage Buffer of `count` u32 values.
fn storage(context: &Ctx<'_>, count: u32) -> BufferHandle {
    context
        .device
        .create_buffer(
            BufferDecl::shared(
                count * u32::try_from(std::mem::size_of::<u32>()).expect("a u32 fits"),
            )
            .storage()
            .transfer_src(),
        )
        .expect("the storage Buffer is created")
}

/// Records one Dispatch of the write Pipeline over `count` invocations.
fn dispatch(
    commands: &Commands,
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    pipeline: backend::ComputePipelineHandle,
    target: BufferHandle,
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
    let size = resolver
        .buffer_size(target)
        .expect("the storage Buffer is live");
    let info = [vk::DescriptorBufferInfo::default()
        .buffer(resolver.buffer(target).expect("the storage Buffer is live"))
        .offset(0)
        .range(u64::from(size))];
    let writes = [vk::WriteDescriptorSet::default()
        .dst_binding(0)
        .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
        .buffer_info(&info)];
    commands::bind_descriptors(
        commands,
        resolver,
        command_buffer,
        vk::PipelineBindPoint::COMPUTE,
        layout,
        &writes,
    );
    // SAFETY: `command_buffer` is recording with the compute Pipeline bound, and the shader writes
    // one value per invocation.
    unsafe {
        resolver
            .device()
            .cmd_dispatch(command_buffer, VALUES.div_ceil(64), 1, 1);
    }
    buffer_barrier(
        resolver,
        command_buffer,
        resolver.buffer(target).expect("the storage Buffer is live"),
        u64::from(size),
    );
}

/// Reads the u32 values the Gpu wrote into `buffer`.
fn read_values(context: &Ctx<'_>, buffer: BufferHandle) -> Vec<u32> {
    context
        .read_bytes(buffer, VALUES as usize * 4)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|value| u32::from_ne_bytes(*value))
        .collect()
}

fn pattern() -> Vec<u8> {
    (0..SIZE).map(|index| (index * 37 + 11) as u8).collect()
}
