// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::HashMap,
    thread::{self, ThreadId},
};

use ash::vk;
use parking_lot::Mutex;

use crate::{BackendError, vulkan::wrapper::CommandPoolWrapper};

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
            // SAFETY: `self.pool` was created by `CommandBufferAllocator::new` on this same
            // `device` and carries its queue family index, so the pool is a child of the device
            // the call is made on. The allocate info is a value that outlives the call, and the
            // returned handles are owned by `self` from here on.
            let mut cbs = unsafe {
                device.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(self.pool)
                        .command_buffer_count(COMMAND_BUFFER_ALLOCATE_GRANULARITY)
                        .level(vk::CommandBufferLevel::PRIMARY),
                )
            }
            .map_err(BackendError::from_vk)?;
            self.all.extend_from_slice(&cbs);
            let command_buffer = cbs
                .pop()
                .expect("the driver returns the number of command buffers it was asked for");
            self.free.extend_from_slice(&cbs);
            command_buffer
        };
        Ok(command_buffer)
    }

    pub(crate) fn reset(&mut self, device: &ash::Device) -> Result<(), BackendError> {
        // SAFETY: `self.pool` is a child of `device`. The only caller is
        // `FrameState::wait_and_reset`, which resets after it waited on the completion semaphores
        // of the Frame, so no command buffer allocated from the pool is pending and the reset is
        // legal.
        unsafe {
            device.reset_command_pool(self.pool, vk::CommandPoolResetFlags::RELEASE_RESOURCES)
        }
        .map_err(BackendError::from_vk)?;
        self.free.clear();
        self.free.extend_from_slice(&self.all);
        Ok(())
    }

    pub(crate) fn dispose(self, device: &ash::Device) {
        // SAFETY: `self.pool` is a child of `device` and was created with default allocation
        // callbacks, which `None` matches. `dispose` consumes `self`, so no command buffer
        // allocated from the pool is reachable afterwards and Vulkan frees them with the pool.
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
