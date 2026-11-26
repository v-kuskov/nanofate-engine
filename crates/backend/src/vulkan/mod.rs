mod device;
mod instance;
mod swapchain;

use ash::vk;
pub use device::*;
pub use instance::*;
pub use swapchain::*;

pub(crate) type GpuAllocator = gpu_alloc::GpuAllocator<vk::DeviceMemory>;
pub(crate) type GpuMemoryBlock = gpu_alloc::MemoryBlock<vk::DeviceMemory>;
