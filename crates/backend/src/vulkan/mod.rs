mod buffer;
mod device;
mod drop_list;
mod instance;
mod swapchain;
mod wrapper;

use ash::vk;
pub use buffer::*;
pub use device::*;
pub use drop_list::*;
pub use instance::*;
pub use swapchain::*;
pub use wrapper::*;

pub(crate) type GpuAllocator = gpu_alloc::GpuAllocator<vk::DeviceMemory>;
pub(crate) type GpuMemoryBlock = gpu_alloc::MemoryBlock<vk::DeviceMemory>;

pub trait VulkanHandle {
    type Target: vk::Handle;
    fn handle(&self) -> Self::Target;
}
