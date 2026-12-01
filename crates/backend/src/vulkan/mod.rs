//! The Vulkan rendering backend's public surface.
//!
//! A program opens a [`Device`] from a [`PhysicalDevice`] found through an [`Instance`], declares
//! and creates resources on it, records work into a [`Frame`] with an [`Api`], and presents through
//! a [`Swapchain`].
//!
//! Declarations describe a resource before it exists and are built by chaining: a required
//! constructor ([`BufferDecl::gpu`], [`ImageDecl::new`], [`ImageSize::image2d`],
//! [`RasterPipelineDecl::new`], [`PipelineBlendDecl::blend`], [`SamplerDecl::nearest`]) followed by
//! the options the resource needs. Every option returns the declaration, so the chain stays one
//! expression.
//!
//! Creation returns a handle: [`BufferHandle`], [`ImageHandle`], [`GraphicsPipelineHandle`],
//! [`ComputePipelineHandle`], [`SyncHandle`]. Handles name slots in pools owned by the Device, so a
//! handle cannot dangle; destroying a resource queues it for Deferred Destruction and the slot is
//! reused once the Gpu has finished with it.
//!
//! Errors are reported as [`BackendError`](crate::BackendError), and the raw Vulkan types are
//! reachable as [`vk`].

pub use api::{Api, Attachment, Descriptor, Draw, RenderApi};
pub use buffer::{BufferDecl, BufferHandle, BufferSlice, DeviceAddress};
pub use device::{Anisotropy, Device, Frame, SamplerDecl};
pub use image::{ImageDecl, ImageHandle, ImageSize, ImageViewDecl};
pub use instance::{Instance, PhysicalDevice, PhysicalDeviceInfo, VulkanDecl};
pub use shaders::{
    AttachmentLayoutDecl, ComputePipelineHandle, ComputeShader, FragmentShader,
    GraphicsPipelineHandle, PipelineBlendDecl, RasterPipelineDecl, VertexShader,
};
pub use swapchain::{Acquired, AcquiredImage, PresentOutcome, Swapchain};
pub use sync::{Sync, SyncHandle};

mod api;
mod buffer;
mod command_buffer;
mod device;
mod drop_list;
mod frame;
mod image;
mod instance;
mod shaders;
mod swapchain;
mod sync;
mod wrapper;

use ash::vk;

pub(crate) use buffer::{BufferDataPool, BufferPool};
pub(crate) use drop_list::DropList;
pub(crate) use image::ImagePool;
pub(crate) use shaders::{CompiledPipeline, ComputePipelinePool, GraphicsPipelinePool};
pub(crate) use sync::SyncPool;

pub(crate) type GpuAllocator = gpu_alloc::GpuAllocator<vk::DeviceMemory>;
pub(crate) type GpuMemoryBlock = gpu_alloc::MemoryBlock<vk::DeviceMemory>;
