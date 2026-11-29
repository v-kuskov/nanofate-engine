use std::sync::Arc;

use ::backend::vk::PipelineStageFlags2;
use ::backend::vulkan::{BufferDecl, Device, SemaphoreDecl, TimelineSemaphore};

const RELEASE_ROUNDS: usize = 3;
const PUMP_FRAMES: usize = 8;
const DROPPED_BUFFERS: usize = 4;
const DRAIN_FRAMES: usize = 2;
const BUFFER_SIZE: usize = 256;

fn finished_decl(finished: TimelineSemaphore) -> SemaphoreDecl<'static> {
    SemaphoreDecl::timeline(&finished, PipelineStageFlags2::ALL_COMMANDS)
}

fn imitate_submit(
    context: &str,
    device: &Arc<Device>,
    wait_finished: Option<TimelineSemaphore>,
    signal_finished: Option<TimelineSemaphore>,
) {
    let wait: Vec<SemaphoreDecl> = wait_finished.map(finished_decl).into_iter().collect();
    let signal: Vec<SemaphoreDecl> = signal_finished.map(finished_decl).into_iter().collect();
    device
        .api()
        .unwrap_or_else(|error| panic!("{context}: api: {error}"))
        .submit(&[], &[])
        .unwrap_or_else(|error| panic!("{context}: present batch: {error}"));
    device
        .api()
        .unwrap_or_else(|error| panic!("{context}: api: {error}"))
        .submit(&wait, &signal)
        .unwrap_or_else(|error| panic!("{context}: main batch: {error}"));
}

fn pump(
    context: &str,
    device: &Arc<Device>,
    wait_finished: Option<TimelineSemaphore>,
) -> TimelineSemaphore {
    let frame = device
        .frame()
        .unwrap_or_else(|error| panic!("{context}: frame: {error}"));
    let finished = frame.frame_finished();
    imitate_submit(context, device, wait_finished, Some(finished));
    frame.end();
    finished
}

fn create_and_drop_gpu_buffer(context: &str, device: &Arc<Device>) {
    device
        .create_gpu_buffer(BufferDecl::new(BUFFER_SIZE).storage())
        .unwrap_or_else(|error| panic!("{context}: create: {error}"));
}

pub fn frame_acquire_grants_frame_resources(device: &Arc<Device>) {
    let frame = device
        .frame()
        .unwrap_or_else(|error| panic!("acquire: {error}"));
    let finished = frame.frame_finished();
    assert_eq!(finished.count, 1, "signal value");
    imitate_submit("submit", device, None, Some(finished));
    frame.end();
    let second = pump("rotate 1", device, Some(finished));
    pump("rotate 2", device, Some(second));
}

pub fn frame_end_releases_frame(device: &Arc<Device>) {
    let mut wait_finished = None;
    for round in 0..RELEASE_ROUNDS {
        let context = format!("round {round}");
        wait_finished = Some(pump(&context, device, wait_finished));
    }
    pump("finish", device, wait_finished);
}

pub fn frame_pump_many_frames(device: &Arc<Device>) {
    let mut wait_finished = None;
    for cycle in 0..PUMP_FRAMES {
        let context = format!("cycle {cycle}");
        wait_finished = Some(pump(&context, device, wait_finished));
    }
    pump("finish", device, wait_finished);
}

pub fn frame_pump_drains_deferred_destruction(device: &Arc<Device>) {
    let mut wait_finished = None;
    for drop_cycle in 0..DROPPED_BUFFERS {
        let context = format!("drop {drop_cycle}");
        create_and_drop_gpu_buffer(&context, device);
        wait_finished = Some(pump(&context, device, wait_finished));
    }
    for drain_cycle in 0..DRAIN_FRAMES {
        let context = format!("drain {drain_cycle}");
        wait_finished = Some(pump(&context, device, wait_finished));
    }
    create_and_drop_gpu_buffer("final", device);
    pump("finish", device, wait_finished);
}
