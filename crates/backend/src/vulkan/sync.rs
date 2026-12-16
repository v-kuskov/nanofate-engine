// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;
use containers::{SparsePool, decl_handle};

use crate::{
    BackendError,
    vulkan::{GraphicsDevice, wrapper::TimelineSemaphoreWrapper},
};

decl_handle!(
    /// A handle to a Sync of a Gpu.
    pub struct SyncHandle
);
/// One Sync: its timeline semaphore and the value the last submission signalled.
pub(crate) type SyncPool = SparsePool<SyncHandle, vk::Semaphore>;

/// Where submitted work has got to: one point of a Sync's timeline.
///
/// The caller owns the numbering. [`SyncHandle::point`] names the point a Sync starts from, and
/// [`SubmitHandle::bump`] names the next one.
///
/// A point is reached once work signals its Sync at that value or higher.
/// [`GraphicsDevice::frame`](crate::GraphicsDevice::frame) waits on the points it is given and
/// signals no point a caller holds, so a point above the first stays unreached, and a wait on it
/// hangs.
///
/// A wait on a SubmitHandle holds later work back until the Gpu reaches that point at the
/// Pipeline Stage the handle names. [`SubmitHandle::at`] names a narrower stage, so a wait does
/// not hold back stages that do not read what the point publishes.
#[derive(Debug, Clone, Copy)]
pub struct SubmitHandle {
    pub(crate) handle: SyncHandle,
    pub(crate) stage: vk::PipelineStageFlags2,
    pub(crate) count: u64,
}

impl SyncHandle {
    /// The first point of this Sync, at the value the Sync starts from.
    ///
    /// [`SubmitHandle::bump`] names the points after it.
    pub fn point(self) -> SubmitHandle {
        SubmitHandle {
            handle: self,
            stage: vk::PipelineStageFlags2::ALL_COMMANDS,
            count: 0,
        }
    }
}

impl SubmitHandle {
    /// The handle of the Sync this point belongs to.
    pub fn handle(self) -> SyncHandle {
        self.handle
    }

    /// The timeline value of the Sync this point names.
    ///
    /// Work that signals this point signals its Sync at this value, so the value orders the point
    /// against the ones [`bump`](SubmitHandle::bump) names.
    pub fn value(self) -> u64 {
        self.count
    }

    /// The next point of the same Sync.
    #[must_use]
    pub fn bump(self) -> Self {
        Self {
            count: self.count + 1,
            ..self
        }
    }

    /// The same point, waited on at `stage` instead of at every command stage.
    ///
    /// A narrower stage never makes the submission that signalled the point finish earlier; it only
    /// lets the waiting work start the stages that do not read what the point publishes.
    #[must_use]
    pub fn at(self, stage: vk::PipelineStageFlags2) -> Self {
        Self { stage, ..self }
    }
}

impl GraphicsDevice {
    /// Creates a Sync and returns its [`SyncHandle`], with the timeline value at zero.
    ///
    /// # Errors
    /// Returns an error when the driver fails to create the Sync, for example
    /// [`BackendError::OutOfDeviceMemory`], and [`BackendError::TooManyObjects`] when the Sync
    /// pool holds no free slot.
    pub fn create_sync(&self) -> Result<SyncHandle, BackendError> {
        let semaphore = TimelineSemaphoreWrapper::new(self.raw())?;
        self.pools
            .write()
            .syncs
            .insert(semaphore.take())
            .map_err(|semaphore| {
                // SAFETY: `semaphore` is the timeline semaphore `TimelineSemaphoreWrapper::new`
                // created on this device with default allocation callbacks, which `None` matches,
                // and it never entered the `syncs` pool, so nothing else destroys it.
                unsafe { self.raw().destroy_semaphore(semaphore, None) };
                BackendError::TooManyObjects
            })
    }

    /// Frees the Sync `handle` names once the Gpu finished the work that could use it.
    ///
    /// The Sync joins Deferred Destruction, so a handle that names no live Sync is ignored rather
    /// than being an error.
    pub fn destroy_sync(&self, handle: SyncHandle) {
        self.syncs_to_destroy.lock().insert(handle);
    }

    /// Reports whether the Gpu has reached `point`, without blocking the caller.
    ///
    /// A point is monotone: once this reports `true` it keeps reporting `true`, and it implies that
    /// the work behind the point completed too.
    ///
    /// # Errors
    /// Returns [`BackendError::InvalidSyncHandle`] when `point` names no live Sync, and other
    /// mapped Vulkan results when the query fails.
    pub fn is_reached(&self, point: SubmitHandle) -> Result<bool, BackendError> {
        let semaphore = *self
            .pools
            .read()
            .syncs
            .get(point.handle)
            .ok_or(BackendError::InvalidSyncHandle(point.handle))?;
        // SAFETY: `semaphore` was copied out of the live `syncs` pool, which holds only
        // semaphores `create_sync` made on this device, and a Sync leaves the pool only when
        // Deferred Destruction frees it, so the handle names a timeline semaphore that is alive for
        // the call.
        let value = unsafe { self.raw().get_semaphore_counter_value(semaphore) }?;
        Ok(value >= point.count)
    }

    /// Blocks the host until the Gpu reaches `sync`'s value.
    ///
    /// # Errors
    /// Returns [`BackendError::InvalidSyncHandle`] when `sync` names no live Sync, and other
    /// mapped Vulkan results when the wait itself fails.
    pub fn wait_sync(&self, sync: SubmitHandle) -> Result<(), BackendError> {
        let semaphore = *self
            .pools
            .read()
            .syncs
            .get(sync.handle)
            .ok_or(BackendError::InvalidSyncHandle(sync.handle))?;
        // SAFETY: `semaphore` is a timeline semaphore of this device, the only kind the host may
        // wait on, and it is alive for the call because it was read from the live `syncs` pool.
        // The two arrays hold one element each, so the semaphore and value counts agree, and both
        // temporaries outlive the call.
        unsafe {
            self.device.wait_semaphores(
                &vk::SemaphoreWaitInfo::default()
                    .semaphores(&[semaphore])
                    .values(&[sync.count]),
                u64::MAX,
            )
        }?;
        Ok(())
    }
}
