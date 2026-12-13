// SPDX-License-Identifier: GPL-3.0-or-later

//! The Vulkan rendering backend: everything the game does on the Gpu.
//!
//! A program opens a [`GraphicsDevice`] from a [`PhysicalGraphicsDevice`] found through a
//! [`VulkanInstance`], declares and creates resources on it, records work into a [`Frame`] with a
//! [`CommandBuffer`], and presents through a [`Swapchain`]. The Gpu holds the Gpu Queue, the memory,
//! and the lifetime of every resource, so resources are created and destroyed through it and freed by
//! Deferred Destruction once the Gpu has finished the work that could use them.
//!
//! The public surface is three layers:
//!
//! - Discovery and lifetime: [`VulkanInstance`], [`PhysicalGraphicsDevice`], [`VulkanInstanceDecl`],
//!   [`GraphicsDevice`], and [`Frame`].
//! - Resources, each described by a declaration before it is created: [`BufferDecl`],
//!   [`ImageDecl`] over [`Format`] and [`ImageSize`], [`SamplerDecl`], [`SubmitHandle`], and the
//!   Pipeline declarations [`RasterPipelineDecl`] and [`PipelineBlendDecl`] over
//!   [`AttachmentFormatsDecl`].
//! - Recording and presentation: [`CommandBuffer`] records Command Buffers, copies, Dispatches,
//!   Draws, Acceleration Structure builds and ray traces into a Frame, and [`Swapchain`] acquires,
//!   presents, and rebuilds the presentable images.
//!
//! Declarations describe a resource before it exists and are built by chaining: a required
//! constructor ([`BufferDecl::device`], [`ImageDecl::new`], [`ImageSize::image2d`],
//! [`RasterPipelineDecl::new`], [`PipelineBlendDecl::blend`], [`SamplerDecl::nearest`]) followed by
//! the options the resource needs. Every option returns the declaration, so the chain stays one
//! expression.
//!
//! Created resources are named by handles ([`BufferHandle`], [`ImageHandle`],
//! [`GraphicsPipelineHandle`], [`MeshPipelineHandle`], [`ComputePipelineHandle`],
//! [`RayTracingPipelineHandle`], [`AccelerationStructureHandle`], [`SyncHandle`]);
//! a handle names a slot, so it cannot dangle, and an operation on a handle that names nothing
//! fails with [`BackendError`] or is ignored, depending on whether the resource has to exist for
//! the operation to succeed. Destroying a resource queues it for Deferred Destruction and the slot
//! is reused once the Gpu has finished with it.
//!
//! Ray tracing adds two resources of its own: an
//! [`AccelerationStructure`](AccelerationStructureDecl) holds the geometry a trace walks, and a
//! Shader Binding Table is built with the Ray Tracing Pipeline, so a
//! [`CommandBuffer::bind_ray_tracing`] names only the pipeline and its Descriptors.
//!
//! Every type this surface names belongs to the backend: no Vulkan handle or enumeration crosses
//! it, and a value that names a Gpu resource is always a handle that cannot dangle.
//!
//! # Profiling
//!
//! Build with the `tracy` feature and call [`start_tracy`] to report every Frame and the Gpu time
//! of every Zone to the [Tracy profiler]. The Gpu context appears when Tracy connects, so a build
//! that runs no profiler collects nothing.
//!
//! [Tracy profiler]: https://github.com/wolfpld/tracy
//!
//! # Examples
//!
//! ```no_run
//! use backend::BufferDecl;
//!
//! let decl = BufferDecl::device(4096).storage().address().name("vertices");
//! # let _ = decl;
//! ```
#![warn(missing_docs)]
#![allow(
    unsafe_code,
    reason = "the crate isolates Vulkan: every ash call is unsafe by the FFI, and each block carries a SAFETY comment"
)]

mod error;
mod temp_list;
mod vulkan;

pub use ash::vk;
pub use error::{BackendError, VulkanLoad};
pub use vulkan::*;
