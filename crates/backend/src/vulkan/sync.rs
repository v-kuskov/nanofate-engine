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
pub(crate) type SyncPool = SparsePool<SyncHandle, vk::Semaphore>;

/// Marks where submitted work has got to: the pipeline stage and the timeline value to wait on or
/// signal.
///
/// A SubmitHandle names one point of a Sync: its [`SyncHandle`], the pipeline stage to wait on or
/// signal at, and the value the timeline has to reach. [`SubmitHandle::bump`] advances the value
/// by one for the next submission on the same Sync.
#[derive(Debug, Clone, Copy)]
pub struct SubmitHandle {
    pub(crate) handle: SyncHandle,
    pub(crate) stage: vk::PipelineStageFlags2,
    pub(crate) count: u64,
}

impl SubmitHandle {
    /// Names the point zero of `handle`'s Sync timeline, waiting on or signalling at `stage`.
    #[must_use]
    pub fn new(handle: SyncHandle, stage: vk::PipelineStageFlags2) -> Self {
        Self {
            handle,
            stage,
            count: 0,
        }
    }

    /// The handle of the Sync this value refers to.
    pub fn handle(&self) -> SyncHandle {
        self.handle
    }

    /// The same SubmitHandle with its timeline value advanced by one.
    #[must_use]
    pub fn bump(mut self) -> Self {
        self.count += 1;
        self
    }
}

impl GraphicsDevice {
    /// Creates a Sync and returns its [`SyncHandle`], with the timeline value at zero.
    ///
    /// # Errors
    /// Returns an error when the driver fails to create the Sync, for example
    /// [`BackendError::OutOfDeviceMemory`].
    pub fn create_sync(&self) -> Result<SyncHandle, BackendError> {
        let semaphore = TimelineSemaphoreWrapper::new(self.raw())?;
        Ok(self.syncs.write().insert(semaphore.take()))
    }

    /// Frees the Sync `handle` names once the Gpu finished the work that could use it.
    ///
    /// The Sync joins Deferred Destruction, so a handle that names no live Sync is ignored rather
    /// than being an error.
    pub fn destroy_sync(&self, handle: SyncHandle) {
        self.syncs_to_destroy.lock().insert(handle);
    }

    /// Blocks the host until the Gpu reaches `sync`'s value.
    ///
    /// # Errors
    /// Returns [`BackendError::InvalidSyncHandle`] when `sync` names no live Sync, and other
    /// mapped Vulkan results when the wait itself fails.
    pub fn wait_sync(&self, sync: SubmitHandle) -> Result<(), BackendError> {
        let semaphore = *self
            .syncs
            .read()
            .get(sync.handle)
            .ok_or(BackendError::InvalidSyncHandle(sync.handle))?;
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
