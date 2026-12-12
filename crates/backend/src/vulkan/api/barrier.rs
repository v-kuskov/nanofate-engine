// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;
use smallvec::SmallVec;

use super::{CommandBuffer, MAX_BARRIERS};
use crate::{
    BackendError,
    vulkan::{
        BufferSlice, ImageHandle,
        image::{ImageArea, ImageAspect},
    },
};

/// The way a pass uses an image.
///
/// Each variant stands for one pipeline stage, access mask and image layout triple, so declaring a
/// usage also declares the layout the image is left in. A [`Barrier`] names the usage before and
/// the usage after, and the Vulkan state of the barrier is derived from that pair.
///
/// Barriers between two variants that only read, and leave the image in the same layout, are
/// dropped: reads need no synchronization against each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageAccess {
    /// No access recorded yet; the image is left in `UNDEFINED` and is transitioned away on first use.
    None,
    /// Read as a sampled image by a fragment shader, in `SHADER_READ_ONLY_OPTIMAL`.
    SampledFragmentShaderRead,
    /// Read as a sampled image by a compute shader, in `SHADER_READ_ONLY_OPTIMAL`.
    SampledComputeShaderRead,
    /// Read as a sampled image by any shader, in `SHADER_READ_ONLY_OPTIMAL`.
    SampledShaderRead,
    /// Read as a storage image by a compute shader, in `GENERAL`.
    ComputeShaderRead,
    /// Written as a storage image by a compute shader, in `GENERAL`.
    ComputeShaderWrite,
    /// Read and written as a storage image by one compute shader, in `GENERAL`.
    ComputeShaderReadWrite,
    /// Read as a storage image by a ray tracing shader, in `GENERAL`.
    RayTracingShaderRead,
    /// Written as a storage image by a ray tracing shader, in `GENERAL`.
    RayTracingShaderWrite,
    /// Read and written as a storage image by one ray tracing shader, in `GENERAL`.
    RayTracingShaderReadWrite,
    /// Written as a color attachment of the pass's render pass, in `COLOR_ATTACHMENT_OPTIMAL`.
    ColorAttachmentWrite,
    /// Read and written as a color attachment of the pass's render pass, in
    /// `COLOR_ATTACHMENT_OPTIMAL`.
    ColorAttachmentReadWrite,
    /// Written as a depth attachment, in `DEPTH_ATTACHMENT_OPTIMAL`.
    DepthAttachmentWrite,
    /// Read as a depth attachment during early fragment tests, in `DEPTH_ATTACHMENT_OPTIMAL`.
    DepthAttachmentRead,
    /// Written by a transfer operation, in `TRANSFER_DST_OPTIMAL`; the target of a copy or blit.
    TransferWrite,
    /// Read by a transfer operation, in `TRANSFER_SRC_OPTIMAL`; the source of a copy or blit.
    TransferRead,
    /// Presented to the Swapchain, in `PRESENT_SRC_KHR`; the Swapchain reads it.
    Present,
}
impl ImageAccess {
    fn is_read(&self) -> bool {
        matches!(
            self,
            Self::None
                | Self::SampledFragmentShaderRead
                | Self::SampledComputeShaderRead
                | Self::SampledShaderRead
                | Self::ComputeShaderRead
                | Self::RayTracingShaderRead
                | Self::DepthAttachmentRead
                | Self::TransferRead
                | Self::Present
        )
    }
}
/// The way a pass uses a buffer.
///
/// Each variant stands for one pipeline stage and access mask pair. Unlike [`ImageAccess`] a buffer
/// has no layout, so a usage only decides which stages the buffer is read or written by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BufferAccess {
    /// No access recorded yet; the buffer is not synchronized against anything.
    None,
    /// Read by the vertex-input stage as vertex data.
    VertexBuffer,
    /// Read by the index-input stage as index data.
    IndexBuffer,
    /// Read by the draw-indirect stage as indirect command data.
    IndirectBuffer,
    /// Read by a transfer operation; the source of a copy or blit.
    TransferRead,
    /// Written by a transfer operation; the target of a copy or blit.
    TransferWrite,
    /// Read as a uniform buffer by the vertex and fragment shaders.
    UniformGraphicsRead,
    /// Read as a uniform buffer by the compute shader.
    UniformComputeRead,
    /// Read as a storage buffer by the vertex and fragment shaders.
    GraphicsStorageRead,
    /// Read as a storage buffer by the compute shader.
    ComputeStorageRead,
    /// Written as a storage buffer by the compute shader.
    ComputeStorageWrite,
    /// Read and written as a storage buffer by one compute shader.
    ComputeStorageReadWrite,
    /// Read as a storage buffer by a ray tracing shader.
    RayTracingShaderRead,
    /// Written as a storage buffer by a ray tracing shader.
    RayTracingShaderWrite,
    /// Read and written as a storage buffer by one ray tracing shader.
    RayTracingShaderReadWrite,
    /// Read as an Acceleration Structure by a ray query in a compute or fragment shader.
    RayQueryRead,
    /// Read as build input by an Acceleration Structure build: vertices, indices or instances.
    AccelerationStructureBuildRead,
    /// Read as an Acceleration Structure by a ray tracing shader.
    AccelerationStructureRead,
    /// Written by an Acceleration Structure build.
    AccelerationStructureWrite,
}
impl BufferAccess {
    fn is_read(&self) -> bool {
        matches!(
            self,
            Self::None
                | Self::VertexBuffer
                | Self::IndexBuffer
                | Self::IndirectBuffer
                | Self::TransferRead
                | Self::UniformGraphicsRead
                | Self::UniformComputeRead
                | Self::GraphicsStorageRead
                | Self::ComputeStorageRead
                | Self::RayTracingShaderRead
                | Self::RayQueryRead
                | Self::AccelerationStructureBuildRead
                | Self::AccelerationStructureRead
        )
    }
}

