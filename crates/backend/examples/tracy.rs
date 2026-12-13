// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs Gpu work in a loop and reports its timing to Tracy.
//!
//! Build with the `tracy` feature and connect the Tracy profiler to see the Frames and Zones:
//!
//! ```powershell
//! cargo run -p backend --example tracy --features tracy
//! ```
#![allow(
    unsafe_code,
    reason = "the example records raw Vulkan, and every cmd_* entry point is unsafe by the FFI"
)]

use std::time::Duration;

use backend::{BufferDecl, ProfilerDecl, Queue, VulkanInstance, VulkanInstanceDecl, vk};

const SIZE: usize = 256 * 1024;
const FRAMES: usize = 2400;
const WINDOW: usize = 120;

fn main() -> Result<(), backend::BackendError> {
    backend::start_tracy();
    let instance = VulkanInstance::new(VulkanInstanceDecl::new("nanofate tracy"))?;
    let physical = instance
        .physical_graphics_devices()?
        .into_iter()
        .next()
        .expect("a suitable Gpu");
    let device = instance.create_graphics_device(&physical)?;
    let source = device.create_buffer(BufferDecl::upload(SIZE as u32))?;
    let destination = device.create_buffer(BufferDecl::download(SIZE as u32))?;
    let profiler = device.create_profiler(ProfilerDecl::new().window(WINDOW))?;
    let frame = profiler.zone("frame");
    let copy = profiler.zone("copy");

    for index in 0..FRAMES {
        let zones = profiler.clone();
        device.submit(Queue::Main, &[], &[], move |command_buffer, resolver| {
            let _frame = resolver.profile(&zones, frame);
            let _copy = resolver.profile(&zones, copy);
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
        })?;
        if index % WINDOW == WINDOW - 1 {
            std::thread::sleep(Duration::from_millis(250));
            let report = profiler.report();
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
