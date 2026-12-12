// SPDX-License-Identifier: GPL-3.0-or-later

use std::mem;

use ash::vk;

use crate::{
    BackendError,
    vulkan::{
        DeferredDestruction, GpuAllocator, command_buffer::CommandBufferPool,
        wrapper::TimelineSemaphoreWrapper,
    },
};

/// The point of a Frame's Sync that marks the Frame's work.
#[derive(Debug, Clone, Copy)]
pub struct SyncPoint {
    pub(crate) sync: vk::Semaphore,
    pub(crate) value: u64,
}

/// One of the two Device Frames the Gpu rotates through: its command pool, its Deferred Destruction
/// queue and its one Sync.
pub(crate) struct FrameState {
    deferred: DeferredDestruction,
    command_pool: CommandBufferPool,
    pub(crate) sync: vk::Semaphore,
    value: u64,
}

impl FrameState {
    pub(crate) fn new(device: &ash::Device) -> Result<Self, BackendError> {
        Ok(Self {
            deferred: Default::default(),
            command_pool: Default::default(),
            sync: TimelineSemaphoreWrapper::new(device)?.take(),
            value: 0,
        })
    }

    pub(crate) fn wait_and_reset(
        &mut self,
        device: &ash::Device,
        acceleration_structure: &ash::khr::acceleration_structure::Device,
        allocator: &mut GpuAllocator,
    ) -> Result<(), BackendError> {
        if self.value > 0 {
            // SAFETY: `sync` is the timeline semaphore `new` created on this device, and it
            // lives in `self` for the call. The two arrays hold one element each, so the semaphore
            // and value counts agree, and both temporaries outlive the call.
            unsafe {
                device.wait_semaphores(
                    &vk::SemaphoreWaitInfo::default()
                        .semaphores(&[self.sync])
                        .values(&[self.value]),
                    u64::MAX,
                )
            }
            .map_err(BackendError::from_vk)?;
        }
        self.command_pool.reset(device);
        self.deferred
            .clear(device, acceleration_structure, allocator);
        self.value += 1;
        Ok(())
    }

    pub(crate) fn sync_point(&self) -> SyncPoint {
        SyncPoint {
            sync: self.sync,
            value: self.value,
        }
    }

    pub(crate) fn push_deferred_destruction(&mut self, deferred: DeferredDestruction) {
        self.deferred.merge(deferred);
    }

    pub(crate) fn swap_command_pool(&mut self, pool: &mut CommandBufferPool) {
        mem::swap(&mut self.command_pool, pool);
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
        // SAFETY: `sync` came from `TimelineSemaphoreWrapper::new(device)`, which creates it on
        // this device with default allocation callbacks, so `None` matches. `dispose` runs once
        // per Frame, and the device waits idle before it, so no submission still uses the
        // semaphore.
        unsafe { device.destroy_semaphore(self.sync, None) };
    }
}
