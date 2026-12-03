use std::{
    mem::{self, ManuallyDrop},
    ops::Deref,
};

use ash::vk;

use crate::{
    BackendError,
    error::VkResultExt,
    vulkan::{
        DeferredDestruction, GpuAllocator, command_buffer::CommandBufferPool, wrapper::FenceWrapper,
    },
};

pub(crate) struct FrameState {
    deferred: DeferredDestruction,
    command_pool: CommandBufferPool,
    pub(crate) fence: vk::Fence,
}

pub(crate) struct FrameStateWrapper<'a> {
    device: &'a ash::Device,
    frame: ManuallyDrop<FrameState>,
}

impl<'a> FrameStateWrapper<'a> {
    pub(crate) fn new(device: &'a ash::Device) -> Result<Self, BackendError> {
        Ok(Self {
            device,
            frame: ManuallyDrop::new(FrameState::new(device)?),
        })
    }

    pub(crate) fn take(self) -> FrameState {
        let mut this = ManuallyDrop::new(self);
        unsafe { ManuallyDrop::take(&mut this.frame) }
    }
}

impl<'a> Drop for FrameStateWrapper<'a> {
    fn drop(&mut self) {
        self.frame.destroy_vk_objects(self.device);
    }
}

impl<'a> Deref for FrameStateWrapper<'a> {
    type Target = FrameState;

    fn deref(&self) -> &Self::Target {
        &self.frame
    }
}

impl FrameState {
    pub(crate) fn new(device: &ash::Device) -> Result<Self, BackendError> {
        let fence = FenceWrapper::new(
            device,
            &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
        )?;
        Ok(Self {
            command_pool: Default::default(),
            deferred: Default::default(),
            fence: fence.take(),
        })
    }

    pub(crate) fn wait_and_reset(
        &mut self,
        device: &ash::Device,
        acceleration_structure: &ash::khr::acceleration_structure::Device,
        allocator: &mut GpuAllocator,
    ) -> Result<(), BackendError> {
        unsafe {
            device.wait_for_fences(&[self.fence], true, u64::MAX).vk()?;
            device.reset_fences(&[self.fence]).vk()?;
        }
        self.command_pool.reset(device);
        self.deferred
            .clear(device, acceleration_structure, allocator);
        Ok(())
    }

    pub(crate) fn push_deferred_destruction(&mut self, deferred: DeferredDestruction) {
        self.deferred.merge(deferred);
    }

    pub(crate) fn swap_command_pool(&mut self, pool: &mut CommandBufferPool) {
        mem::swap(&mut self.command_pool, pool);
    }

    fn destroy_vk_objects(&mut self, device: &ash::Device) {
        unsafe {
            device.destroy_fence(self.fence, None);
        }
        self.fence = vk::Fence::null();
    }

    pub(crate) fn dispose(
        &mut self,
        device: &ash::Device,
        acceleration_structure: &ash::khr::acceleration_structure::Device,
        allocator: &mut GpuAllocator,
    ) {
        self.deferred
            .clear(device, acceleration_structure, allocator);
        self.command_pool.dispose(device);
        self.destroy_vk_objects(device);
    }
}
