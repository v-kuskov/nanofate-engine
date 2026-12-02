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
/// A Sync is a timeline semaphore paired with the value to wait on or signal: the pipeline stage
/// the semaphore is waited on or signalled at, and the value its timeline has to reach.
/// [`Sync::bump`] advances the value by one for the next submission on the same semaphore.
#[derive(Debug, Clone, Copy)]
pub struct SubmitHandle {
    pub(crate) handle: SyncHandle,
    pub(crate) stage: vk::PipelineStageFlags2,
    pub(crate) count: u64,
}

impl SubmitHandle {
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

    /// The same handle with its count advanced by one.
    #[must_use]
    pub fn bump(mut self) -> Self {
        self.count += 1;
        self
    }
}

impl GraphicsDevice {
    /// Creates a Sync that waits on or signals `stage`, with its timeline value at zero.
    ///
    /// # Errors
    /// Returns an error when the driver fails to create the Sync, for example
    /// [`BackendError::OutOfDeviceMemory`].
    pub fn create_sync(&self, stage: vk::PipelineStageFlags2) -> Result<SyncHandle, BackendError> {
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
