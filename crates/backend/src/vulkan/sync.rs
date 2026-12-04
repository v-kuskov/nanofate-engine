use std::sync::atomic::{AtomicU64, Ordering};

use ash::vk;
use containers::{SparsePool, decl_handle};

use crate::{
    BackendError,
    error::VkResultExt,
    vulkan::{GraphicsDevice, wrapper::TimelineSemaphoreWrapper},
};

decl_handle!(
    /// A handle to a Sync of a Gpu.
    pub struct SyncHandle
);
/// One Sync: its timeline semaphore and the value the last submission signalled.
pub(crate) struct SyncData {
    pub(crate) semaphore: vk::Semaphore,
    pub(crate) next: AtomicU64,
}

impl SyncData {
    pub(crate) fn next_value(&self) -> u64 {
        self.next.fetch_add(1, Ordering::Relaxed) + 1
    }
}

pub(crate) type SyncPool = SparsePool<SyncHandle, SyncData>;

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
/// A SubmitHandle is handed out by [`CommandBuffer::submit`](crate::vulkan::CommandBuffer::submit),
/// which assigns the timeline value the submission signals. It cannot be constructed by the caller,
/// so a point that no submission will ever reach cannot be waited on.
///
/// A point always names work that is already submitted: a submission allocates its timeline values
/// while it holds its queue, so no point can name work queued behind the submission that waits on
/// it, and a wait can never close a cycle.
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

impl SubmitHandle {
    /// The handle of the Sync this point belongs to.
    pub fn handle(&self) -> SyncHandle {
        self.handle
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
        Ok(self.syncs.write().insert(SyncData {
            semaphore: semaphore.take(),
            next: AtomicU64::new(0),
        }))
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
        let semaphore = self
            .syncs
            .read()
            .get(sync.handle)
            .ok_or(BackendError::InvalidSyncHandle(sync.handle))?
            .semaphore;
        unsafe {
            self.device.wait_semaphores(
                &vk::SemaphoreWaitInfo::default()
                    .semaphores(&[semaphore])
                    .values(&[sync.count]),
                u64::MAX,
            )
        }
        .vk()?;
        Ok(())
    }
}
