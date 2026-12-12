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

/// The pipeline stage a Sync point waits at.
///
/// A submission always signals its Syncs at [`PipelineStage::AllCommands`], so a point publishes as
/// soon as everything submitted before it is done. The stage on a [`SubmitHandle`] narrows what a
/// wait on that point holds back, so stages that do not read the published work can start early.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PipelineStage {
    /// Every command stage.
    AllCommands,
    /// The transfer stage: copies.
    Transfer,
    /// The compute shader stage: Dispatches.
    ComputeShader,
    /// The task shader stage: task shaders that feed mesh shaders.
    TaskShader,
    /// The mesh shader stage: mesh shaders that emit primitives themselves.
    MeshShader,
    /// Every graphics stage.
    AllGraphics,
    /// The ray tracing shader stage: ray generation, hit, miss and callable shaders.
    RayTracingShader,
    /// The acceleration structure build stage: Acceleration Structure builds and copies.
    AccelerationStructureBuild,
    /// The vertex shader stage: vertex shading.
    VertexShader,
    /// The fragment shader stage: fragment shading.
    FragmentShader,
    /// The vertex input stage: reading vertex data.
    VertexInput,
    /// The index input stage: reading index data.
    IndexInput,
    /// The draw indirect stage: reading Draw Call parameters, both for vertex and for mesh draws.
    DrawIndirect,
    /// The color attachment output stage: writing color Attachments.
    ColorAttachmentOutput,
    /// The early fragment tests stage: depth reads before fragment shading.
    EarlyFragmentTests,
    /// The late fragment tests stage: depth writes after fragment shading.
    LateFragmentTests,
}

impl PipelineStage {
    pub(crate) fn to_vk(self) -> vk::PipelineStageFlags2 {
        match self {
            Self::AllCommands => vk::PipelineStageFlags2::ALL_COMMANDS,
            Self::Transfer => vk::PipelineStageFlags2::TRANSFER,
            Self::ComputeShader => vk::PipelineStageFlags2::COMPUTE_SHADER,
            Self::TaskShader => vk::PipelineStageFlags2::TASK_SHADER_EXT,
            Self::MeshShader => vk::PipelineStageFlags2::MESH_SHADER_EXT,
            Self::AllGraphics => vk::PipelineStageFlags2::ALL_GRAPHICS,
            Self::RayTracingShader => vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            Self::AccelerationStructureBuild => {
                vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR
            }
            Self::VertexShader => vk::PipelineStageFlags2::VERTEX_SHADER,
            Self::FragmentShader => vk::PipelineStageFlags2::FRAGMENT_SHADER,
            Self::VertexInput => vk::PipelineStageFlags2::VERTEX_INPUT,
            Self::IndexInput => vk::PipelineStageFlags2::INDEX_INPUT,
            Self::DrawIndirect => vk::PipelineStageFlags2::DRAW_INDIRECT,
            Self::ColorAttachmentOutput => vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            Self::EarlyFragmentTests => vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS,
            Self::LateFragmentTests => vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
        }
    }
}

/// Where submitted work has got to: one point of a Sync's timeline.
///
/// The caller owns the numbering. [`SyncHandle::point`] names the point a Sync starts from, and
/// [`SubmitHandle::bump`] names the next one, so a caller tracks work it is about to submit by
/// bumping a point per item: submit the batch signalling the last point, and every earlier point
/// of the same Sync is reached when that batch is.
///
/// A point is reached once a submission signals its Sync at that value or higher, so a point that
/// no submission signals is never reached and waiting on it hangs.
///
/// A wait on a SubmitHandle holds later work back until the Gpu reaches that point at the
/// [`PipelineStage`] the handle names. [`SubmitHandle::at`] names a narrower stage, so a wait does
/// not hold back stages that do not read what the point publishes.
#[derive(Debug, Clone, Copy)]
pub struct SubmitHandle {
    pub(crate) handle: SyncHandle,
    pub(crate) stage: PipelineStage,
    pub(crate) count: u64,
}

impl SyncHandle {
    /// The first point of this Sync, at the value the Sync starts from.
    ///
    /// [`SubmitHandle::bump`] names the points after it.
    pub fn point(self) -> SubmitHandle {
        SubmitHandle {
            handle: self,
            stage: PipelineStage::AllCommands,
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
    /// A submission that signals this point signals its Sync at this value, so the value orders the
    /// point against the ones [`bump`](SubmitHandle::bump) names.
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
    pub fn at(self, stage: PipelineStage) -> Self {
        Self { stage, ..self }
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
        Ok(self.pools.write().syncs.insert(semaphore.take()))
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
    /// A point is monotone: once this reports `true` it keeps reporting `true`, and it implies the
    /// work the submission waited on has completed too.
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
        let value = unsafe { self.raw().get_semaphore_counter_value(semaphore) }
            .map_err(BackendError::from_vk)?;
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
        }
        .map_err(BackendError::from_vk)?;
        Ok(())
    }
}
