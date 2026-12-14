// SPDX-License-Identifier: GPL-3.0-or-later

pub use acceleration_structure::{
    AabbsGeometry, AccelerationStructureBuild, AccelerationStructureDecl,
    AccelerationStructureHandle, CompactionQueryHandle, TrianglesGeometry,
};
pub use buffer::{BufferDecl, BufferHandle, BufferSlice};
pub use device::{Anisotropy, GraphicsDevice, Queue, SamplerDecl};
pub use image::{ImageDecl, ImageHandle, ImageSize, ImageViewDecl};
pub use instance::{
    PhysicalGraphicsDevice, PhysicalGraphicsDeviceInfo, VulkanInstance, VulkanInstanceDecl,
};
pub use limits::GraphicsLimits;
pub use profiler::{
    Label, ProfileReport, Profiler, ProfilerDecl, ZoneHandle, ZoneScope, ZoneStats,
};
pub use resolver::Resolver;
pub use shaders::{
    AttachmentFormatsDecl, ComputePipelineHandle, ComputeShader, FragmentShader,
    GraphicsPipelineHandle, MeshPipelineHandle, MeshShader, PipelineBlendDecl, RasterPipelineDecl,
    RayAnyHitShader, RayCallableShader, RayClosestHitShader, RayGenShader, RayIntersectionShader,
    RayMissShader, RayTracingGroup, RayTracingPipelineDecl, RayTracingPipelineHandle,
    ShaderBindingTable, TaskShader, VertexShader,
};
pub use swapchain::{PresentOutcome, Swapchain};
pub use sync::{SubmitHandle, SyncHandle};
pub use texture::TextureHandle;

/// Starts the Tracy client.
///
/// Does nothing without the `tracy` feature. Call it once before the first Frame to report Frames
/// and Zones to the [Tracy profiler](https://github.com/wolfpld/tracy).
pub fn start_tracy() {
    tracy::start();
}

mod acceleration_structure;
mod buffer;
mod command_buffer;
mod deferred_destruction;
mod device;
mod frame;
mod image;
mod instance;
mod limits;
mod profiler;
mod resolver;
mod session;
mod shaders;
mod swapchain;
mod sync;
mod texture;
mod tracy;
mod wrapper;

use ash::vk;

pub(crate) use acceleration_structure::{AccelerationStructurePool, CompactionQueryPool};
pub(crate) use buffer::{BufferDataPool, BufferPool};
pub(crate) use deferred_destruction::DeferredDestruction;
pub(crate) use device::ResourcePools;
pub(crate) use image::ImagePool;
pub(crate) use shaders::{
    ComputePipelinePool, GraphicsPipelinePool, MeshPipelinePool, RayTracingPipelinePool,
};
pub(crate) use sync::SyncPool;

pub(crate) type GpuAllocator = gpu_alloc::GpuAllocator<vk::DeviceMemory>;
pub(crate) type GpuMemoryBlock = gpu_alloc::MemoryBlock<vk::DeviceMemory>;
