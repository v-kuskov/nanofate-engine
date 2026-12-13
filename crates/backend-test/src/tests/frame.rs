// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Frame: the rotation of the Device Frames a Gpu presents from, and the Deferred
//! Destruction that runs at a Frame border.
//!
//! A Frame needs an Acquired Image, and an Acquired Image needs a Swapchain over a surface, so
//! these tests open a hidden Window of their own.

use backend::{BackendError, BufferDecl, PresentOutcome, Queue, vk};
use winit::dpi::PhysicalSize;

use crate::context::{Ctx, Windowed, image_barrier, present_filled, write_bytes};

const START_SIZE: PhysicalSize<u32> = PhysicalSize::new(320, 240);
const ROUNDS: usize = 6;
const FILL: u8 = 0x40;
const BUFFER_SIZE: u32 = 256;

pub fn frame_rotates_and_presents(_context: &Ctx<'_>) {
    let mut windowed = Windowed::open(START_SIZE);
    let [width, height, _] = windowed.swapchain.size().extent();
    let bytes = width as usize * height as usize * 4;
    let fill = windowed
        .device
        .create_buffer(BufferDecl::upload(
            u32::try_from(bytes).expect("the presentable Image fits a Buffer"),
        ))
        .expect("the fill Buffer is created");
    write_bytes(&windowed.device, fill, &vec![FILL; bytes]);
    for round in 0..ROUNDS {
        assert_eq!(
            present_filled(&windowed.device, &mut windowed.swapchain, fill)
                .expect("the Frame presents"),
            PresentOutcome::Shown,
            "frame {round} must present, because the Device Frames rotate and each one waits for the work that last owned it"
        );
    }
    windowed.device.destroy_buffer(fill);
    drop(windowed.swapchain);
    windowed.window.pump();
}

pub fn frame_end_frees_deferred_resources(_context: &Ctx<'_>) {
    let mut windowed = Windowed::open(START_SIZE);
    let buffer = windowed
        .device
        .create_buffer(BufferDecl::device(BUFFER_SIZE).storage())
        .expect("a Gpu Buffer is created");
    let sync = windowed.device.create_sync().expect("a Sync is created");
    let point = sync.point().bump();
    assert_eq!(
        windowed
            .device
            .frame(
                &mut windowed.swapchain,
                &[],
                |image, command_buffer, resolver| {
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
            )
            .expect("a Frame opens and presents"),
        PresentOutcome::Shown,
        "a Frame that records only the present transition still presents"
    );
    windowed.device.destroy_buffer(buffer);
    windowed.device.destroy_sync(sync);
    assert_eq!(
        windowed
            .device
            .frame(
                &mut windowed.swapchain,
                &[],
                |image, command_buffer, resolver| {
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
            )
            .expect("a Frame opens and presents"),
        PresentOutcome::Shown,
        "a Frame opens after a Buffer and a Sync were queued for Deferred Destruction"
    );
    windowed
        .device
        .submit(Queue::Main, &[], &[], move |_, resolver| {
            let size = resolver.buffer_size(buffer);
            assert!(
                matches!(&size, Err(BackendError::InvalidBufferHandle(handle)) if *handle == buffer),
                "the Frame border must free the Buffer destroyed before it, so buffer_size must report InvalidBufferHandle, got {size:?}"
            );
        })
        .expect("the check records");
    let reached = windowed.device.is_reached(point);
    assert!(
        matches!(&reached, Err(BackendError::InvalidSyncHandle(handle)) if *handle == sync),
        "the Frame border must free the Sync destroyed before it, so is_reached must report InvalidSyncHandle, got {reached:?}"
    );
    drop(windowed.swapchain);
    windowed.window.pump();
}
