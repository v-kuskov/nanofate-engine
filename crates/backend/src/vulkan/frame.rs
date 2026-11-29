use std::{
    mem::{self, ManuallyDrop},
    ops::Deref,
};

use crate::{
    BackendError,
    vulkan::{DropList, GpuAllocator, TimelineSemaphore, command_buffer::CommandBufferPool},
};

pub struct DeviceFrame {
    drop_list: DropList,
    command_pool: CommandBufferPool,
    pub frame_finished: TimelineSemaphore,
}

pub struct DeviceFrameWrapper<'a> {
    device: &'a ash::Device,
    frame: ManuallyDrop<DeviceFrame>,
}

impl<'a> DeviceFrameWrapper<'a> {
    pub fn new(device: &'a ash::Device) -> Result<Self, BackendError> {
        Ok(Self {
            device,
            frame: ManuallyDrop::new(DeviceFrame::new(device)?),
        })
    }

    pub fn take(self) -> DeviceFrame {
        let mut this = ManuallyDrop::new(self);
        unsafe { ManuallyDrop::take(&mut this.frame) }
    }
}

impl<'a> Drop for DeviceFrameWrapper<'a> {
    fn drop(&mut self) {
        self.frame.destroy_vk_objects(self.device);
    }
}

impl<'a> Deref for DeviceFrameWrapper<'a> {
    type Target = DeviceFrame;

    fn deref(&self) -> &Self::Target {
        &self.frame
    }
}

impl DeviceFrame {
    pub(crate) fn new(device: &ash::Device) -> Result<Self, BackendError> {
        let frame_finished = TimelineSemaphore::new(device)?;
        Ok(Self {
            frame_finished,
            command_pool: Default::default(),
            drop_list: Default::default(),
        })
    }

    pub(crate) fn wait_and_reset(
        &mut self,
        device: &ash::Device,
        allocator: &mut GpuAllocator,
    ) -> Result<(), BackendError> {
        self.frame_finished.wait(device)?;
        self.command_pool.reset(device)?;
        self.frame_finished.count += 1;
        self.drop_list.clear(device, allocator);
        Ok(())
    }

    pub(crate) fn push_drop_list(&mut self, drop_list: DropList) {
        self.drop_list = drop_list;
    }

    pub fn swap_command_pool(&mut self, pool: &mut CommandBufferPool) {
        mem::swap(&mut self.command_pool, pool);
    }

    fn destroy_vk_objects(&self, device: &ash::Device) {
        self.frame_finished.dispose(device);
    }

    pub(crate) fn dispose(&mut self, device: &ash::Device, allocator: &mut GpuAllocator) {
        self.drop_list.clear(device, allocator);
        self.command_pool.dispose(device);
        self.destroy_vk_objects(device);
    }
}
