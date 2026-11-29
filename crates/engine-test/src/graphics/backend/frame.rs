use std::sync::Arc;

use ::backend::vk::{
    self, CommandBuffer, CommandBufferBeginInfo, CommandBufferUsageFlags, Fence, Handle,
    PipelineStageFlags2,
};
use ::backend::vulkan::{BufferDecl, Device, Frame, Semaphore, SemaphoreDecl};

const RELEASE_ROUNDS: usize = 3;
const PUMP_FRAMES: usize = 8;
const DROPPED_BUFFERS: usize = 4;
const DRAIN_FRAMES: usize = 2;
const BUFFER_SIZE: usize = 256;

fn record(context: &str, device: &Arc<Device>, command_buffer: CommandBuffer) {
    let begin = CommandBufferBeginInfo::default().flags(CommandBufferUsageFlags::ONE_TIME_SUBMIT);
    unsafe {
        device
            .device()
            .begin_command_buffer(command_buffer, &begin)
            .unwrap_or_else(|error| panic!("{context}: begin: {error:?}"));
        device
            .device()
            .end_command_buffer(command_buffer)
            .unwrap_or_else(|error| panic!("{context}: end: {error:?}"));
    }
}

fn semaphore_decl(semaphore: vk::Semaphore) -> SemaphoreDecl<'static> {
    SemaphoreDecl::new(
        Semaphore::Binary(semaphore),
        PipelineStageFlags2::ALL_COMMANDS,
    )
}

fn imitate_submit(
    context: &str,
    device: &Arc<Device>,
    frame: &Frame,
    wait_finished: Option<vk::Semaphore>,
    signal_finished: Option<vk::Semaphore>,
) {
    let wait: Vec<SemaphoreDecl> = wait_finished.map(semaphore_decl).into_iter().collect();
    let signal: Vec<SemaphoreDecl> = signal_finished.map(semaphore_decl).into_iter().collect();
    device
        .api()
        .submit(frame.present_command_buffer(), Fence::null(), &[], &[])
        .unwrap_or_else(|error| panic!("{context}: present batch: {error}"));
    device
        .api()
        .submit(frame.main_command_buffer(), frame.fence(), &wait, &signal)
        .unwrap_or_else(|error| panic!("{context}: main batch: {error}"));
}

fn pump(
    context: &str,
    device: &Arc<Device>,
    wait_finished: Option<vk::Semaphore>,
) -> vk::Semaphore {
    let frame = device
        .frame()
        .unwrap_or_else(|error| panic!("{context}: frame: {error}"));
    let main = frame.main_command_buffer();
    let present = frame.present_command_buffer();
    record(context, device, main);
    record(context, device, present);
    let signal_finished = frame.render_finished_semaphore();
    imitate_submit(
        context,
        device,
        &frame,
        wait_finished,
        Some(signal_finished),
    );
    frame.end();
    signal_finished
}

fn finish_chain(context: &str, device: &Arc<Device>, wait_finished: Option<vk::Semaphore>) {
    let frame = device
        .frame()
        .unwrap_or_else(|error| panic!("{context}: frame: {error}"));
    let main = frame.main_command_buffer();
    let present = frame.present_command_buffer();
    record(context, device, main);
    record(context, device, present);
    imitate_submit(context, device, &frame, wait_finished, None);
    frame.end();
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
    let main = frame.main_command_buffer();
    let present = frame.present_command_buffer();
    assert!(!main.is_null(), "main command buffer");
    assert!(!present.is_null(), "present command buffer");
    assert!(
        !frame.render_finished_semaphore().is_null(),
        "render-finished semaphore"
    );
    assert!(!frame.fence().is_null(), "fence");
    assert_ne!(main, present, "distinct command buffers");
    record("main", device, main);
    record("present", device, present);
    let signal_finished = frame.render_finished_semaphore();
    imitate_submit("submit", device, &frame, None, Some(signal_finished));
    frame.end();
    finish_chain("finish", device, Some(signal_finished));
}

pub fn frame_end_releases_frame(device: &Arc<Device>) {
    let mut wait_finished = None;
    for round in 0..RELEASE_ROUNDS {
        let context = format!("round {round}");
        wait_finished = Some(pump(&context, device, wait_finished));
    }
    finish_chain("finish", device, wait_finished);
}

pub fn frame_pump_many_frames(device: &Arc<Device>) {
    let mut wait_finished = None;
    for cycle in 0..PUMP_FRAMES {
        let context = format!("cycle {cycle}");
        wait_finished = Some(pump(&context, device, wait_finished));
    }
    finish_chain("finish", device, wait_finished);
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
    finish_chain("finish", device, wait_finished);
}
