// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    mem::{self, ManuallyDrop},
    ops::Deref,
};

use ash::vk;

use crate::{
    BackendError,
    vulkan::{
        DeferredDestruction, GpuAllocator, command_buffer::CommandBufferPool,
        wrapper::TimelineSemaphoreWrapper,
    },
};

pub(crate) struct FrameState {
    deferred: DeferredDestruction,
    command_pool: CommandBufferPool,
    completion: Vec<vk::Semaphore>,
    values: Vec<u64>,
    round: u64,
}

pub(crate) struct FrameStateWrapper<'a> {
    device: &'a ash::Device,
    frame: ManuallyDrop<FrameState>,
}

impl<'a> FrameStateWrapper<'a> {
    pub(crate) fn new(device: &'a ash::Device, queue_count: u32) -> Result<Self, BackendError> {
        Ok(Self {
            device,
            frame: ManuallyDrop::new(FrameState::new(device, queue_count)?),
        })
    }

    pub(crate) fn take(self) -> FrameState {
        let mut this = ManuallyDrop::new(self);
        // SAFETY: `this` is a `ManuallyDrop` around the whole wrapper, so the wrapper's `Drop`
        // never runs and never touches `frame`. `take` moves the `FrameState` out once, and
        // `this` is not used again, so the value is neither read twice nor dropped.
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
    pub(crate) fn new(device: &ash::Device, queue_count: u32) -> Result<Self, BackendError> {
        let mut completion = Vec::with_capacity(queue_count as usize);
        for _ in 0..queue_count {
            match TimelineSemaphoreWrapper::new(device) {
                Ok(semaphore) => completion.push(semaphore.take()),
                Err(err) => {
                    completion.drain(..).for_each(|semaphore| {
                        // SAFETY: each semaphore in `completion` came from
                        // `TimelineSemaphoreWrapper::new(device)`, which creates it on this
                        // device with default allocation callbacks, so `None` matches. The Frame
                        // is not built, so no submission references these semaphores and `drain`
                        // frees each exactly once.
                        unsafe { device.destroy_semaphore(semaphore, None) }
                    });
                    return Err(err);
                }
            }
        }
        Ok(Self {
            command_pool: Default::default(),
            deferred: Default::default(),
            values: vec![0; completion.len()],
            completion,
            round: 0,
        })
    }

    /// The Sync the queue at `index` signals once this Frame's work on that queue is complete.
    pub(crate) fn completion(&self, index: usize) -> vk::Semaphore {
        self.completion[index]
    }

    /// The round the Frame is entering, which is the value every queue signals for it.
    pub(crate) fn next_round(&mut self) -> u64 {
        self.round += 1;
        let round = self.round;
        self.values.iter_mut().for_each(|value| *value = round);
        round
    }

    pub(crate) fn wait_and_reset(
        &mut self,
        device: &ash::Device,
        acceleration_structure: &ash::khr::acceleration_structure::Device,
        allocator: &mut GpuAllocator,
    ) -> Result<(), BackendError> {
        // SAFETY: `completion` holds the timeline semaphores this Frame's queues signal, and
        // `values` is built with one entry per semaphore and updated to the current round, so the
        // two slices agree in length. The semaphores are children of `device` and live in
        // `self` for the call.
        unsafe {
            device
                .wait_semaphores(
                    &vk::SemaphoreWaitInfo::default()
                        .semaphores(&self.completion)
                        .values(&self.values),
                    u64::MAX,
                )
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

    fn destroy_vk_objects(&mut self, device: &ash::Device) {
        self.completion.drain(..).for_each(|semaphore| {
            // SAFETY: every semaphore in `completion` was created by
            // `TimelineSemaphoreWrapper::new(device)` on this device with default allocation
            // callbacks, which `None` matches, and `drain` takes each handle once, so none is
            // destroyed twice.
            unsafe { device.destroy_semaphore(semaphore, None) }
        });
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
