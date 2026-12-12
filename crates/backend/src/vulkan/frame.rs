// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    mem,
    sync::atomic::{AtomicU64, Ordering},
};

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
pub(crate) struct SyncPoint {
    pub(crate) sync: vk::Semaphore,
    pub(crate) value: u64,
}

/// The command pool, the Deferred Destruction queue and the one Sync of one slot of the rotation.
pub(crate) struct FrameState {
    deferred: DeferredDestruction,
    command_pool: CommandBufferPool,
    pub(crate) sync: vk::Semaphore,
    value: AtomicU64,
}

impl FrameState {
    pub(crate) fn new(device: &ash::Device) -> Result<Self, BackendError> {
        Ok(Self {
            deferred: Default::default(),
            command_pool: Default::default(),
            sync: TimelineSemaphoreWrapper::new(device)?.take(),
            value: AtomicU64::new(0),
        })
    }

    /// Names the next point of the Frame's Sync. The caller signals it in a submission it already
    /// makes, and the Frame waits for it when the slot is opened again.
    pub(crate) fn mark(&self) -> SyncPoint {
        SyncPoint {
            sync: self.sync,
            value: self.value.fetch_add(1, Ordering::Relaxed) + 1,
        }
    }

    /// Gives back a point that no submission signalled, so the Frame does not wait for it.
    pub(crate) fn unmark(&self, point: SyncPoint) {
        let _ = self.value.compare_exchange(
            point.value,
            point.value - 1,
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    }

    pub(crate) fn wait_and_reset(
        &mut self,
        device: &ash::Device,
        acceleration_structure: &ash::khr::acceleration_structure::Device,
        allocator: &mut GpuAllocator,
    ) -> Result<(), BackendError> {
        let value = *self.value.get_mut();
        if value > 0 {
            // SAFETY: `sync` is the timeline semaphore `new` created on this device, and it
            // lives in `self` for the call. The two arrays hold one element each, so the semaphore
            // and value counts agree, and both temporaries outlive the call.
            unsafe {
                device.wait_semaphores(
                    &vk::SemaphoreWaitInfo::default()
                        .semaphores(&[self.sync])
                        .values(&[value]),
                    u64::MAX,
                )
            }
            .map_err(BackendError::from_vk)?;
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