/// Turns a pair of access states into the barrier that synchronizes them.
pub(super) trait Transition {
    type Barrier;

    /// Returns the barrier moving a resource from `from` to `to`, or `None`
    /// when that pair needs no synchronization.
    ///
    /// Which pairs need no barrier is decided per implementation. Returning
    /// `None` is a promise that the two states are already synchronized, so an
    /// implementation must be conservative when it is unsure.
    fn transit(from: Self, to: Self) -> Option<Self::Barrier>;
}
fn get_buffer_barrier_part(usage: BufferAccess) -> (vk::PipelineStageFlags2, vk::AccessFlags2) {
    match usage {
        BufferAccess::None => (vk::PipelineStageFlags2::NONE, vk::AccessFlags2::NONE),
        BufferAccess::VertexBuffer => (
            vk::PipelineStageFlags2::VERTEX_INPUT,
            vk::AccessFlags2::VERTEX_ATTRIBUTE_READ,
        ),
        BufferAccess::IndexBuffer => (
            vk::PipelineStageFlags2::INDEX_INPUT,
            vk::AccessFlags2::INDEX_READ,
        ),
        BufferAccess::IndirectBuffer => (
            vk::PipelineStageFlags2::DRAW_INDIRECT,
            vk::AccessFlags2::INDIRECT_COMMAND_READ,
        ),
        BufferAccess::TransferRead => (
            vk::PipelineStageFlags2::TRANSFER,
            vk::AccessFlags2::TRANSFER_READ,
        ),
        BufferAccess::TransferWrite => (
            vk::PipelineStageFlags2::TRANSFER,
            vk::AccessFlags2::TRANSFER_WRITE,
        ),
        BufferAccess::UniformGraphicsRead => (
            vk::PipelineStageFlags2::VERTEX_SHADER | vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::UNIFORM_READ,
        ),
        BufferAccess::UniformComputeRead => (
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::UNIFORM_READ,
        ),
        BufferAccess::GraphicsStorageRead => (
            vk::PipelineStageFlags2::VERTEX_SHADER | vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::SHADER_STORAGE_READ,
        ),
        BufferAccess::ComputeStorageRead => (
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::SHADER_STORAGE_READ,
        ),
        BufferAccess::ComputeStorageWrite => (
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::SHADER_STORAGE_WRITE,
        ),
        BufferAccess::ComputeStorageReadWrite => (
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
        ),
        BufferAccess::RayTracingShaderRead => (
            vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::SHADER_STORAGE_READ,
        ),
        BufferAccess::RayTracingShaderWrite => (
            vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::SHADER_STORAGE_WRITE,
        ),
        BufferAccess::RayTracingShaderReadWrite => (
            vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
        ),
        BufferAccess::RayQueryRead => (
            vk::PipelineStageFlags2::COMPUTE_SHADER | vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR,
        ),
        BufferAccess::AccelerationStructureBuildRead => (
            vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR,
            vk::AccessFlags2::SHADER_READ,
        ),
        BufferAccess::AccelerationStructureRead => (
            vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR
                | vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR,
        ),
        BufferAccess::AccelerationStructureWrite => (
            vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR,
            vk::AccessFlags2::ACCELERATION_STRUCTURE_WRITE_KHR,
        ),
    }
}
fn get_image_barrier_part(
    usage: ImageAccess,
) -> (vk::PipelineStageFlags2, vk::AccessFlags2, vk::ImageLayout) {
    match usage {
        ImageAccess::None => (
            vk::PipelineStageFlags2::NONE,
            vk::AccessFlags2::NONE,
            vk::ImageLayout::UNDEFINED,
        ),
        ImageAccess::SampledFragmentShaderRead => (
            vk::PipelineStageFlags2::FRAGMENT_SHADER,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        ),
        ImageAccess::SampledComputeShaderRead => (
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        ),
        ImageAccess::SampledShaderRead => (
            vk::PipelineStageFlags2::ALL_GRAPHICS
                | vk::PipelineStageFlags2::COMPUTE_SHADER
                | vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::SHADER_SAMPLED_READ,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        ),
        ImageAccess::ComputeShaderRead => (
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::SHADER_STORAGE_READ,
            vk::ImageLayout::GENERAL,
        ),
        ImageAccess::ComputeShaderWrite => (
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::SHADER_STORAGE_WRITE,
            vk::ImageLayout::GENERAL,
        ),
        ImageAccess::ComputeShaderReadWrite => (
            vk::PipelineStageFlags2::COMPUTE_SHADER,
            vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
            vk::ImageLayout::GENERAL,
        ),
        ImageAccess::RayTracingShaderRead => (
            vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::SHADER_STORAGE_READ,
            vk::ImageLayout::GENERAL,
        ),
        ImageAccess::RayTracingShaderWrite => (
            vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::SHADER_STORAGE_WRITE,
            vk::ImageLayout::GENERAL,
        ),
        ImageAccess::RayTracingShaderReadWrite => (
            vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
            vk::ImageLayout::GENERAL,
        ),
        ImageAccess::ColorAttachmentWrite => (
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        ),
        ImageAccess::ColorAttachmentReadWrite => (
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::COLOR_ATTACHMENT_READ | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        ),
        ImageAccess::DepthAttachmentWrite => (
            vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS,
            vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
            vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
        ),
        ImageAccess::DepthAttachmentRead => (
            vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS,
            vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ,
            vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
        ),
        ImageAccess::TransferWrite => (
            vk::PipelineStageFlags2::TRANSFER,
            vk::AccessFlags2::TRANSFER_WRITE,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        ),
        ImageAccess::TransferRead => (
            vk::PipelineStageFlags2::TRANSFER,
            vk::AccessFlags2::TRANSFER_READ,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        ),
        ImageAccess::Present => (
            vk::PipelineStageFlags2::NONE,
            vk::AccessFlags2::NONE,
            vk::ImageLayout::PRESENT_SRC_KHR,
        ),
    }
}
impl Transition for BufferAccess {
    type Barrier = vk::BufferMemoryBarrier2<'static>;

