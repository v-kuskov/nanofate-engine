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
//! [`SyncHandle`]. Handles name slots in pools owned by the Gpu, so a
//! handle cannot dangle; destroying a resource queues it for Deferred Destruction and the slot is
//! reused once the Gpu has finished with it.
//!
//! Errors are reported as [`BackendError`](crate::BackendError).

pub use api::{
    Attachment, BufferAccess, BufferBarrier, BufferCopy, CommandBuffer, Descriptor, Draw,
    ImageAccess, ImageBarrier, ImageCopy, RenderPass,
};
pub use buffer::{BufferDecl, BufferHandle, BufferSlice, DeviceAddress};
pub use device::{Anisotropy, Frame, GraphicsDevice, SamplerDecl};
pub use format::Format;
pub use image::{ImageArea, ImageAspect, ImageDecl, ImageHandle, ImageSize, ImageViewDecl};
pub use instance::{
    PhysicalGraphicsDevice, PhysicalGraphicsDeviceInfo, VulkanInstance, VulkanInstanceDecl,
};
pub use shaders::{
    AttachmentFormatsDecl, BlendFactor, BlendOp, CompareOp, ComputePipelineHandle, ComputeShader,
    CullMode, FragmentShader, GraphicsPipelineHandle, MeshPipelineHandle, MeshShader,
    PipelineBlendDecl, RasterPipelineDecl, RayAnyHitShader, RayCallableShader, RayClosestHitShader,
    RayGenShader, RayIntersectionShader, RayMissShader, RayTracingGroup, RayTracingPipelineDecl,
    RayTracingPipelineHandle, TaskShader, Topology, VertexShader,
};
pub use swapchain::{Acquired, AcquiredImage, PresentOutcome, Swapchain};
pub use sync::{PipelineStage, SubmitHandle, SyncHandle};

mod api;
mod buffer;
mod command_buffer;
mod deferred_destruction;
mod device;
mod format;
mod frame;
mod image;
mod instance;
mod shaders;
mod swapchain;
mod sync;
mod texture;
mod wrapper;

use ash::vk;

pub(crate) use buffer::{BufferDataPool, BufferPool};
pub(crate) use deferred_destruction::DeferredDestruction;
pub(crate) use image::ImagePool;
pub(crate) use shaders::{
    CompiledPipeline, ComputePipelinePool, GraphicsPipelinePool, MeshPipelinePool,
    RayTracingPipelinePool,
};
pub(crate) use sync::SyncPool;

pub(crate) type GpuAllocator = gpu_alloc::GpuAllocator<vk::DeviceMemory>;
pub(crate) type GpuMemoryBlock = gpu_alloc::MemoryBlock<vk::DeviceMemory>;
