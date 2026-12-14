// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs Gpu work in a loop and reports its timing to Tracy.
//!
//! Build with the `tracy` feature and connect the Tracy profiler to see the Frames and Zones:
//!
//! ```powershell
//! cargo run -p backend --example tracy --features tracy
//! ```
//!
//! Every recording presents, so the example presents from a hidden Window and shows nothing.
#![allow(
    unsafe_code,
    reason = "the example records raw Vulkan, and every cmd_* entry point is unsafe by the FFI"
)]

use std::time::Duration;

use backend::{BufferDecl, PresentOutcome, ProfilerDecl, VulkanInstance, VulkanInstanceDecl, vk};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    platform::pump_events::EventLoopExtPumpEvents,
    window::{Window, WindowId},
};

const SIZE: usize = 256 * 1024;
const FRAMES: usize = 2400;
const WINDOW: usize = 120;

/// The size of the hidden Window the example presents from.
const WINDOW_SIZE: PhysicalSize<u32> = PhysicalSize::new(320, 240);

/// How long one event pump waits for the Window to answer.
const PUMP_TIMEOUT: Duration = Duration::from_millis(2);

/// How many event pumps one wait lasts before it reports a Window that never answered.
const PUMP_ATTEMPTS: usize = 500;

fn main() -> Result<(), backend::BackendError> {
    backend::start_tracy();
    let (_event_loop, window) = open_hidden_window();
    let instance = VulkanInstance::new(VulkanInstanceDecl::new("nanofate tracy").handle(&window))?;
    let physical = instance
        .physical_graphics_devices()?
        .into_iter()
        .next()
        .expect("a suitable Gpu");
    let device = instance.create_graphics_device(&physical)?;
    let mut swapchain = device.create_swapchain()?;
    let source = device.create_buffer(BufferDecl::upload(SIZE as u32))?;
    let destination = device.create_buffer(BufferDecl::download(SIZE as u32))?;
    let profiler = device.create_profiler(ProfilerDecl::new().window(WINDOW))?;
    let frame = device.zone(profiler, "frame");
    let copy = device.zone(profiler, "copy");

    for index in 0..FRAMES {
        let zones = profiler;
        // The Frame presents the Acquired Image without drawing into it, because this example
        // measures the copy and not what the Window shows. The present reads the image in the
        // present layout, so the recording moves it there.
        let outcome = device.frame(
            &mut swapchain,
            &[],
            move |image, command_buffer, resolver| {
                present_transition(resolver, command_buffer, image);
                let _frame = resolver.profile(zones, frame);
                let _copy = resolver.profile(zones, copy);
                let source = resolver.buffer(source).expect("the source buffer is live");
                let destination = resolver
                    .buffer(destination)
                    .expect("the destination buffer is live");
                // SAFETY: both buffers were created on this Gpu with the usages a copy reads and
                // writes, the Command Buffer is still recording, and the region is the whole of both
                // buffers, which are `SIZE` bytes each.
                unsafe {
                    resolver.device().cmd_copy_buffer2(
                        command_buffer,
                        &vk::CopyBufferInfo2::default()
                            .src_buffer(source)
                            .dst_buffer(destination)
                            .regions(&[vk::BufferCopy2::default().size(SIZE as u64)]),
                    );
                }
            },
        )?;
        if outcome == PresentOutcome::RecreateSwapchain {
            swapchain = device.create_swapchain()?;
        }
        if index % WINDOW == WINDOW - 1 {
            std::thread::sleep(Duration::from_millis(250));
            let report = device.profiler_report(profiler);
            for zone in &report.zones {
                println!(
                    "{}: {} Samples, median {:?}, max {:?}",
                    zone.name, zone.samples, zone.median, zone.max
                );
            }
        }
    }

    device.destroy_buffer(source);
    device.destroy_buffer(destination);
    Ok(())
}

/// Records the transition of the Acquired Image into the layout a present reads.
fn present_transition(
    resolver: &backend::Resolver,
    command_buffer: vk::CommandBuffer,
    image: backend::ImageHandle,
) {
    let raw = resolver.image(image).expect("the Acquired Image is live");
    let barrier = vk::ImageMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ)
        .old_layout(vk::ImageLayout::UNDEFINED)
        .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
        .image(raw)
        .subresource_range(
            vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(vk::REMAINING_MIP_LEVELS)
                .layer_count(vk::REMAINING_ARRAY_LAYERS),
        );
    let barriers = [barrier];
    let dependency = vk::DependencyInfo::default().image_memory_barriers(&barriers);
    // SAFETY: `command_buffer` is recording on the device that owns `raw`, and the barrier and
    // the dependency that names it outlive the call.
    unsafe {
        resolver
            .device()
            .cmd_pipeline_barrier2(command_buffer, &dependency);
    }
}

/// Opens a hidden Window, and returns it with the Event Loop that owns it.
///
/// # Panics
///
/// When the process already holds an Event Loop, and when the Window does not open.
fn open_hidden_window() -> (EventLoop<()>, Window) {
    let mut event_loop = EventLoop::new().expect("the winit Event Loop opens on the main thread");
    let mut opener = Opener { window: None };
    for _ in 0..PUMP_ATTEMPTS {
        event_loop.pump_app_events(Some(PUMP_TIMEOUT), &mut opener);
        if let Some(window) = opener.window.take() {
            return (event_loop, window);
        }
    }
    panic!("the winit Window opens");
}

/// Opens the Window the first time winit asks for one.
#[derive(Debug)]
struct Opener {
    window: Option<Window>,
}

impl ApplicationHandler for Opener {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        self.window = Some(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("nanofate tracy")
                        .with_visible(false)
                        .with_inner_size(WINDOW_SIZE),
                )
                .expect("a hidden winit Window opens"),
        );
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}
