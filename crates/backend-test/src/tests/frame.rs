// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Frame: the rotation of the Device Frames a Gpu presents from, and the Deferred
//! Destruction that runs at a Frame border.
//!
//! Every recording presents, so these tests record into the Swapchain the context owns.

use backend::{BackendError, BufferDecl, PresentOutcome, vk};

use crate::context::{Ctx, image_barrier, present_filled, write_bytes};

const ROUNDS: usize = 6;
const FILL: u8 = 0x40;
const BUFFER_SIZE: u32 = 256;

pub fn frame_rotates_and_presents(context: &Ctx<'_>) {
    let mut slot = context.swapchain.lock();
    let swapchain = slot.as_mut().expect("the Swapchain is live");
    let [width, height, _] = swapchain.size().extent();
    let bytes = width as usize * height as usize * 4;
    let fill = context
        .device
        .create_buffer(BufferDecl::upload(
            u32::try_from(bytes).expect("the presentable Image fits a Buffer"),
        ))
        .expect("the fill Buffer is created");
    write_bytes(&context.device, fill, &vec![FILL; bytes]);
    for round in 0..ROUNDS {
        assert_eq!(
            present_filled(&context.device, swapchain, fill).expect("the Frame presents"),
            PresentOutcome::Shown,
            "frame {round} must present, because the Device Frames rotate and each one waits for the work that last owned it"
        );
    }
    context.device.destroy_buffer(fill);
}

pub fn frame_end_frees_deferred_resources(context: &Ctx<'_>) {
    let mut slot = context.swapchain.lock();
    let swapchain = slot.as_mut().expect("the Swapchain is live");
    let buffer = context
        .device
        .create_buffer(BufferDecl::device(BUFFER_SIZE).storage())
        .expect("a Gpu Buffer is created");
    let sync = context.device.create_sync().expect("a Sync is created");
    let point = sync.point().bump();
    assert_eq!(
        context
            .device
            .frame(swapchain, &[], |image, command_buffer, resolver| {
                present_transition(resolver, command_buffer, image);
            })
            .expect("a Frame opens and presents"),
        PresentOutcome::Shown,
        "a Frame that records only the present transition still presents"
    );
    context.device.destroy_buffer(buffer);
    context.device.destroy_sync(sync);
    assert_eq!(
        context
            .device
            .frame(swapchain, &[], |image, command_buffer, resolver| {
                present_transition(resolver, command_buffer, image);
            })
            .expect("a Frame opens and presents"),
        PresentOutcome::Shown,
        "a Frame opens after a Buffer and a Sync were queued for Deferred Destruction"
    );
    context
        .device
        .frame(
            swapchain,
            &[],
            move |image, command_buffer, resolver| {
                present_transition(resolver, command_buffer, image);
                let size = resolver.buffer_size(buffer);
                assert!(
                    matches!(&size, Err(BackendError::InvalidBufferHandle(handle)) if *handle == buffer),
                    "the Frame border must free the Buffer destroyed before it, so buffer_size must report InvalidBufferHandle, got {size:?}"
                );
            },
        )
        .expect("the check records");
    let reached = context.device.is_reached(point);
    assert!(
        matches!(&reached, Err(BackendError::InvalidSyncHandle(handle)) if *handle == sync),
        "the Frame border must free the Sync destroyed before it, so is_reached must report InvalidSyncHandle, got {reached:?}"
    );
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
