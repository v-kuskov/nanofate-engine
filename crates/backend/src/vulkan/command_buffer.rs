use std::{
    collections::HashMap,
    thread::{self, ThreadId},
};

use ash::vk;
use parking_lot::Mutex;

use crate::{BackendError, error::VkResultExt, vulkan::wrapper::CommandPoolWrapper};

const COMMAND_BUFFER_ALLOCATE_GRANULARITY: u32 = 4;

struct CommandBufferAllocator {
    pool: vk::CommandPool,
    free: Vec<vk::CommandBuffer>,
    all: Vec<vk::CommandBuffer>,
}

impl CommandBufferAllocator {
    pub(crate) fn new(device: &ash::Device, queue_family_index: u32) -> Result<Self, BackendError> {
        let pool = CommandPoolWrapper::new(
            device,
            &vk::CommandPoolCreateInfo::default()
                .queue_family_index(queue_family_index)
                .flags(vk::CommandPoolCreateFlags::TRANSIENT),
        )?;
        Ok(Self {
            pool: pool.take(),
            free: Default::default(),
            all: Default::default(),
        })
    }

    pub(crate) fn allocate(
        &mut self,
        device: &ash::Device,
    ) -> Result<vk::CommandBuffer, BackendError> {
        let command_buffer = if let Some(command_buffer) = self.free.pop() {
            command_buffer
        } else {
            let mut cbs = unsafe {
                device.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(self.pool)
                        .command_buffer_count(COMMAND_BUFFER_ALLOCATE_GRANULARITY)
                        .level(vk::CommandBufferLevel::PRIMARY),
                )
            }
            .vk()?;
            self.all.extend_from_slice(&cbs);
            let command_buffer = cbs.pop().unwrap();
            self.free.extend_from_slice(&cbs);
            command_buffer
        };
        Ok(command_buffer)
    }

    pub(crate) fn reset(&mut self, device: &ash::Device) -> Result<(), BackendError> {
        unsafe {
            device.reset_command_pool(self.pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)
        }
        .vk()?;
        self.free.clear();
        self.free.extend_from_slice(&self.all);
        Ok(())
    }

    pub(crate) fn dispose(self, device: &ash::Device) {
        unsafe {
            device.destroy_command_pool(self.pool, None);
        }
    }
}

#[derive(Default)]
pub(crate) struct CommandBufferPool {
    allocators: Mutex<HashMap<(ThreadId, u32), CommandBufferAllocator>>,
}

impl CommandBufferPool {
    pub(crate) fn allocate(
        &self,
        device: &ash::Device,
        queue_family_index: u32,
    ) -> Result<vk::CommandBuffer, BackendError> {
        let mut allocators = self.allocators.lock();
        let key = (thread::current().id(), queue_family_index);
        let command_buffer = if let Some(allocator) = allocators.get_mut(&key) {
            allocator.allocate(device)?
        } else {
            let mut allocator = CommandBufferAllocator::new(device, queue_family_index)?;
            match allocator.allocate(device) {
                Ok(command_buffer) => {
                    allocators.insert(key, allocator);
                    command_buffer
                }
                Err(err) => {
                    allocator.dispose(device);
                    return Err(err);
                }
            }
        };
        Ok(command_buffer)
    }

    pub(crate) fn reset(&self, device: &ash::Device) {
        self.allocators
            .lock()
            .iter_mut()
            .for_each(|x| x.1.reset(device).expect("command pool reset must succeed"));
    }

    pub(crate) fn dispose(&mut self, device: &ash::Device) {
        self.allocators
            .get_mut()
            .drain()
            .for_each(|(_, allocator)| allocator.dispose(device));
    }
}
