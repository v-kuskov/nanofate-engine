use std::marker::PhantomData;

use arrayvec::ArrayVec;
use ash::vk;

use crate::{
    BackendError,
    vulkan::{Device, wrapper::TimelineSemaphoreWrapper},
};

const MAX_WAITS: usize = 8;

#[derive(Debug, Clone, Copy)]
pub struct TimelineSemaphore {
    semaphore: vk::Semaphore,
    pub count: u64,
}

impl TimelineSemaphore {
    pub(crate) fn new(device: &ash::Device) -> Result<Self, BackendError> {
        let semaphore = TimelineSemaphoreWrapper::new(device)?;
        Ok(TimelineSemaphore {
            semaphore: semaphore.take(),
            count: 0,
        })
    }

    pub(crate) fn wait(&self, device: &ash::Device) -> Result<(), BackendError> {
        unsafe {
            device.wait_semaphores(
                &vk::SemaphoreWaitInfo::default()
                    .semaphores(&[self.semaphore])
                    .values(&[self.count]),
                u64::MAX,
            )
        }?;
        Ok(())
    }

    pub(crate) fn dispose(&self, device: &ash::Device) {
        unsafe { device.destroy_semaphore(self.semaphore, None) }
    }

    pub fn bump(mut self) -> Self {
        self.count += 1;
        self
    }
}

pub struct Api<'a> {
    device: &'a ash::Device,
    queue: vk::Queue,
    command_buffer: vk::CommandBuffer,
    #[allow(dead_code)]
    push_descriptors: &'a ash::khr::push_descriptor::Device,
}

#[derive(Debug, Clone, Copy)]
enum Semaphore {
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
    pub fn binary(semaphore: vk::Semaphore, stage_mask: vk::PipelineStageFlags2) -> Self {
        Self {
            semaphore: Semaphore::Binary(semaphore),
            stage_mask,
            _phantom: PhantomData,
        }
    }

    pub fn timeline(semaphore: &TimelineSemaphore, stage_mask: vk::PipelineStageFlags2) -> Self {
        Self {
            semaphore: Semaphore::Timeline(semaphore.semaphore, semaphore.count),
            stage_mask,
            _phantom: PhantomData,
        }
    }

    fn build(&'a self) -> vk::SemaphoreSubmitInfo<'a> {
        match self.semaphore {
            Semaphore::Binary(semaphore) => vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .stage_mask(self.stage_mask),
            Semaphore::Timeline(semaphore, count) => vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .stage_mask(self.stage_mask)
                .value(count),
        }
    }
}

impl<'a> Api<'a> {
    pub fn submit(
        self,
        wait: &[SemaphoreDecl],
        signal: &[SemaphoreDecl],
    ) -> Result<(), BackendError> {
        unsafe { self.device.end_command_buffer(self.command_buffer) }?;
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
                        vk::CommandBufferSubmitInfo::default().command_buffer(self.command_buffer)
                    ])],
                vk::Fence::null(),
            )
        }?)
    }
}

impl Device {
    pub fn api<'a>(&'a self) -> Result<Api<'a>, BackendError> {
        let command_buffer = self.allocate_command_buffer()?;
        unsafe {
            self.device().begin_command_buffer(
                command_buffer,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
        }?;
        Ok(Api {
            device: self.device(),
            queue: self.main_queue().queue,
            command_buffer,
            push_descriptors: self.push_descriptors(),
        })
    }

    pub fn create_timeline_semaphore(&self) -> Result<TimelineSemaphore, BackendError> {
        TimelineSemaphore::new(self.device())
    }

    pub fn destroy_timeline_semaphore(&self, semaphore: TimelineSemaphore) {
        semaphore.dispose(self.device());
    }
}
