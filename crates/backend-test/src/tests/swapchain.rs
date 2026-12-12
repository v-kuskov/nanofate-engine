// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::HashSet, time::Duration};

use backend::{
    Acquired, Barrier, BufferDecl, BufferHandle, GraphicsDevice, ImageAccess, ImageAspect,
    ImageCopy, ImageHandle, ImageSize, PresentOutcome, Swapchain, VulkanInstance,
    VulkanInstanceDecl,
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    platform::pump_events::EventLoopExtPumpEvents,
    window::{Window, WindowId},
};

use crate::context::Ctx;

pub fn swapchain_requires_surface(context: &Ctx<'_>) {
    let error = context
        .device
        .create_swapchain()
        .expect_err("a headless Graphics Device has no surface to create a Swapchain over");
    assert!(
        matches!(error, backend::BackendError::NoSurface),
        "create_swapchain must report BackendError::NoSurface without a surface, not {error:?}"
    );
}

const START_SIZE: PhysicalSize<u32> = PhysicalSize::new(320, 240);
const RESIZES: [PhysicalSize<u32>; 2] = [PhysicalSize::new(640, 480), PhysicalSize::new(400, 300)];
const FRAMES_PER_SIZE: usize = 4;
const REGENERATION_ATTEMPTS: usize = 8;
const PATTERN_BYTE: u8 = 0x40;

struct IdleHandler;

impl ApplicationHandler for IdleHandler {
    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

pub fn swapchain_window_survives_resize(_context: &Ctx<'_>) {
    let mut event_loop = EventLoop::new().expect("the winit Event Loop opens on the main thread");
    let window = open_hidden_window(&event_loop);
    let instance = VulkanInstance::new(
        VulkanInstanceDecl::new("backend-test swapchain")
            .debug()
            .handle(&window),
    )
    .expect("a windowed Vulkan Instance opens");
    let devices = instance
        .physical_graphics_devices()
        .expect("the physical Gpus enumerate");
    let physical = devices.first().expect("a suitable Gpu is present");
    let device = instance
        .create_graphics_device(physical)
        .expect("a windowed Graphics Device opens");

    let mut swapchain = device
        .create_swapchain()
        .expect("a Swapchain opens over the window surface");
    assert_eq!(
        swapchain.size(),
        ImageSize::image2d(START_SIZE.width, START_SIZE.height),
        "the first Swapchain must take the size of the window surface"
    );
    let format = swapchain.format();
    let mut upload = create_pattern(&device, &swapchain);
    let mut presented = HashSet::new();

    for round in 0..FRAMES_PER_SIZE {
        assert_eq!(
            present_one(&device, &mut swapchain, upload, &mut presented),
            PresentOutcome::Shown,
            "frame {round} at the starting size must present"
        );
    }

    for size in RESIZES {
        resize(&mut event_loop, &window, size);
        assert!(
            wait_for_regeneration(&device, &mut swapchain, upload, &mut presented),
            "resizing the window to {size:?} must make the surface stop matching the Swapchain, \
             but every frame presented as Shown"
        );

        let old_size = swapchain.size();
        drop(swapchain);
        swapchain = device
            .create_swapchain()
            .expect("the Swapchain rebuilds after the surface changed");
        assert_eq!(
            swapchain.format(),
            format,
            "the rebuilt Swapchain must keep the format of the surface"
        );
        assert_ne!(
            swapchain.size(),
            old_size,
            "the rebuilt Swapchain must take the new surface size, not {old_size:?}"
        );
        assert_eq!(
            swapchain.size(),
            ImageSize::image2d(size.width, size.height),
            "the rebuilt Swapchain must be {size:?}"
        );

        device.destroy_buffer(upload);
        upload = create_pattern(&device, &swapchain);
        presented.clear();
        for round in 0..FRAMES_PER_SIZE {
            assert_eq!(
                present_one(&device, &mut swapchain, upload, &mut presented),
                PresentOutcome::Shown,
                "frame {round} after resizing to {size:?} must present"
            );
        }
    }

    device.destroy_buffer(upload);
    drop(swapchain);
    pump(&device);
}

#[allow(
    deprecated,
    reason = "the test opens the window before it pumps any event, so it calls \
              EventLoop::create_window, which winit 0.30 deprecates in favour of \
              ActiveEventLoop::create_window, and no ActiveEventLoop exists at that point"
)]
fn open_hidden_window(event_loop: &EventLoop<()>) -> Window {
    event_loop
        .create_window(
            Window::default_attributes()
                .with_title("backend-test swapchain")
                .with_visible(false)
                .with_inner_size(START_SIZE),
        )
        .expect("a hidden winit Window opens")
}