    fn transit(from: Self, to: Self) -> Option<Self::Barrier> {
        if from.is_read() && to.is_read() {
            return None;
        }
        let (src_stage, src_access) = get_buffer_barrier_part(from);
        let (dst_stage, dst_access) = get_buffer_barrier_part(to);
        Some(
            vk::BufferMemoryBarrier2::default()
                .src_stage_mask(src_stage)
                .src_access_mask(src_access)
                .dst_stage_mask(dst_stage)
                .dst_access_mask(dst_access)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED),
        )
    }
}
impl Transition for ImageAccess {
    type Barrier = vk::ImageMemoryBarrier2<'static>;

    fn transit(from: Self, to: Self) -> Option<Self::Barrier> {
        let (_, _, old_layout) = get_image_barrier_part(from);
        let (_, _, new_layout) = get_image_barrier_part(to);
        if from.is_read() && to.is_read() && old_layout == new_layout {
            return None;
        }
        let (src_stage, src_access, old_layout) = get_image_barrier_part(from);
        let (dst_stage, dst_access, new_layout) = get_image_barrier_part(to);
        Some(
            vk::ImageMemoryBarrier2::default()
                .src_stage_mask(src_stage)
                .src_access_mask(src_access)
                .old_layout(old_layout)
                .dst_stage_mask(dst_stage)
                .dst_access_mask(dst_access)
                .new_layout(new_layout)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED),
        )
    }
}

