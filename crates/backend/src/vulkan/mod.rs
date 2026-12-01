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

pub use api::*;
use ash::vk;
pub use buffer::*;
pub use device::*;
pub(crate) use drop_list::*;
pub use image::*;
pub use instance::*;
pub use shaders::*;
pub use swapchain::*;
pub use sync::*;

pub(crate) type GpuAllocator = gpu_alloc::GpuAllocator<vk::DeviceMemory>;
pub(crate) type GpuMemoryBlock = gpu_alloc::MemoryBlock<vk::DeviceMemory>;

pub trait VulkanHandle {
    type Target: vk::Handle;
    fn handle(&self) -> Self::Target;
}
