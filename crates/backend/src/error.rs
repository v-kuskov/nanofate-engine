// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use ash::vk;
use thiserror::Error;

use crate::vulkan::{
    AccelerationStructureHandle, BufferHandle, CompactionQueryHandle, ComputePipelineHandle,
    GraphicsPipelineHandle, ImageHandle, MeshPipelineHandle, RayTracingPipelineHandle, SyncHandle,
};

/// Everything a backend operation can fail with.
///
/// The set is not exhaustive, so a match on it needs a wildcard arm. Errors with no meaningful
/// recovery are not reported here: a lost Gpu and an out-of-date Swapchain panic, because the
/// caller has no way to continue past them.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum BackendError {
    /// The Vulkan loader or one of the entry points it must provide is missing.
    #[error("Vulkan loading failed: {0}")]
    VulkanLoadFailed(#[source] VulkanLoad),
    /// The host ran out of memory.
    #[error("Out of host memory")]
    OutOfHostMemory,
    /// The Gpu ran out of memory.
    #[error("Out of device memory")]
    OutOfDeviceMemory,
    /// The Gpu refuses to hold more objects of this kind.
    #[error("Too many objects")]
    TooManyObjects,
    /// No memory type of the Gpu satisfies the requested usage.
    #[error("No compatible memory")]
    NoCompatibleMemory,
    /// Host-visible memory could not be mapped into host address space.
    #[error("Memory map failed")]
    MemoryMapFailed,
    /// The mapped type is larger than the buffer it was asked to map.
    #[error("Cannot map {buffer_size}-byte buffer as type of size {type_size}")]
    MapTypeSizeMismatch {
        /// Size of the buffer that was to be mapped, in bytes.
        buffer_size: usize,
        /// Size of the type the buffer was to be viewed as, in bytes.
        type_size: usize,
    },
    /// A Swapchain was asked for on a headless Vulkan Instance, which has no surface to present to.
    #[error("No surface present in headless mode")]
    NoSurface,
    /// The surface has zero extent, so no Swapchain can be built for it; the window is minimized or hidden.
    #[error("Surface has zero extent; window is minimized or hidden")]
    ZeroExtent,
    /// The native window is already owned by another Swapchain.
    #[error("Native window already in use")]
    NativeWindowInUse,
    /// A validation layer rejected the call.
    #[error("Validation failed")]
    ValidationFailed,
    /// The Descriptor Pool holds no set of the size that the caller asked for.
    #[error("The descriptor pool is full")]
    DescriptorPoolFull,
    /// The driver rejected the SPIR-V of a Shader.
    #[error("The driver rejected the shader")]
    ShaderRejected,
    /// A Vulkan object failed to initialize.
    #[error("Vulkan initialization failed")]
    InitializationFailed,
    /// A Vulkan layer that was asked for is not available.
    #[error("Requested layer not present")]
    LayerNotPresent,
    /// A Vulkan extension that was asked for is not available.
    #[error("Requested extension not present")]
    ExtensionNotPresent,
    /// A Vulkan feature that was asked for is not supported.
    #[error("Requested feature not present")]
    FeatureNotPresent,
    /// The installed driver cannot provide the Vulkan version the backend requires.
    #[error("Incompatible driver")]
    IncompatibleDriver,
    /// Vulkan reported an error that maps to nothing more specific.
    #[error("Unknown Vulkan error")]
    Unknown,
    /// The surface is no longer valid and has to be rebuilt.
    #[error("Surface lost")]
    SurfaceLost,
    /// The SPIR-V code of a Shader could not be reflected.
    #[error("Failed to reflect shader")]
    ReflectionError(#[from] rspirv_reflect::ReflectError),
    /// The BufferHandle names no live buffer.
    #[error("Invalid buffer handle {0:?}")]
    InvalidBufferHandle(BufferHandle),
    /// The ImageHandle names no live Image.
    #[error("Invalid image handle {0:?}")]
    InvalidImageHandle(ImageHandle),
    /// The GraphicsPipelineHandle names no live raster Pipeline.
    #[error("Invalid graphics pipeline handle {0:?}")]
    InvalidGraphicsPipelineHandle(GraphicsPipelineHandle),
    /// The MeshPipelineHandle names no live Mesh Pipeline.
    #[error("Invalid mesh pipeline handle {0:?}")]
    InvalidMeshPipelineHandle(MeshPipelineHandle),
    /// The ComputePipelineHandle names no live compute Pipeline.
    #[error("Invalid compute pipeline handle {0:?}")]
    InvalidComputePipelineHandle(ComputePipelineHandle),
    /// The RayTracingPipelineHandle names no live Ray Tracing Pipeline.
    #[error("Invalid ray tracing pipeline handle {0:?}")]
    InvalidRayTracingPipelineHandle(RayTracingPipelineHandle),
    /// The AccelerationStructureHandle names no live Acceleration Structure.
    #[error("Invalid acceleration structure handle {0:?}")]
    InvalidAccelerationStructureHandle(AccelerationStructureHandle),
    /// The CompactionQueryHandle names no live compaction query.
    #[error("Invalid compaction query handle {0:?}")]
    InvalidCompactionQueryHandle(CompactionQueryHandle),
    /// The SyncHandle names no live Sync.
    #[error("Invalid sync handle {0:?}")]
    InvalidSyncHandle(SyncHandle),
}

impl BackendError {
    pub(crate) fn from_vk(value: vk::Result) -> Self {
        match value {
            vk::Result::ERROR_OUT_OF_HOST_MEMORY => Self::OutOfHostMemory,
            vk::Result::ERROR_OUT_OF_DEVICE_MEMORY => Self::OutOfDeviceMemory,
            vk::Result::ERROR_TOO_MANY_OBJECTS => Self::TooManyObjects,
            vk::Result::ERROR_NATIVE_WINDOW_IN_USE_KHR => Self::NativeWindowInUse,
            vk::Result::ERROR_VALIDATION_FAILED_EXT => Self::ValidationFailed,
            vk::Result::ERROR_OUT_OF_POOL_MEMORY | vk::Result::ERROR_FRAGMENTED_POOL => {
                Self::DescriptorPoolFull
            }
            vk::Result::ERROR_INVALID_SHADER_NV => Self::ShaderRejected,
            vk::Result::ERROR_INITIALIZATION_FAILED => Self::InitializationFailed,
            vk::Result::ERROR_LAYER_NOT_PRESENT => Self::LayerNotPresent,
            vk::Result::ERROR_EXTENSION_NOT_PRESENT => Self::ExtensionNotPresent,
            vk::Result::ERROR_FEATURE_NOT_PRESENT => Self::FeatureNotPresent,
            vk::Result::ERROR_INCOMPATIBLE_DRIVER => Self::IncompatibleDriver,
            vk::Result::ERROR_UNKNOWN => Self::Unknown,
            vk::Result::ERROR_SURFACE_LOST_KHR => Self::SurfaceLost,
            vk::Result::ERROR_DEVICE_LOST => panic!("Gpu lost: no recovery"),
            vk::Result::ERROR_OUT_OF_DATE_KHR => {
                panic!("Out-of-date must be handled by the swapchain flow")
            }
            _ => panic!("Unexpected Vulkan error: {value:?}"),
        }
    }
}

pub(crate) trait VkResultExt<T> {
    fn vk(self) -> Result<T, BackendError>;
}

impl<T> VkResultExt<T> for Result<T, vk::Result> {
    fn vk(self) -> Result<T, BackendError> {
        self.map_err(BackendError::from_vk)
    }
}

impl VkResultExt<()> for vk::Result {
    fn vk(self) -> Result<(), BackendError> {
        match self {
            vk::Result::SUCCESS => Ok(()),
            error => Err(BackendError::from_vk(error)),
        }
    }
}

impl From<ash::LoadingError> for BackendError {
    fn from(value: ash::LoadingError) -> Self {
        Self::VulkanLoadFailed(VulkanLoad(value))
    }
}

/// Why the Vulkan loader gave no Instance.
///
/// The ash error stays inside this crate: a caller reads the message through
/// `Display`, and never names the type.
#[derive(Debug)]
pub struct VulkanLoad(ash::LoadingError);

impl fmt::Display for VulkanLoad {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl std::error::Error for VulkanLoad {}

impl From<gpu_alloc::AllocationError> for BackendError {
    fn from(value: gpu_alloc::AllocationError) -> Self {
        match value {
            gpu_alloc::AllocationError::OutOfDeviceMemory => Self::OutOfDeviceMemory,
            gpu_alloc::AllocationError::OutOfHostMemory => Self::OutOfHostMemory,
            gpu_alloc::AllocationError::NoCompatibleMemoryTypes => Self::NoCompatibleMemory,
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