/// One synchronization step: a resource region, and the usage it moves from and to.
///
/// Build it with [`Barrier::image`], [`Barrier::image_area`] or [`Barrier::buffer`] and record a
/// batch with [`CommandBuffer::barrier`]. Pairs that need no synchronization are dropped, so a
/// batch may name a transition that is already in place.
///
/// `from` has to name the usage the resource is actually in. Nothing tracks it for the caller, so a
/// wrong `from` corrupts silently: an Image moved from [`ImageAccess::None`] discards its contents,
/// and a missing write-to-read pair races.
///
/// # Examples
///
/// ```no_run
/// use backend::{Barrier, BufferAccess, BufferSlice, ImageAccess, ImageArea, ImageAspect, ImageHandle};
///
/// fn barriers(image: ImageHandle, slice: BufferSlice) -> [Barrier; 2] {
///     [
///         Barrier::image(
///             image,
///             ImageAspect::Color,
///             ImageAccess::TransferWrite,
///             ImageAccess::SampledShaderRead,
///         ),
///         Barrier::buffer(
///             slice,
///             BufferAccess::ComputeStorageWrite,
///             BufferAccess::GraphicsStorageRead,
///         ),
///     ]
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub enum Barrier {
    /// A barrier over one region of an Image.
    Image {
        /// The Image the barrier applies to.
        image: ImageHandle,
        /// The part of the Image the barrier applies to.
        area: ImageArea,
        /// The usage the Image is in before the barrier.
        from: ImageAccess,
        /// The usage the Image is left in after the barrier.
        to: ImageAccess,
    },
    /// A barrier over one region of a Gpu Buffer.
    Buffer {
        /// The buffer region the barrier applies to.
        slice: BufferSlice,
        /// The usage the region is in before the barrier.
        from: BufferAccess,
        /// The usage the region is left in after the barrier.
        to: BufferAccess,
    },
}
impl Barrier {
    /// An Image barrier over the whole `aspect` of `image`.
    #[must_use]
    pub fn image(
        image: ImageHandle,
        aspect: ImageAspect,
        from: ImageAccess,
        to: ImageAccess,
    ) -> Self {
        Self::image_area(image, ImageArea::whole(aspect), from, to)
    }

