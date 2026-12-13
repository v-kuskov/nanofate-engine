// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Swapchain: the surface it needs, the images it presents, and the rebuild a resize
//! asks for.

use backend::{BackendError, BufferDecl, ImageSize, PresentOutcome, vk};
use winit::dpi::PhysicalSize;

use crate::context::{Ctx, Windowed, present_filled, write_bytes};

const START_SIZE: PhysicalSize<u32> = PhysicalSize::new(320, 240);
const RESIZES: [PhysicalSize<u32>; 2] = [PhysicalSize::new(640, 480), PhysicalSize::new(400, 300)];
const FRAMES_PER_SIZE: usize = 4;
const REGENERATION_ATTEMPTS: usize = 16;
const PATTERN_BYTE: u8 = 0x40;

pub fn swapchain_requires_surface(context: &Ctx<'_>) {
    let error = context
        .device
        .create_swapchain()
        .expect_err("a headless Graphics Device has no surface to create a Swapchain over");
    assert!(
        matches!(error, BackendError::NoSurface),
        "create_swapchain must report BackendError::NoSurface without a surface, not {error:?}"
    );
}

pub fn swapchain_window_survives_resize(_context: &Ctx<'_>) {
    let mut windowed = Windowed::open(START_SIZE);
    assert_eq!(
        windowed.swapchain.size(),
        ImageSize::image2d(START_SIZE.width, START_SIZE.height),
        "the first Swapchain must take the size of the window surface"
    );
    let format = windowed.swapchain.format();
    assert!(
        format == vk::Format::B8G8R8A8_UNORM || format == vk::Format::R8G8B8A8_UNORM,
        "the Swapchain must take a presentable RGBA8 format, not {format:?}"
    );
    let mut fill = fill_buffer(&windowed, &windowed.swapchain);
    for round in 0..FRAMES_PER_SIZE {
        assert_eq!(
            present_filled(&windowed.device, &mut windowed.swapchain, fill)
                .expect("the Frame presents"),
            PresentOutcome::Shown,
            "frame {round} at the starting size must present"
        );
    }

    for size in RESIZES {
        windowed.window.resize(size);
        assert!(
            wait_for_regeneration(&mut windowed, fill),
            "resizing the window to {size:?} must make the surface stop matching the Swapchain, but every frame presented as Shown"
        );
        windowed.device.destroy_buffer(fill);
        drop(windowed.swapchain);
        windowed.swapchain = windowed
            .device
            .create_swapchain()
            .expect("the Swapchain rebuilds after the surface changed");
        assert_eq!(
            windowed.swapchain.format(),
            format,
            "the rebuilt Swapchain must keep the format of the surface"
        );
        assert_eq!(
            windowed.swapchain.size(),
            ImageSize::image2d(size.width, size.height),
            "the rebuilt Swapchain must take the new surface size"
        );
        fill = fill_buffer(&windowed, &windowed.swapchain);
        for round in 0..FRAMES_PER_SIZE {
            assert_eq!(
                present_filled(&windowed.device, &mut windowed.swapchain, fill)
                    .expect("the Frame presents"),
                PresentOutcome::Shown,
                "frame {round} after resizing to {size:?} must present"
            );
        }
    }

    windowed.device.destroy_buffer(fill);
    drop(windowed.swapchain);
    windowed.window.pump();
}

/// Presents frames until the surface stops matching the Swapchain, and reports whether it did.
fn wait_for_regeneration(windowed: &mut Windowed, fill: backend::BufferHandle) -> bool {
    for _ in 0..REGENERATION_ATTEMPTS {
        match present_filled(&windowed.device, &mut windowed.swapchain, fill)
            .expect("the Frame presents")
        {
            PresentOutcome::Shown => {}
            PresentOutcome::RecreateSwapchain => return true,
        }
    }
    false
}

/// Creates the upload Buffer that fills every presentable Image of `swapchain`.
fn fill_buffer(windowed: &Windowed, swapchain: &backend::Swapchain) -> backend::BufferHandle {
    let [width, height, _] = swapchain.size().extent();
    let bytes = width as usize * height as usize * 4;
    let buffer = windowed
        .device
        .create_buffer(BufferDecl::upload(
            u32::try_from(bytes).expect("the presentable Image fits a Buffer"),
        ))
        .expect("an upload Buffer is created");
    write_bytes(&windowed.device, buffer, &vec![PATTERN_BYTE; bytes]);
    buffer
}
