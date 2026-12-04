//! The Vulkan rendering backend's public surface.
//!
//! A program opens a [`GraphicsDevice`] from a [`PhysicalGraphicsDevice`] found through a [`VulkanInstance`], declares
//! and creates resources on it, records work into a [`Frame`] with a [`CommandBuffer`], and
//! presents through a [`Swapchain`].
//!
//! Declarations describe a resource before it exists and are built by chaining: a required
//! constructor ([`BufferDecl::device`], [`ImageDecl::new`], [`ImageSize::image2d`],
//! [`RasterPipelineDecl::new`], [`PipelineBlendDecl::blend`], [`SamplerDecl::nearest`]) followed by
//! the options the resource needs. Every option returns the declaration, so the chain stays one
//! expression.
//!
//! Creation returns a handle: [`BufferHandle`], [`ImageHandle`], [`GraphicsPipelineHandle`],
//! [`MeshPipelineHandle`], [`ComputePipelineHandle`], [`RayTracingPipelineHandle`],
//! [`AccelerationStructureHandle`], [`SyncHandle`]. Handles name slots in pools owned by the Gpu, so a
//! handle cannot dangle; destroying a resource queues it for Deferred Destruction and the slot is
//! reused once the Gpu has finished with it.
//!
//! Ray tracing adds two resources of its own: an [`AccelerationStructure`](AccelerationStructureDecl)
//! holds the geometry a trace walks, and a Shader Binding Table is built with the Ray Tracing
//! Pipeline, so a [`CommandBuffer::bind_ray_tracing`] names only the pipeline and its Descriptors.
//!
//! Errors are reported as [`BackendError`](crate::BackendError).

pub use acceleration_structure::{
    AabbsGeometry, AccelerationStructureBuild, AccelerationStructureDecl,
    AccelerationStructureHandle, AccelerationStructureInstance, BuildFlags, BuildMode,
    CompactionQueryHandle, GeometryFlags, TrianglesGeometry, VertexFormat,
};
pub use api::{
    Attachment, Barrier, BufferAccess, BufferCopy, CommandBuffer, Descriptor, Dispatches, Draw,
    Draws, ImageAccess, ImageCopy, ImageRegion, MeshDraws, Queue, RenderPass, Scissor, Submission,
    Traces, Viewport,
};
pub use buffer::{BufferDecl, BufferHandle, BufferSlice, DeviceAddress};
pub use device::{Anisotropy, Frame, GraphicsDevice, SamplerDecl};
pub use format::Format;
pub use image::{ImageArea, ImageAspect, ImageDecl, ImageHandle, ImageSize};
pub use instance::{
    PhysicalGraphicsDevice, PhysicalGraphicsDeviceInfo, PhysicalGraphicsDeviceType, VulkanInstance,
    VulkanInstanceDecl,
};
pub use limits::GraphicsLimits;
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
mod shaders;
mod swapchain;
mod sync;
mod texture;
mod wrapper;

use ash::vk;

pub(crate) use acceleration_structure::{
    AccelerationStructurePool, CompactionQueryPool, MAX_GEOMETRIES,
};
pub(crate) use buffer::{BufferDataPool, BufferPool};
pub(crate) use deferred_destruction::DeferredDestruction;
pub(crate) use device::GpuQueue;
pub(crate) use image::ImagePool;
pub(crate) use shaders::{
    CompiledPipeline, ComputePipelinePool, GraphicsPipelinePool, MeshPipelinePool,
    RayTracingPipelinePool, ShaderBindingTable,
};
pub(crate) use sync::SyncPool;

pub(crate) type GpuAllocator = gpu_alloc::GpuAllocator<vk::DeviceMemory>;
pub(crate) type GpuMemoryBlock = gpu_alloc::MemoryBlock<vk::DeviceMemory>;
