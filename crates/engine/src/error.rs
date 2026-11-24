use ash::vk;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error("Vulkan error: {0:?}")]
    Vulkan(#[from] vk::Result),
    #[error("Failed to load vulkan: {0:?}")]
    VulaknLoadFailed(#[from] ash::LoadingError),
}
