use std::marker::PhantomData;

use arrayvec::ArrayVec;
use ash::vk;

use crate::{BackendError, vulkan::Device};

const MAX_WAITS: usize = 8;

pub struct Api<'a> {
    device: &'a ash::Device,
    queue: vk::Queue,
}

#[derive(Debug, Clone, Copy)]
pub enum Semaphore {
    Binary(vk::Semaphore),
    Timeline(vk::Semaphore, u64),
}

#[derive(Debug, Clone, Copy)]
pub struct SemaphoreDecl<'a> {
    semaphore: Semaphore,
    stage_mask: vk::PipelineStageFlags2,
    _phantom: PhantomData<&'a ()>,
}

impl<'a> SemaphoreDecl<'a> {
    pub fn new(semaphore: Semaphore, stage_mask: vk::PipelineStageFlags2) -> Self {
        Self {
            semaphore,
            stage_mask,
            _phantom: PhantomData,
        }
    }

    fn build(&'a self) -> vk::SemaphoreSubmitInfo<'a> {
        match self.semaphore {
            Semaphore::Binary(semaphore) => vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .stage_mask(self.stage_mask),
            Semaphore::Timeline(semaphore, value) => vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .stage_mask(self.stage_mask)
                .value(value),
        }
    }
}

pub enum Signal {
    BinarySemaphore(vk::Semaphore),
    TimelineSemaphore(vk::Semaphore, u64),
}

impl<'a> Api<'a> {
    pub fn submit(
        self,
        command_buffer: vk::CommandBuffer,
        fence: vk::Fence,
        wait: &[SemaphoreDecl],
        signal: &[SemaphoreDecl],
    ) -> Result<(), BackendError> {
        Ok(unsafe {
            self.device.queue_submit2(
                self.queue,
                &[vk::SubmitInfo2::default()
                    .signal_semaphore_infos(
                        &signal
                            .iter()
                            .map(SemaphoreDecl::build)
                            .collect::<ArrayVec<_, MAX_WAITS>>(),
                    )
                    .wait_semaphore_infos(
                        &wait
                            .iter()
                            .map(SemaphoreDecl::build)
                            .collect::<ArrayVec<_, MAX_WAITS>>(),
                    )
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(command_buffer)
                    ])],
                fence,
            )
        }?)
    }
}

impl Device {
    pub fn api<'a>(&'a self) -> Api<'a> {
        Api {
            device: self.device(),
            queue: self.main_queue().queue,
        }
    }
}
