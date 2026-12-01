use ash::vk;
use containers::{SparsePool, decl_handle};

use crate::{
    BackendError,
    vulkan::{Device, wrapper::TimelineSemaphoreWrapper},
};

decl_handle!(pub struct SyncHandle);
pub(crate) type SyncPool = SparsePool<SyncHandle, vk::Semaphore>;

/// A timeline semaphore handle paired with the value to wait on or signal.
#[derive(Debug, Clone, Copy)]
pub struct Sync {
    pub(crate) handle: SyncHandle,
    pub(crate) stage: vk::PipelineStageFlags2,
    pub(crate) count: u64,
}

impl Sync {
    /// The handle of the timeline semaphore this sync refers to.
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

impl Device {
    pub fn create_sync(&self, stage: vk::PipelineStageFlags2) -> Result<Sync, BackendError> {
        let semaphore = TimelineSemaphoreWrapper::new(self.device())?;
        Ok(Sync {
            handle: self.syncs.write().insert(semaphore.take()),
            stage,
            count: 0,
        })
    }

    pub fn destroy_sync(&self, handle: SyncHandle) {
        self.syncs_to_destroy.lock().insert(handle);
    }

    pub fn sync_wait(&self, sync: Sync) -> Result<(), BackendError> {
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
