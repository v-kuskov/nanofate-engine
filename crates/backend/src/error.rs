use ash::vk;
use thiserror::Error;

use crate::vulkan::{
    BufferHandle, ComputePipelineHandle, GraphicsPipelineHandle, ImageHandle, SyncHandle,
};

#[derive(Debug, Error)]
pub enum BackendError {
    #[error("Vulkan loading failed")]
    VulkanLoadFiled,
    #[error("Out of host memory")]
    OutOfHostMemory,
    #[error("Out of device memory")]
    OutOfDeviceMemory,
    #[error("Too many objects")]
    TooManyObjects,
    #[error("No compatible memory")]
    NoCompataibleMemory,
    #[error("Memory map failed")]
    MemoryMapFailed,
    #[error("Cannot map {buffer_size}-byte buffer as type of size {type_size}")]
    MapTypeSizeMismatch {
        buffer_size: usize,
        type_size: usize,
    },
    #[error("No surface present in headless mode")]
    NoSurface,
    #[error("Native window already in use")]
    NativeWindowInUse,
    #[error("Validation failed")]
    ValidationFailed,
    #[error("Failed to reflect shader")]
    ReflectionError(#[from] rspirv_reflect::ReflectError),
    #[error("Invalid buffer handle {0:?}")]
    InvalidBufferHandle(BufferHandle),
    #[error("Invalid image handle {0:?}")]
    InvalidImageHandle(ImageHandle),
    #[error("Invalid graphics pipeline handle {0:?}")]
    InvalidGraphicsPipelineHandle(GraphicsPipelineHandle),
    #[error("Invalid compute pipeline handle {0:?}")]
    InvalidComputePipelineHandle(ComputePipelineHandle),
    #[error("Invalid compute pipeline handle {0:?}")]
    InvalidSyncHandle(SyncHandle),
}

impl From<vk::Result> for BackendError {
    fn from(value: vk::Result) -> Self {
        match value {
            vk::Result::ERROR_OUT_OF_HOST_MEMORY => Self::OutOfHostMemory,
            vk::Result::ERROR_OUT_OF_DEVICE_MEMORY => Self::OutOfDeviceMemory,
            vk::Result::ERROR_TOO_MANY_OBJECTS => Self::TooManyObjects,
            vk::Result::ERROR_MEMORY_MAP_FAILED => Self::MemoryMapFailed,
            vk::Result::ERROR_NATIVE_WINDOW_IN_USE_KHR => Self::NativeWindowInUse,
            vk::Result::ERROR_VALIDATION_FAILED_EXT => Self::ValidationFailed,
            _ => panic!("Unexpected Vulakn error: {:?}", value),
        }
    }
}

impl From<ash::LoadingError> for BackendError {
    fn from(_value: ash::LoadingError) -> Self {
        Self::VulkanLoadFiled
    }
}

impl From<gpu_alloc::AllocationError> for BackendError {
    fn from(value: gpu_alloc::AllocationError) -> Self {
        match value {
            gpu_alloc::AllocationError::OutOfDeviceMemory => Self::OutOfDeviceMemory,
            gpu_alloc::AllocationError::OutOfHostMemory => Self::OutOfHostMemory,
            gpu_alloc::AllocationError::NoCompatibleMemoryTypes => Self::NoCompataibleMemory,
            gpu_alloc::AllocationError::TooManyObjects => Self::TooManyObjects,
        }
    }
}

impl From<gpu_alloc::MapError> for BackendError {
    fn from(value: gpu_alloc::MapError) -> Self {
        match value {
            gpu_alloc::MapError::OutOfDeviceMemory => BackendError::OutOfDeviceMemory,
            gpu_alloc::MapError::OutOfHostMemory => BackendError::OutOfHostMemory,
            _ => BackendError::MemoryMapFailed,
        }
    }
}
