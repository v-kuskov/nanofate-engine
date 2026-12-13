// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Sync a Submission signals and the Sync Points a caller waits on.

use backend::{Queue, vk};

use crate::context::Ctx;

const SIZE: usize = 256;
const PREVIOUS: u8 = 0xab;

pub fn sync_first_point_is_reached(context: &Ctx<'_>) {
    let (sync, first) = context.sync_point();
    assert_eq!(
        first.value(),
        0,
        "SyncHandle::point must name the first value of the Sync it is a point of"
    );
    assert!(
        context
            .device
            .is_reached(first)
            .expect("a live Sync reports whether its points are reached"),
        "a Sync starts at the value of its first point, so that point is reached before any Submission signals it"
    );
    let signalled = first.bump();
    assert_eq!(
        signalled.value(),
        1,
        "SubmitHandle::bump must advance the value of the point it is a bump of"
    );
    assert!(
        !context
            .device
            .is_reached(signalled)
            .expect("a live Sync reports whether its points are reached"),
        "the first point a Submission can signal must stay unreached until a Submission signals it"
    );
    context.device.destroy_sync(sync);
}

pub fn sync_signal_and_wait(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    let (sync, first) = context.sync_point();
    let signalled = first.bump();
    context
        .device
        .submit(
            Queue::Main,
            &[],
            &[signalled],
            move |command_buffer, resolver| {
                copy(resolver, command_buffer, src, dst);
            },
        )
        .expect("a Submission that signals one Sync submits");
    context
        .device
        .wait_sync(signalled)
        .expect("wait_sync must return once the Gpu reaches the signalled point");
    assert!(
        context
            .device
            .is_reached(signalled)
            .expect("a live Sync reports whether its points are reached"),
        "a point must be reached once wait_sync returned for it"
    );
    assert!(
        context
            .device
            .is_reached(first)
            .expect("a live Sync reports whether its points are reached"),
        "a point is reached once a Submission signals its Sync at that value or higher"
    );
    assert_eq!(
        context.read_bytes(dst, SIZE),
        source,
        "the work a Submission signals must have run once wait_sync returned for the point it signalled"
    );
    context.device.destroy_sync(sync);
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn sync_point_values_advance(context: &Ctx<'_>) {
    let (sync, first) = context.sync_point();
    let second = first.bump();
    let third = second.bump();
    let staged = second.at(vk::PipelineStageFlags2::TRANSFER);
    assert_eq!(
        second.value(),
        1,
        "SubmitHandle::bump must advance the value of the point it is a bump of"
    );
    assert_eq!(
        third.value(),
        2,
        "a second SubmitHandle::bump must advance the value again"
    );
    assert_eq!(
        staged.value(),
        1,
        "SubmitHandle::at must change only the Pipeline Stage a wait holds back, not the value"
    );
    context
        .device
        .submit(Queue::Main, &[], &[staged], |_, _| {})
        .expect("a Submission that signals one Sync submits");
    context
        .device
        .wait_sync(staged)
        .expect("wait_sync must return once the Gpu reaches the signalled point");
    assert!(
        context
            .device
            .is_reached(first)
            .expect("a live Sync reports whether its points are reached"),
        "the first point is reached once a Submission signals a later point of the same Sync"
    );
    assert!(
        context
            .device
            .is_reached(second)
            .expect("a live Sync reports whether its points are reached"),
        "the point a Submission signalled must be reached once wait_sync returned for it"
    );
    assert_eq!(
        staged.bump().value(),
        2,
        "SubmitHandle::bump must advance the value of a staged point"
    );
    assert!(
        !context
            .device
            .is_reached(third)
            .expect("a live Sync reports whether its points are reached"),
        "SubmitHandle::bump must advance the value, so a point no Submission signalled stays unreached"
    );
    context.device.destroy_sync(sync);
}

/// Records the copy of the whole of `src` into `dst`.
fn copy(
    resolver: &backend::Resolver,
    command_buffer: vk::CommandBuffer,
    src: backend::BufferHandle,
    dst: backend::BufferHandle,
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

fn pattern() -> Vec<u8> {
    (0..SIZE).map(|index| (index * 37 + 11) as u8).collect()
}
