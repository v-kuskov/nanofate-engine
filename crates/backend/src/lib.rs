// SPDX-License-Identifier: GPL-3.0-or-later

//! The Vulkan rendering backend: everything the game does on the Gpu.
//!
//! Vulkan is the RHI. A Vulkan type crosses this surface and appears outside it, and a caller
//! records raw Vulkan: it writes commands into the [`vk::CommandBuffer`] that
//! [`GraphicsDevice::frame`] hands to a callback, and asks a [`Resolver`] for the Vulkan object
//! that a backend handle names.
//!
//! A program opens a [`GraphicsDevice`] from a [`PhysicalGraphicsDevice`] found through a
//! [`VulkanInstance`], declares and creates resources on it, records one Frame through
//! [`GraphicsDevice::frame`], and presents through a [`Swapchain`]. The Gpu holds the Gpu Queue,
//! the memory, and the lifetime of every resource, so resources are created and destroyed through
//! it, and Deferred Destruction frees them once the Gpu finished the work that could use them.
//!
//! The public surface is three layers:
//!
//! - Discovery and lifetime: [`VulkanInstance`], [`PhysicalGraphicsDevice`],
//!   [`VulkanInstanceDecl`], [`GraphicsDevice`], and [`GraphicsDevice::frame`].
//! - Declarations, each a chained description of one resource: [`BufferDecl`], [`ImageDecl`] over
//!   [`ImageSize`] and [`ImageViewDecl`], [`SamplerDecl`] over [`Anisotropy`], [`BufferSlice`],
//!   and the Pipeline declarations [`RasterPipelineDecl`], [`PipelineBlendDecl`], and
//!   [`AttachmentFormatsDecl`].
//! - Recording and presentation: [`GraphicsDevice::frame`] records one Frame into a
//!   [`vk::CommandBuffer`] through a [`Resolver`], and [`Swapchain`] holds the presentable
//!   images. [`PresentOutcome`] reports whether the Swapchain still matches the surface.
//!
//! # Recording
//!
//! A recording has two entries. [`GraphicsDevice::frame`] opens a Frame, hands the callback the
//! Acquired Image, the recording [`vk::CommandBuffer`], and a [`Resolver`], and then submits the
//! recording and presents the image. Every Frame presents, so a Swapchain is always needed: a
//! caller that wants no visible output builds a Swapchain over a hidden Window and ignores what it
//! presents. [`GraphicsDevice::submit`] records work that does not present: it hands the callback
//! the [`vk::CommandBuffer`] and a [`Resolver`], submits on the [`Queue`] of the role it is given,
//! and signals the Sync Points the caller names.
//!
//! A [`Resolver`] lives for one recording. It turns a handle into the Vulkan object that the handle
//! names ([`Resolver::buffer`], [`Resolver::image`], [`Resolver::image_view`],
//! [`Resolver::graphics_pipeline`]), and it carries what a recording needs of its own:
//! [`Resolver::resource_table`] is the Set 0 Resource Table, [`Resolver::shader_binding_table`] is
//! the table of a Ray Tracing Pipeline, [`Resolver::compaction_query`] is the query pool of a
//! compaction, and the acceleration structure calls give the geometry, the ranges, and the scratch
//! address of a Build. It also opens Profiler Zones ([`Resolver::profile`]) and graphics debugger
//! Labels ([`Resolver::label`]).
//!
//! # Declarations
//!
//! A declaration describes a resource before it exists and is built by chaining: a required
//! constructor ([`BufferDecl::device`], [`ImageDecl::new`], [`ImageSize::image2d`],
//! [`RasterPipelineDecl::new`], [`PipelineBlendDecl::blend`], [`SamplerDecl::nearest`]) followed by
//! the options the resource needs. Every option returns the declaration, so the chain stays one
//! expression.
//!
//! # Handles and lifetime
//!
//! Created resources are named by handles ([`BufferHandle`], [`ImageHandle`], [`TextureHandle`],
//! [`GraphicsPipelineHandle`], [`MeshPipelineHandle`], [`ComputePipelineHandle`],
//! [`RayTracingPipelineHandle`], [`AccelerationStructureHandle`], [`CompactionQueryHandle`],
//! [`SyncHandle`]). A handle names a slot, so it cannot dangle, and an operation on a handle that
//! names nothing fails with [`BackendError`] or is ignored, depending on whether the resource has
//! to exist for the operation to succeed. Destroying a resource queues it for Deferred Destruction,
//! and the slot is reused once the Gpu finished with it.
//!
//! A value type that could hold an invalid state does not exist: [`ImageSize`], [`Anisotropy`],
//! [`BufferSlice`], [`ImageViewDecl`], and [`PresentOutcome`] carry valid values only. A
//! [`SubmitHandle`] names one Sync Point, and [`GraphicsDevice::frame`] waits on every point it is
//! given.
//!
//! # Ray tracing
//!
//! An [`AccelerationStructureDecl`] holds the geometry a trace walks. A Ray Tracing Pipeline builds
//! its own Shader Binding Table, so a recording names only the pipeline and the table the
//! [`Resolver`] hands out.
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
//! use backend::{GraphicsDevice, PresentOutcome, VulkanInstance, VulkanInstanceDecl};
//! use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
//!
//! fn render<W: HasWindowHandle + HasDisplayHandle>(
//!     window: W,
//! ) -> Result<(), backend::BackendError> {
//!     let instance = VulkanInstance::new(VulkanInstanceDecl::new("nanofate").handle(window))?;
//!     let physical = instance.physical_graphics_devices()?;
//!     let device = instance.create_graphics_device(physical.first().expect("a Physical Gpu"))?;
//!     let mut swapchain = device.create_swapchain()?;
//!     let outcome = device.frame(&mut swapchain, &[], |image, command_buffer, resolver| {
//!         let acquired = resolver.image(image).expect("the Acquired Image is live");
//!         let _ = (acquired, command_buffer);
//!     })?;
//!     if outcome == PresentOutcome::RecreateSwapchain {
//!         swapchain = device.create_swapchain()?;
//!     }
//!     Ok(())
//! }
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