fn resize(event_loop: &mut EventLoop<()>, window: &Window, size: PhysicalSize<u32>) {
    let _ = window.request_inner_size(size);
    let mut handler = IdleHandler;
    for _ in 0..100 {
        if window.inner_size() == size {
            return;
        }
        event_loop.pump_app_events(Some(Duration::from_millis(1)), &mut handler);
    }
    panic!(
        "the window must resize to {size:?}, but it is {:?}",
        window.inner_size()
    );
}

#[allow(
    unsafe_code,
    reason = "the pattern fills a mapped Buffer through the only seam that reaches it"
)]
fn create_pattern(device: &GraphicsDevice, swapchain: &Swapchain) -> BufferHandle {
    let bytes = swapchain.format().bytes(swapchain.size().extent()) as usize;
    let buffer = device
        .create_buffer(BufferDecl::upload(bytes as u32))
        .expect("an upload Buffer is created");
    let pointer = device
        .map_buffer::<u8>(buffer)
        .expect("the upload Buffer maps");
    // SAFETY: the Buffer was created with exactly `bytes` bytes, and `map_buffer` keeps the
    // whole Buffer mapped until `unmap_buffer`, so `pointer` is valid for `bytes` bytes.
    unsafe { std::slice::from_raw_parts_mut(pointer.as_ptr(), bytes) }.fill(PATTERN_BYTE);
    device
        .unmap_buffer(buffer)
        .expect("the upload Buffer unmaps");
    buffer
}

fn present_one(
    device: &GraphicsDevice,
    swapchain: &mut Swapchain,
    upload: BufferHandle,
    presented: &mut HashSet<ImageHandle>,
) -> PresentOutcome {
    let frame = device.frame().expect("a Frame opens");
    let extent = swapchain.size().extent();
    let acquired = match swapchain
        .acquire_image()
        .expect("the Swapchain acquires an image")
    {
        Acquired::NeedRecreate => {
            frame.end();
            return PresentOutcome::OutOfDate;
        }
        Acquired::Image(image) => image,
        _ => panic!("the Swapchain returned an unknown acquire outcome"),
    };
    let image = acquired.image();
    let from = if presented.insert(image) {
        ImageAccess::None
    } else {
        ImageAccess::Present
    };
    let command_buffer = device
        .command_buffer()
        .expect("a Command Buffer opens on the Main queue");
    command_buffer
        .barrier(&[Barrier::image(
            image,
            ImageAspect::Color,
            from,
            ImageAccess::TransferWrite,
        )])
        .expect("the presentable image reaches transfer-destination layout");
    command_buffer
        .copy_buffer_to_image(
            upload,
            image,
            &[ImageCopy::whole_mip(ImageAspect::Color, extent)],
        )
        .expect("the frame's bytes copy into the presentable image");
    command_buffer
        .barrier(&[Barrier::image(
            image,
            ImageAspect::Color,
            ImageAccess::TransferWrite,
            ImageAccess::Present,
        )])
        .expect("the presentable image reaches the present layout");
    let outcome = command_buffer
        .present(acquired, &[], frame.sync_point())
        .expect("the frame presents");
    frame.end();
    outcome
}

fn wait_for_regeneration(
    device: &GraphicsDevice,
    swapchain: &mut Swapchain,
    upload: BufferHandle,
    presented: &mut HashSet<ImageHandle>,
) -> bool {
    for _ in 0..REGENERATION_ATTEMPTS {
        match present_one(device, swapchain, upload, presented) {
            PresentOutcome::Shown => {}
            PresentOutcome::Suboptimal | PresentOutcome::OutOfDate => return true,
        }
    }
    false
}

fn pump(device: &GraphicsDevice) {
    device.frame().expect("a Frame opens").end();
}
