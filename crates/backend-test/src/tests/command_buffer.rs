// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of Submission: the Gpu Queue a recording runs on, the Sync Points it signals, and the
//! order two Queues see each other's work in.

use backend::{BufferDecl, BufferHandle, ComputeShader, Queue, Resolver, vk};

use crate::{
    commands::{self, Commands},
    context::{Ctx, buffer_barrier},
    shaders::{self, Stage},
};

const SIZE: usize = 64 * 1024;
const VALUES: u32 = 256;
const PREVIOUS: u8 = 0xab;

pub fn command_buffer_queue_roles(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    context.run_on(Queue::Transfer, move |command_buffer, resolver| {
        copy(resolver, command_buffer, src, dst);
    });
    assert_eq!(
        context.read_bytes(dst, SIZE),
        source,
        "a copy recorded on the Transfer Queue must run on the Gpu"
    );

    let code = shaders::compile(
        shaders::compute::WRITE_PATTERN,
        Stage::Compute,
        "command_buffer_queue_roles",
    );
    let pipeline = context
        .device
        .create_compute_pipeline(ComputeShader::new(&code))
        .expect("the compute Pipeline is created");
    let target = storage(context, VALUES);
    let commands = context.commands.clone();
    context.run_on(Queue::Compute, move |command_buffer, resolver| {
        dispatch(&commands, resolver, command_buffer, pipeline, target);
    });
    assert_eq!(
        read_values(context, target)[1],
        10,
        "a Dispatch recorded on the Compute Queue must run on the Gpu"
    );

    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    context.run_on(Queue::Main, move |command_buffer, resolver| {
        copy(resolver, command_buffer, src, dst);
    });
    assert_eq!(
        context.read_bytes(dst, SIZE),
        source,
        "a copy recorded on the Main Queue must run on the Gpu"
    );
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn command_buffer_submit_signals_points(context: &Ctx<'_>) {
    let (first_sync, first) = context.sync_point();
    let (second_sync, second) = context.sync_point();
    let first = first.bump().bump();
    let second = second.bump();
    context
        .device
        .submit(Queue::Main, &[], &[first, second], |_, _| {})
        .expect("a Submission that signals two Syncs submits");
    for point in [first, second] {
        context
            .device
            .wait_sync(point)
            .expect("wait_sync must return once the Gpu reaches a point the Submission signalled");
        assert!(
            context
                .device
                .is_reached(point)
                .expect("a live Sync reports whether its points are reached"),
            "a point must be reached once wait_sync returned for it"
        );
    }
    assert!(
        !context
            .device
            .is_reached(first.bump())
            .expect("a live Sync reports whether its points are reached"),
        "a Submission must signal the value it was given and no later one"
    );
    context
        .device
        .submit(Queue::Main, &[], &[], |_, _| {})
        .expect("a Submission that signals no Sync submits");
    context.device.destroy_sync(first_sync);
    context.device.destroy_sync(second_sync);
}

pub fn command_buffer_cross_queue_ordering(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let shared = context
        .device
        .create_buffer(
            BufferDecl::download(u32::try_from(SIZE).expect("the bytes fit a Buffer"))
                .transfer_dst()
                .transfer_src(),
        )
        .expect("a Host Buffer the Transfer Queue writes and the Main Queue reads is created");
    let dst = context.download(SIZE);
    context.write_bytes(shared, &[PREVIOUS; SIZE]);
    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    let (transfer_sync, first) = context.sync_point();
    let transferred = first.bump().at(vk::PipelineStageFlags2::TRANSFER);
    context
        .device
        .submit(
            Queue::Transfer,
            &[],
            &[transferred],
            move |command_buffer, resolver| {
                copy(resolver, command_buffer, src, shared);
            },
        )
        .expect("the Transfer Queue Submission submits");
    let (main_sync, first) = context.sync_point();
    let finished = first.bump();
    context
        .device
        .submit(
            Queue::Main,
            &[transferred],
            &[finished],
            move |command_buffer, resolver| {
                copy(resolver, command_buffer, shared, dst);
            },
        )
        .expect("the Main Queue Submission waits on the Transfer point and submits");
    context
        .device
        .wait_sync(finished)
        .expect("wait_sync must return once the Gpu reaches the signalled point");
    assert_eq!(
        context.read_bytes(shared, SIZE),
        source,
        "the Transfer Queue copy must write the shared Buffer before the Main Queue reads it"
    );
    assert_eq!(
        context.read_bytes(dst, SIZE),
        source,
        "a Main Queue Submission waiting on a Transfer Queue point must read what that Transfer Queue Submission wrote"
    );
    context.device.destroy_sync(transfer_sync);
    context.device.destroy_sync(main_sync);
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(shared);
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