    /// An Image barrier over the part of `image` that `area` names.
    #[must_use]
    pub fn image_area(
        image: ImageHandle,
        area: ImageArea,
        from: ImageAccess,
        to: ImageAccess,
    ) -> Self {
        Self::Image {
            image,
            area,
            from,
            to,
        }
    }

    /// A buffer barrier over `slice`.
    #[must_use]
    pub fn buffer(slice: BufferSlice, from: BufferAccess, to: BufferAccess) -> Self {
        Self::Buffer { slice, from, to }
    }
}

impl CommandBuffer<'_> {
    /// Records the barriers of `barriers` as one pipeline barrier.
    ///
    /// Pairs that need no synchronization are dropped, so the slice may hold transitions that are
    /// already in place, and may be empty.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidImageHandle`] when a barrier names an Image that is not live,
    /// and [`BackendError::InvalidBufferHandle`] when it names a buffer that is not live.
    ///
    /// # Panics
    ///
    /// When two entries name the same Image subresource range, which would record two layout
    /// transitions of it in one step.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::{Barrier, BufferAccess, BufferSlice, CommandBuffer};
    ///
    /// fn sync(command_buffer: &CommandBuffer, slice: BufferSlice) -> Result<(), backend::BackendError> {
    ///     command_buffer.barrier(&[Barrier::buffer(
    ///         slice,
    ///         BufferAccess::ComputeStorageWrite,
    ///         BufferAccess::GraphicsStorageRead,
    ///     )])
    /// }
    /// ```
    pub fn barrier(&self, barriers: &[Barrier]) -> Result<(), BackendError> {
        let mut images = SmallVec::<[vk::ImageMemoryBarrier2<'_>; MAX_BARRIERS]>::new();
        let mut buffers = SmallVec::<[vk::BufferMemoryBarrier2<'_>; MAX_BARRIERS]>::new();
        for barrier in barriers {
            match *barrier {
                Barrier::Image {
                    image,
                    area,
                    from,
                    to,
                } => {
                    let Some(barrier) = ImageAccess::transit(from, to) else {
                        continue;
                    };
                    let data = self
                        .pools
                        .images
                        .get(image)
                        .ok_or(BackendError::InvalidImageHandle(image))?;
                    let range = area.to_vk(data);
                    let same = |seen: &vk::ImageMemoryBarrier2<'_>| {
                        let subresource = seen.subresource_range;
                        seen.image == data.image
                            && subresource.aspect_mask == range.aspect_mask
                            && subresource.base_mip_level == range.base_mip_level
                            && subresource.level_count == range.level_count
                            && subresource.base_array_layer == range.base_array_layer
                            && subresource.layer_count == range.layer_count
                    };
                    assert!(
                        !images.iter().any(same),
                        "one barrier batch must not name one Image subresource twice, and {image:?} \
                         is named twice"
                    );
                    images.push(barrier.image(data.image).subresource_range(range));
                }
                Barrier::Buffer { slice, from, to } => {
                    let Some(barrier) = BufferAccess::transit(from, to) else {
                        continue;
                    };
                    let buffer = self
                        .pools
                        .buffers
                        .get(slice.buffer)
                        .ok_or(BackendError::InvalidBufferHandle(slice.buffer))?;
                    buffers.push(
                        barrier
                            .buffer(*buffer)
                            .offset(slice.offset as _)
                            .size(slice.size as _),
                    );
                }
            }
        }
        if images.is_empty() && buffers.is_empty() {
            return Ok(());
        }
        // SAFETY: `self.command_buffer` belongs to this device and is in the recording state,
        // because a `CommandBuffer` is only handed out to record into. Every image and buffer
        // handle was resolved from the live pools above, and the barrier arrays plus the
        // dependency info live in this frame, so the driver reads them for the call only.
        unsafe {
            self.device.raw().cmd_pipeline_barrier2(
                self.command_buffer,
                &vk::DependencyInfo::default()
                    .image_memory_barriers(&images)
                    .buffer_memory_barriers(&buffers),
            )
        }
        Ok(())
    }
}
