// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Sync a Frame waits on and the Sync Points a caller names.

use backend::{PresentOutcome, vk};

use crate::context::{Ctx, image_barrier};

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

pub fn sync_frame_waits_on_reached_point(context: &Ctx<'_>) {
    let source = pattern();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    context.write_bytes(dst, &[PREVIOUS; SIZE]);
    let (sync, first) = context.sync_point();
    let mut slot = context.swapchain.lock();
    let swapchain = slot.as_mut().expect("the Swapchain is live");
    assert_eq!(
        context
            .device
            .frame(
                swapchain,
                &[first],
                move |image, command_buffer, resolver| {
                    present_transition(resolver, command_buffer, image);
                    copy(resolver, command_buffer, src, dst);
                }
            )
            .expect("a Frame that waits on a point already reached presents"),
        PresentOutcome::Shown,
        "a Frame that waits on a point the Gpu already reached must not hold back its work, so it presents"
    );
    drop(slot);
    context.wait_idle();
    assert_eq!(
        context.read_bytes(dst, SIZE),
        source,
        "the work a Frame records must have run once the Gpu is idle"
    );
    assert!(
        context
            .device
            .is_reached(first)
            .expect("a live Sync reports whether its points are reached"),
        "a Sync starts at the value of its first point, so a Frame can wait on it before any Submission signals it"
    );
    assert!(
        !context
            .device
            .is_reached(first.bump())
            .expect("a live Sync reports whether its points are reached"),
        "a Frame signals no point a caller holds, so a point no other work signalled stays unreached"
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
    assert_eq!(
        staged.bump().value(),
        2,
        "SubmitHandle::bump must advance the value of a staged point"
    );
    assert!(
        context
            .device
            .is_reached(first)
            .expect("a live Sync reports whether its points are reached"),
        "a Sync starts at the value of its first point, so that point is reached before any Submission signals it"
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

/// Records the transition of the Acquired Image into the layout a present reads.
fn present_transition(
    resolver: &backend::Resolver,
    command_buffer: vk::CommandBuffer,
    image: backend::ImageHandle,
) {
    let raw = resolver.image(image).expect("the Acquired Image is live");
    image_barrier(
        resolver,
        command_buffer,
        raw,
        vk::ImageAspectFlags::COLOR,
        vk::ImageLayout::UNDEFINED,
        vk::ImageLayout::PRESENT_SRC_KHR,
    );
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
