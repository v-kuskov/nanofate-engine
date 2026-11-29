use std::{mem::ManuallyDrop, ops::Deref};

use ash::vk;
use parking_lot::Mutex;

use crate::{
    BackendError,
    vulkan::{
        DropList, GpuAllocator,
        wrapper::{CommandPoolWrapper, FenceWrapper, SemaphoreWrapper},
    },
};

pub struct DeviceFrame {
    pool: vk::CommandPool,
    drop_list: Mutex<DropList>,
    pub(crate) fence: vk::Fence,
    pub main_cb: vk::CommandBuffer,
    pub present_cb: vk::CommandBuffer,
    pub render_finished: vk::Semaphore,
}

pub struct DeviceFrameWrapper<'a> {
    device: &'a ash::Device,
    frame: ManuallyDrop<DeviceFrame>,
}

impl<'a> DeviceFrameWrapper<'a> {
    pub fn new(device: &'a ash::Device, family_index: u32) -> Result<Self, BackendError> {
        Ok(Self {
            device,
            frame: ManuallyDrop::new(DeviceFrame::new(device, family_index)?),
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
    pub(crate) fn new(device: &ash::Device, family_index: u32) -> Result<Self, BackendError> {
        let pool = CommandPoolWrapper::new(
            device,
            &vk::CommandPoolCreateInfo::default()
                .flags(vk::CommandPoolCreateFlags::TRANSIENT)
                .queue_family_index(family_index),
        )?;
        let render_finished = SemaphoreWrapper::new(device, &vk::SemaphoreCreateInfo::default())?;
        let fence = FenceWrapper::new(
            device,
            &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
        )?;
        let cbs = unsafe {
            device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(*pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(2),
            )
        }?;
        Ok(Self {
            pool: pool.take(),
            main_cb: cbs[0],
            present_cb: cbs[1],
            render_finished: render_finished.take(),
            fence: fence.take(),
            drop_list: Default::default(),
        })
    }

    pub(crate) fn wait_and_reset(
        &self,
        device: &ash::Device,
        allocator: &mut GpuAllocator,
    ) -> Result<(), BackendError> {
        unsafe {
            device.wait_for_fences(&[self.fence], true, u64::MAX)?;
            device.reset_fences(&[self.fence])?;
            device.reset_command_pool(self.pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)?
        };
        self.drop_list.lock().clear(device, allocator);
        Ok(())
    }

    pub(crate) fn prepare(&self, drop_list: DropList) {
        *self.drop_list.lock() = drop_list;
    }

    fn destroy_vk_objects(&self, device: &ash::Device) {
        unsafe {
            device.destroy_command_pool(self.pool, None);
            device.destroy_semaphore(self.render_finished, None);
            device.destroy_fence(self.fence, None);
        }
    }

    pub(crate) fn dispose(&self, device: &ash::Device, allocator: &mut GpuAllocator) {
        self.drop_list.lock().clear(device, allocator);
        self.destroy_vk_objects(device);
    }
}
