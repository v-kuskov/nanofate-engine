// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Swapchain: the surface it needs, the images it presents, and the rebuild a resize
//! asks for.

use backend::{
    BackendError, BufferDecl, BufferHandle, ImageSize, PresentOutcome, Swapchain, VulkanInstance,
    VulkanInstanceDecl, vk,
};
use winit::dpi::PhysicalSize;

use crate::context::{Ctx, WINDOW_SIZE, present_filled, write_bytes};

const RESIZES: [PhysicalSize<u32>; 2] = [PhysicalSize::new(640, 480), PhysicalSize::new(400, 300)];
const FRAMES_PER_SIZE: usize = 4;
const REGENERATION_ATTEMPTS: usize = 16;
const PATTERN_BYTE: u8 = 0x40;

pub fn swapchain_requires_surface(_context: &Ctx<'_>) {
    let instance = VulkanInstance::new(VulkanInstanceDecl::new("backend-test headless").debug())
        .expect("a headless Vulkan Instance opens");
    let physical = instance
        .physical_graphics_devices()
        .expect("the physical Gpus enumerate")
        .into_iter()
        .next()
        .expect("a suitable Gpu is present");
    let device = instance
        .create_graphics_device(&physical)
        .expect("a headless Graphics Device opens");
    let error = device
        .create_swapchain()
        .expect_err("a headless Graphics Device has no surface to create a Swapchain over");
    assert!(
        matches!(error, BackendError::NoSurface),
        "create_swapchain must report BackendError::NoSurface without a surface, not {error:?}"
    );
}

pub fn swapchain_window_survives_resize(context: &Ctx<'_>) {
    let mut slot = context.swapchain.lock();
    assert_eq!(
        live(&mut slot).size(),
        ImageSize::image2d(WINDOW_SIZE.width, WINDOW_SIZE.height),
        "the first Swapchain must take the size of the window surface"
    );
    let format = live(&mut slot).format();
    assert!(
        format == vk::Format::B8G8R8A8_UNORM || format == vk::Format::R8G8B8A8_UNORM,
        "the Swapchain must take a presentable RGBA8 format, not {format:?}"
    );
    let mut fill = fill_buffer(context, live(&mut slot));
    for round in 0..FRAMES_PER_SIZE {
        assert_eq!(
            present_filled(&context.device, live(&mut slot), fill).expect("the Frame presents"),
            PresentOutcome::Shown,
            "frame {round} at the starting size must present"
        );
    }

    for size in RESIZES {
        context.window.lock().resize(size);
        assert!(
            wait_for_regeneration(context, live(&mut slot), fill),
            "resizing the window to {size:?} must make the surface stop matching the Swapchain, but every frame presented as Shown"
        );
        context.device.destroy_buffer(fill);
        // A surface carries one Swapchain at a time, so the old one goes before the new one.
        slot.take();
        let rebuilt = context
            .device
            .create_swapchain()
            .expect("the Swapchain rebuilds after the surface changed");
        let swapchain = slot.insert(rebuilt);
        assert_eq!(
            swapchain.format(),
            format,
            "the rebuilt Swapchain must keep the format of the surface"
        );
        assert_eq!(
            swapchain.size(),
            ImageSize::image2d(size.width, size.height),
            "the rebuilt Swapchain must take the new surface size"
        );
        fill = fill_buffer(context, swapchain);
        for round in 0..FRAMES_PER_SIZE {
            assert_eq!(
                present_filled(&context.device, swapchain, fill).expect("the Frame presents"),
                PresentOutcome::Shown,
                "frame {round} after resizing to {size:?} must present"
            );
        }
    }

    context.device.destroy_buffer(fill);
}

/// The Swapchain the context holds, which is absent only while a test replaces it.
fn live(slot: &mut Option<Swapchain>) -> &mut Swapchain {
    slot.as_mut().expect("the Swapchain is live")
}

/// Presents frames until the surface stops matching the Swapchain, and reports whether it did.
fn wait_for_regeneration(context: &Ctx<'_>, swapchain: &mut Swapchain, fill: BufferHandle) -> bool {
    for _ in 0..REGENERATION_ATTEMPTS {
        match present_filled(&context.device, swapchain, fill).expect("the Frame presents") {
            PresentOutcome::Shown => {}
            PresentOutcome::RecreateSwapchain => return true,
        }
    }
    false
}

/// Creates the upload Buffer that fills every presentable Image of `swapchain`.
fn fill_buffer(context: &Ctx<'_>, swapchain: &Swapchain) -> BufferHandle {
    let [width, height, _] = swapchain.size().extent();
    let bytes = width as usize * height as usize * 4;
    let buffer = context
        .device
        .create_buffer(BufferDecl::upload(
            u32::try_from(bytes).expect("the presentable Image fits a Buffer"),
        ))
        .expect("an upload Buffer is created");
    write_bytes(&context.device, buffer, &vec![PATTERN_BYTE; bytes]);
    buffer
}
