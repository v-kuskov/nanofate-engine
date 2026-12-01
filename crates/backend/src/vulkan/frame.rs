use std::{
    mem::{self, ManuallyDrop},
    ops::Deref,
};

use ash::vk;

use crate::{
    BackendError,
    vulkan::{DropList, GpuAllocator, command_buffer::CommandBufferPool, wrapper::FenceWrapper},
};

pub(crate) struct DeviceFrame {
    drop_list: DropList,
    command_pool: CommandBufferPool,
    pub(crate) fence: vk::Fence,
}

pub(crate) struct DeviceFrameWrapper<'a> {
    device: &'a ash::Device,
    frame: ManuallyDrop<DeviceFrame>,
}

impl<'a> DeviceFrameWrapper<'a> {
    pub(crate) fn new(device: &'a ash::Device) -> Result<Self, BackendError> {
        Ok(Self {
            device,
            frame: ManuallyDrop::new(DeviceFrame::new(device)?),
        })
    }

    pub(crate) fn take(self) -> DeviceFrame {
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
        let fence = FenceWrapper::new(
            device,
            &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
        )?;
        Ok(Self {
            command_pool: Default::default(),
            drop_list: Default::default(),
            fence: fence.take(),
        })
    }

    pub(crate) fn wait_and_reset(
        &mut self,
        device: &ash::Device,
        allocator: &mut GpuAllocator,
    ) -> Result<(), BackendError> {
        unsafe {
            device.wait_for_fences(&[self.fence], true, u64::MAX)?;
            device.reset_fences(&[self.fence])?;
        }
        self.command_pool.reset(device);
        self.drop_list.clear(device, allocator);
        Ok(())
    }

    pub(crate) fn push_drop_list(&mut self, drop_list: DropList) {
        self.drop_list.merge(drop_list);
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

    pub(crate) fn dispose(&mut self, device: &ash::Device, allocator: &mut GpuAllocator) {
        self.drop_list.clear(device, allocator);
        self.command_pool.dispose(device);
        self.destroy_vk_objects(device);
    }
}
