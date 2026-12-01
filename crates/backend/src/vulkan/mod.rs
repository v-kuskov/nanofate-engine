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

pub(crate) use buffer::{BufferDataPool, BufferPool};
pub(crate) use drop_list::DropList;
pub(crate) use image::ImagePool;
pub(crate) use shaders::{CompiledPipeline, ComputePipelinePool, GraphicsPipelinePool};
pub(crate) use sync::SyncPool;

pub(crate) type GpuAllocator = gpu_alloc::GpuAllocator<vk::DeviceMemory>;
pub(crate) type GpuMemoryBlock = gpu_alloc::MemoryBlock<vk::DeviceMemory>;

pub trait VulkanHandle {
    type Target: vk::Handle;
    fn handle(&self) -> Self::Target;
}
