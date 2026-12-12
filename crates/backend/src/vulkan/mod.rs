// SPDX-License-Identifier: GPL-3.0-or-later

pub use acceleration_structure::{
    AabbsGeometry, AccelerationStructureBuild, AccelerationStructureDecl,
    AccelerationStructureHandle, AccelerationStructureInstance, BuildFlags, BuildMode,
    CompactionQueryHandle, GeometryFlags, TrianglesGeometry, VertexFormat,
};
pub use api::{
    Attachment, Barrier, BufferAccess, BufferCopy, CommandBuffer, Descriptor, Dispatches, Draw,
    Draws, GraphicsDeviceApi, ImageAccess, ImageCopy, ImageRegion, MeshDraws, Queue, RenderPass,
    Scissor, Submission, Traces, Viewport,
};
pub use buffer::{BufferDecl, BufferHandle, BufferSlice, DeviceAddress};
pub use device::{Anisotropy, Frame, GraphicsDevice, SamplerDecl};
pub use format::Format;
pub use frame::SyncPoint;
pub use image::{ImageArea, ImageAspect, ImageDecl, ImageHandle, ImageSize};
pub use instance::{
    PhysicalGraphicsDevice, PhysicalGraphicsDeviceInfo, PhysicalGraphicsDeviceType, VulkanInstance,
    VulkanInstanceDecl,
};
pub use limits::GraphicsLimits;
pub use profiler::{
    Label, ProfileReport, Profiler, ProfilerDecl, ZoneHandle, ZoneScope, ZoneStats,
};
pub use shaders::{
    AttachmentFormatsDecl, BlendFactor, BlendOp, CompareOp, ComputePipelineHandle, ComputeShader,
    CullMode, FragmentShader, GraphicsPipelineHandle, MeshPipelineHandle, MeshShader,
    PipelineBlendDecl, RasterPipelineDecl, RayAnyHitShader, RayCallableShader, RayClosestHitShader,
    RayGenShader, RayIntersectionShader, RayMissShader, RayTracingGroup, RayTracingPipelineDecl,
    RayTracingPipelineFlags, RayTracingPipelineHandle, TaskShader, Topology, VertexShader,
};
pub use swapchain::{Acquired, AcquiredImage, PresentOutcome, Swapchain};
pub use sync::{PipelineStage, SubmitHandle, SyncHandle};
pub use texture::TextureHandle;

/// Starts the Tracy client.
///
/// Does nothing without the `tracy` feature. Call it once before the first Frame to report Frames
/// and Zones to the [Tracy profiler](https://github.com/wolfpld/tracy).
pub fn start_tracy() {
    tracy::start();
}

mod acceleration_structure;
mod api;
mod buffer;
mod command_buffer;
mod deferred_destruction;
mod device;
mod format;
mod frame;
mod image;
mod instance;
mod limits;
mod profiler;
mod shaders;
mod swapchain;
mod sync;
mod texture;
mod tracy;
mod wrapper;

use ash::vk;

pub(crate) use acceleration_structure::{
    AccelerationStructurePool, CompactionQueryPool, MAX_GEOMETRIES,
};
pub(crate) use buffer::{BufferDataPool, BufferPool};
pub(crate) use deferred_destruction::DeferredDestruction;
pub(crate) use device::{GpuQueue, ResourcePools};
pub(crate) use image::ImagePool;
pub(crate) use shaders::{
    CompiledPipeline, ComputePipelinePool, GraphicsPipelinePool, MeshPipelinePool,
    RayTracingPipelinePool, ShaderBindingTable,
};
pub(crate) use sync::SyncPool;

pub(crate) type GpuAllocator = gpu_alloc::GpuAllocator<vk::DeviceMemory>;
pub(crate) type GpuMemoryBlock = gpu_alloc::MemoryBlock<vk::DeviceMemory>;
