// SPDX-License-Identifier: GPL-3.0-or-later

use std::mem::{self, ManuallyDrop};

use parking_lot::Mutex;

use ash::vk;

use crate::{
    BackendError,
    vulkan::{
        DeferredDestruction, GpuAllocator, command_buffer::CommandBufferPool, profiler::Profiler,
    },
};

/// One of the two Device Frames the Gpu rotates through: its command pool, its Deferred Destruction
/// queue, and the Fence that marks the work it submitted.
///
/// The Device Frame also remembers whether it holds a Submission. A Frame that never submits, such
/// as one whose Acquired Image reported `NeedRecreate`, leaves a Fence that nothing will raise, so
/// the next `wait_and_reset` must not wait on it.
pub(crate) struct DeviceFrame {
    deferred: DeferredDestruction,
    command_pool: CommandBufferPool,
    fence: vk::Fence,
    submitted: bool,
    /// The Sessions the Submission of this Device Frame measured. `wait_and_reset` reads them once
    /// the Fence is signalled, so the Gpu has written their timestamps.
    sessions: Mutex<Vec<(Profiler, usize)>>,
}

impl DeviceFrame {
    pub(crate) fn new(device: &ash::Device) -> Result<Self, BackendError> {
        Ok(Self {
            deferred: Default::default(),
            command_pool: Default::default(),
            // SAFETY: `device` is the Gpu that owns this Device Frame, and the create info is a
            // local value that outlives the call. `None` matches the default allocation
            // callbacks the Vulkan Instance was created with.
            fence: unsafe {
                device.create_fence(
                    &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                    None,
                )?
            },
            submitted: false,
            sessions: Mutex::new(Vec::new()),
        })
    }

    pub(crate) fn wait_and_reset(
        &mut self,
        device: &ash::Device,
        acceleration_structure: &ash::khr::acceleration_structure::Device,
        allocator: &mut GpuAllocator,
    ) -> Result<(), BackendError> {
        if self.submitted {
            // SAFETY: `self.fence` is a fence this Gpu created, and `&mut self` proves no other
            // thread waits on it, because one recording owns a Device Frame at a time. `true`
            // waits for every fence of the slice and `u64::MAX` waits without a timeout.
            unsafe { device.wait_for_fences(&[self.fence], true, u64::MAX) }?;
            self.submitted = false;
        }
        let sessions = mem::take(&mut *self.sessions.lock());
        for (profiler, session) in sessions {
            profiler.read_session(session);
        }
        // SAFETY: `self.fence` was created on `device`, and no Submission holds it here: either
        // the wait above returned for the last Submission that raised it, or this Device Frame
        // submitted nothing since `DeviceFrame::new` created the Fence signaled. The reset is
        // legal in both cases, and it leaves the Fence unsignaled for the next Submission of this
        // Device Frame, which `vkQueueSubmit2` requires.
        unsafe { device.reset_fences(&[self.fence]) }?;
        self.command_pool.reset(device);
        self.deferred
            .clear(device, acceleration_structure, allocator);
        Ok(())
    }

    pub(crate) fn fence(&self) -> vk::Fence {
        self.fence
    }

    /// Records the Sessions the Submission of this Device Frame measured.
    pub(crate) fn set_sessions(&self, sessions: Vec<(Profiler, usize)>) {
        *self.sessions.lock() = sessions;
    }

    /// Reads the Sessions of this Device Frame once the Gpu signalled its Fence.
    pub(crate) fn read_sessions_if_done(&self, device: &ash::Device) {
        let mut sessions = self.sessions.lock();
        if sessions.is_empty() || !self.submitted {
            return;
        }
        // SAFETY: `self.fence` is a fence this Gpu created with default allocation callbacks, and
        // `&self` keeps it alive for the call.
        match unsafe { device.get_fence_status(self.fence) } {
            Ok(true) => {}
            _ => return,
        }
        for (profiler, session) in mem::take(&mut *sessions) {
            profiler.read_session(session);
        }
    }

    /// Marks the Device Frame as holding a Submission, so the next `wait_and_reset` waits for the
    /// Fence before it resets it.
    pub(crate) fn mark_submitted(&mut self) {
        self.submitted = true;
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
        self.sessions.lock().clear();
        self.destroy_now(device);
    }

    /// Disposes the command pool and destroys the fence, and leaves the Deferred Destruction queue
    /// to the caller.
    fn destroy_now(&mut self, device: &ash::Device) {
        self.command_pool.dispose(device);
        // SAFETY: `fence` came from `DeviceFrame::new`, which creates it on `device` with default
        // allocation callbacks, so `None` matches. `destroy_now` runs once per Device Frame: the
        // Gpu waits idle before `dispose`, and no Submission references a Device Frame that no Gpu
        // took.
        unsafe { device.destroy_fence(self.fence, None) };
    }
}

/// A Device Frame that destroys itself when dropped.
///
/// `GraphicsDevice::new` builds the Device Frames first and then runs many fallible steps. `take`
/// hands a Device Frame to the Gpu. `Drop` destroys a Device Frame that no Gpu took, so a later
/// failure leaves no Vulkan object behind.
///
/// The wrapper borrows the `ash::Device`, so it lives only while the Gpu is built: a Device Frame
/// stored in the Gpu cannot borrow the device that the Gpu owns.
#[must_use]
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
        // SAFETY: `this` wraps `self` and is never dropped, so the `frame` field is still
        // initialized and is moved out exactly once; `self` is consumed here, so the `Drop` impl
        // below never runs for it.
        unsafe { ManuallyDrop::take(&mut this.frame) }
    }
}

impl Drop for DeviceFrameWrapper<'_> {
    fn drop(&mut self) {
        // SAFETY: `Drop::drop` runs at most once per value, and the only other place that moves the
        // frame out is `take`, which consumes `self` so `Drop` cannot follow it; the field is
        // therefore initialized here and is taken exactly once.
        let mut frame = unsafe { ManuallyDrop::take(&mut self.frame) };
        // The Deferred Destruction queue is empty: only a Device Frame that a Gpu runs queues a
        // resource, and no Gpu took this one.
        frame.destroy_now(self.device);
    }
}
