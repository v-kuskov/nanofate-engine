//! The Vulkan rendering backend: everything the game does on the Gpu.
//!
//! The crate owns one [`vulkan::GraphicsDevice`] opened from a [`vulkan::PhysicalGraphicsDevice`] through a
//! [`vulkan::VulkanInstance`]. The Gpu holds the Gpu Queue, the memory, and the lifetime of every
//! resource, so resources are created and destroyed through it and freed by Deferred Destruction
//! once the Gpu has finished the work that could use them.
//!
//! The public surface is three layers:
//!
//! - Discovery and lifetime: [`vulkan::VulkanInstance`], [`vulkan::PhysicalGraphicsDevice`],
//!   [`vulkan::VulkanInstanceDecl`], [`vulkan::GraphicsDevice`], and [`vulkan::Frame`].
//! - Resources, each described by a declaration before it is created: [`vulkan::BufferDecl`],
//!   [`vulkan::ImageDecl`] over [`vulkan::Format`] and [`vulkan::ImageSize`],
//!   [`vulkan::SamplerDecl`], [`vulkan::SubmitHandle`], and the Pipeline declarations
//!   [`vulkan::RasterPipelineDecl`] and [`vulkan::PipelineBlendDecl`] over
//!   [`vulkan::AttachmentFormatsDecl`].
//! - Recording and presentation: [`vulkan::CommandBuffer`] records Command Buffers, copies,
//!   Dispatches, Draws, Acceleration Structure builds and ray traces into a Frame, and
//!   [`vulkan::Swapchain`] acquires, presents, and rebuilds the presentable images.
//!
//! Created resources are named by handles ([`vulkan::BufferHandle`], [`vulkan::ImageHandle`],
//! [`vulkan::GraphicsPipelineHandle`], [`vulkan::MeshPipelineHandle`],
//! [`vulkan::ComputePipelineHandle`], [`vulkan::RayTracingPipelineHandle`],
//! [`vulkan::AccelerationStructureHandle`], [`vulkan::SyncHandle`]);
//! a handle names a slot, so it cannot dangle, and an operation on a handle that names nothing
//! fails with [`BackendError`] or is ignored, depending on whether the resource has to exist for
//! the operation to succeed.
//!
//! Every type this surface names belongs to the backend: no Vulkan handle or enumeration crosses
//! it, and a value that names a Gpu resource is always a handle that cannot dangle.
//!
//! # Examples
//!
//! ```no_run
//! use backend::vulkan::BufferDecl;
//!
//! let decl = BufferDecl::device(4096).storage().address().name("vertices");
//! # let _ = decl;
//! ```
#![warn(missing_docs)]

mod error;
mod temp_list;
pub mod vulkan;

pub use error::BackendError;
