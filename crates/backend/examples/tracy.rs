// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs Gpu work in a loop and reports its timing to Tracy.
//!
//! Build with the `tracy` feature and connect the Tracy profiler to see the Frames and Zones:
//!
//! ```powershell
//! cargo run -p backend --example tracy --features tracy
//! ```

use std::time::Duration;

use backend::{BufferCopy, BufferDecl, ProfilerDecl, VulkanInstance, VulkanInstanceDecl};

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
        {
            let frame_token = device.frame()?;
            let command_buffer = device.command_buffer()?;
            {
                let _frame = command_buffer.profile(&profiler, frame);
                let _copy = command_buffer.profile(&profiler, copy);
                command_buffer.copy_buffer_to_buffer(
                    source,
                    destination,
                    &[BufferCopy::whole(SIZE as u64)],
                )?;
            }
            command_buffer.submit(&[], &[])?;
            frame_token.end();
        }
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
