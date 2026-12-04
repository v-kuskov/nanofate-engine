use std::{fmt, mem, slice};

use arrayvec::ArrayVec;
use ash::vk;
use parking_lot::RwLockReadGuard;

use crate::{
    BackendError,
    error::VkResultExt,
    temp_list::TempArray,
    vulkan::{
        AccelerationStructureBuild, AccelerationStructureHandle, AccelerationStructurePool,
        AcquiredImage, BufferDataPool, BufferHandle, BufferPool, BufferSlice, BuildMode,
        CompiledPipeline, ComputePipelineHandle, ComputePipelinePool, GpuQueue, GraphicsDevice,
        GraphicsPipelineHandle, GraphicsPipelinePool, ImageHandle, ImagePool, ImageSize,
        MAX_GEOMETRIES, MeshPipelineHandle, MeshPipelinePool, PipelineStage, PresentOutcome,
        RayTracingPipelineHandle, RayTracingPipelinePool, SamplerDecl, ShaderBindingTable,
        SubmitHandle, SyncHandle, SyncPool,
        format::Format,
        image::{ImageArea, ImageAspect},
    },
};

const MAX_WAITS: usize = 8;
const MAX_DESCRIPTORS: usize = 16;
const MAX_ATTACHMENTS: usize = 16;
const MAX_BARRIERS: usize = 32;
const MAX_COPIES: usize = 32;
const MAX_BUILDS: usize = 8;
const RESOURCE_TABLE_SET: u32 = 0;
const PUSH_DESCRIPTOR_SET: u32 = 1;

/// The queue a recording is submitted to.
///
/// A Gpu opens one queue for each of these roles. A Gpu whose queue family offers fewer queues
/// serves several roles from one queue, so their work runs in submission order instead of
/// overlapping; [`CommandBuffer::queue`] reports the role, not the queue the driver gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Queue {
    /// The queue graphics and presentation use.
    Main,
    /// The queue transfers use, so uploads overlap rendering.
    Transfer,
    /// The queue Dispatches use, so compute overlaps rendering.
    Compute,
}

impl Queue {
    pub(crate) fn slot(self) -> usize {
        match self {
            Self::Main => 0,
            Self::Transfer => 1,
            Self::Compute => 2,
        }
    }
}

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
trait Transition {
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
/// use backend::vulkan::{Barrier, BufferAccess, BufferSlice, ImageAccess, ImageArea, ImageAspect, ImageHandle};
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

/// One byte range copied from one Gpu Buffer into another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BufferCopy {
    /// Byte offset of the range in the source buffer.
    pub src_offset: u64,
    /// Byte offset of the range in the destination buffer.
    pub dst_offset: u64,
    /// Size of the copied range in bytes.
    pub size: u64,
}

/// One region of an Image to copy into another Image.
///
/// Both Images cover the same region: the texel at `offset` of one is copied to the texel at
/// `offset` of the other.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::ImageRegion;
///
/// let level = ImageRegion::new(1, [128, 128, 1]);
/// # let _ = level;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageRegion {
    /// The aspect the copy covers.
    pub aspect: ImageAspect,
    /// The mip level the copy covers.
    pub mip_level: u32,
    /// The first array layer the copy covers.
    pub base_array_layer: u32,
    /// How many array layers the copy covers.
    pub layer_count: u32,
    /// The texel the copied region starts at, as x, y, and z.
    pub offset: [u32; 3],
    /// How many texels the copy covers per dimension, as width, height, and depth.
    pub extent: [u32; 3],
}

impl ImageRegion {
    /// A Color region of `extent` at `mip_level`, in its first array layer.
    pub fn new(mip_level: u32, extent: [u32; 3]) -> Self {
        Self {
            aspect: ImageAspect::Color,
            mip_level,
            base_array_layer: 0,
            layer_count: 1,
            offset: [0; 3],
            extent,
        }
    }

    fn to_vk(self) -> vk::ImageCopy {
        let subresource = vk::ImageSubresourceLayers {
            aspect_mask: self.aspect.to_vk(),
            mip_level: self.mip_level,
            base_array_layer: self.base_array_layer,
            layer_count: self.layer_count,
        };
        let offset = vk::Offset3D {
            x: self.offset[0] as i32,
            y: self.offset[1] as i32,
            z: self.offset[2] as i32,
        };
        vk::ImageCopy {
            src_subresource: subresource,
            dst_subresource: subresource,
            src_offset: offset,
            dst_offset: offset,
            extent: vk::Extent3D {
                width: self.extent[0],
                height: self.extent[1],
                depth: self.extent[2],
            },
        }
    }
}

/// One copy between a buffer region and an Image region.
///
/// The buffer region is described in bytes and, when the Image rows or layers are not tightly packed
/// in it, in texels. The Image region is one mip level of a range of array layers, at a texel offset
/// and of a texel extent.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::{ImageAspect, ImageCopy};
///
/// fn whole_image(bytes: u64) -> ImageCopy {
///     ImageCopy {
///         buffer_offset: bytes,
///         buffer_row_length: None,
///         buffer_image_height: None,
///         aspect: ImageAspect::Color,
///         mip_level: 0,
///         base_array_layer: 0,
///         layer_count: 1,
///         offset: [0, 0, 0],
///         extent: [256, 256, 1],
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageCopy {
    /// Byte offset of the buffer region the copy reads from or writes to.
    pub buffer_offset: u64,
    /// How many texels each buffer row holds; `None` packs the rows tightly.
    pub buffer_row_length: Option<u32>,
    /// How many texels each buffer layer holds; `None` packs the layers tightly.
    pub buffer_image_height: Option<u32>,
    /// The aspect of the Image the copy covers.
    pub aspect: ImageAspect,
    /// The mip level the copy covers.
    pub mip_level: u32,
    /// The first array layer the copy covers.
    pub base_array_layer: u32,
    /// How many array layers the copy covers.
    pub layer_count: u32,
    /// The texel the copied region starts at, as x, y, and z.
    pub offset: [u32; 3],
    /// How many texels the copy covers per dimension, as width, height, and depth.
    pub extent: [u32; 3],
}

impl ImageCopy {
    fn to_vk(self) -> vk::BufferImageCopy {
        vk::BufferImageCopy {
            buffer_offset: self.buffer_offset,
            buffer_row_length: self.buffer_row_length.unwrap_or(0),
            buffer_image_height: self.buffer_image_height.unwrap_or(0),
            image_subresource: vk::ImageSubresourceLayers {
                aspect_mask: self.aspect.to_vk(),
                mip_level: self.mip_level,
                base_array_layer: self.base_array_layer,
                layer_count: self.layer_count,
            },
            image_offset: vk::Offset3D {
                x: self.offset[0] as i32,
                y: self.offset[1] as i32,
                z: self.offset[2] as i32,
            },
            image_extent: vk::Extent3D {
                width: self.extent[0],
                height: self.extent[1],
                depth: self.extent[2],
            },
        }
    }
}

/// The rectangle a Render Pass draws into, in framebuffer coordinates.
///
/// A Render Pass starts with a viewport over its whole render area; [`Draws::viewport`] records
/// another for the Draw Calls that follow.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::Viewport;
///
/// let half = Viewport::new(320.0, 240.0);
/// # let _ = half;
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// The x coordinate of the viewport origin.
    pub x: f32,
    /// The y coordinate of the viewport origin.
    pub y: f32,
    /// The width of the viewport.
    pub width: f32,
    /// The height of the viewport.
    pub height: f32,
    /// The depth the near plane maps to.
    pub min_depth: f32,
    /// The depth the far plane maps to.
    pub max_depth: f32,
}

impl Viewport {
    /// A viewport at the origin, of `width` by `height`, over the whole depth range.
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width,
            height,
            min_depth: 0.0,
            max_depth: 1.0,
        }
    }
}

/// The region of the render area a Render Pass may write, in framebuffer coordinates.
///
/// A Render Pass starts with a scissor over its whole render area; [`RenderPass::scissor`] records
/// another for the Draw Calls that follow.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::Scissor;
///
/// let top_left = Scissor::new(320, 240);
/// # let _ = top_left;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Scissor {
    /// The x coordinate of the scissor origin.
    pub x: i32,
    /// The y coordinate of the scissor origin.
    pub y: i32,
    /// The width of the scissor.
    pub width: u32,
    /// The height of the scissor.
    pub height: u32,
}

impl Scissor {
    /// A scissor at the origin, of `width` by `height`.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            x: 0,
            y: 0,
            width,
            height,
        }
    }
}

/// Borrowed command-recording context for one submission to one Gpu Queue.
///
/// A `CommandBuffer` holds a one-time command buffer plus read guards over every resource pool of
/// the [`GraphicsDevice`], so creating or destroying a resource while it is open blocks the caller
/// forever. Open it after the last creation and before the next destruction. It is opened by
/// [`GraphicsDevice::command_buffer`] or [`GraphicsDevice::command_buffer_on`] and consumed by
/// [`CommandBuffer::submit`], [`CommandBuffer::present`] or [`CommandBuffer::render`], so
/// a recording session ends exactly once.
///
/// Dropping a `CommandBuffer` without submitting it abandons the recording: the command buffer goes
/// back to its pool at the next Frame reset, and nothing it recorded runs.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::GraphicsDevice;
///
/// fn record(device: &GraphicsDevice) -> Result<(), backend::BackendError> {
///     let sync = device.create_sync()?;
///     let command_buffer = device.command_buffer()?;
///     command_buffer.barrier(&[])?;
///     command_buffer.submit(&[], &[sync])?;
///     Ok(())
/// }
/// ```
pub struct CommandBuffer<'a> {
    device: &'a GraphicsDevice,
    queue: &'a GpuQueue,
    role: Queue,
    command_buffer: vk::CommandBuffer,
    push_descriptors: &'a ash::khr::push_descriptor::Device,
    mesh_shaders: &'a ash::ext::mesh_shader::Device,
    buffers: RwLockReadGuard<'a, BufferPool>,
    buffer_data: RwLockReadGuard<'a, BufferDataPool>,
    images: RwLockReadGuard<'a, ImagePool>,
    graphics_pipelines: RwLockReadGuard<'a, GraphicsPipelinePool>,
    mesh_pipelines: RwLockReadGuard<'a, MeshPipelinePool>,
    compute_pipelines: RwLockReadGuard<'a, ComputePipelinePool>,
    ray_tracing_pipelines: RwLockReadGuard<'a, RayTracingPipelinePool>,
    acceleration_structures: RwLockReadGuard<'a, AccelerationStructurePool>,
    syncs: RwLockReadGuard<'a, SyncPool>,
}

impl fmt::Debug for CommandBuffer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandBuffer")
            .field("queue", &self.role)
            .field("command_buffer", &self.command_buffer)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// One resource bound to a slot of the push-descriptor set.
///
/// The position of a `Descriptor` in the slice passed to a recording call is its binding index.
/// [`Descriptor::None`] leaves a binding empty while keeping the indices of the following
/// descriptors in place.
#[non_exhaustive]
pub enum Descriptor {
    /// A sampler on its own, for shaders that sample an image taken from the Resource Table.
    Sampler(SamplerDecl),
    /// An image read through its color aspect view in shader-read-only layout.
    SampledColorImage(ImageHandle),
    /// An image read through its depth aspect view in shader-read-only layout.
    SampledDepthImage(ImageHandle),
    /// An image read through its color aspect view together with the sampler that reads it.
    CombinedColorImageSampler(ImageHandle, SamplerDecl),
    /// An image read through its depth aspect view together with the sampler that reads it.
    CombinedDepthImageSampler(ImageHandle, SamplerDecl),
    /// An image written by the shader, in general layout.
    StorageImage(ImageHandle),
    /// A region of a Gpu Buffer read as a uniform buffer.
    UniformBuffer(BufferSlice),
    /// A region of a Gpu Buffer read and written as a storage buffer.
    StorageBuffer(BufferSlice),
    /// An Acceleration Structure read by a ray tracing shader.
    AccelerationStructure(AccelerationStructureHandle),
    /// An unused binding slot.
    None,
}

#[expect(clippy::too_many_arguments)]
fn image_write<'a>(
    command_buffer: &CommandBuffer<'_>,
    images: &'a TempArray<vk::DescriptorImageInfo, MAX_DESCRIPTORS>,
    binding: usize,
    descriptor_type: vk::DescriptorType,
    layout: vk::ImageLayout,
    view_decl: ImageAspect,
    sampler: Option<vk::Sampler>,
    image: ImageHandle,
) -> Result<vk::WriteDescriptorSet<'a>, BackendError> {
    let view = command_buffer
        .images
        .get(image)
        .ok_or(BackendError::InvalidImageHandle(image))?
        .view_or_create(command_buffer.device.raw(), view_decl)?;
    Ok(vk::WriteDescriptorSet::default()
        .descriptor_count(1)
        .descriptor_type(descriptor_type)
        .dst_array_element(0)
        .dst_binding(binding as _)
        .image_info(slice::from_ref(
            images.add(
                vk::DescriptorImageInfo::default()
                    .sampler(sampler.unwrap_or_default())
                    .image_layout(layout)
                    .image_view(view),
            ),
        )))
}

fn sampler_write<'a>(
    samplers: &'a TempArray<vk::DescriptorImageInfo, MAX_DESCRIPTORS>,
    binding: usize,
    sampler: vk::Sampler,
) -> vk::WriteDescriptorSet<'a> {
    vk::WriteDescriptorSet::default()
        .descriptor_count(1)
        .descriptor_type(vk::DescriptorType::SAMPLER)
        .dst_array_element(0)
        .dst_binding(binding as _)
        .image_info(slice::from_ref(
            samplers.add(vk::DescriptorImageInfo::default().sampler(sampler)),
        ))
}

fn buffer_write<'a>(
    command_buffer: &CommandBuffer<'_>,
    buffers: &'a TempArray<vk::DescriptorBufferInfo, MAX_DESCRIPTORS>,
    binding: usize,
    descriptor_type: vk::DescriptorType,
    buffer: BufferSlice,
) -> Result<vk::WriteDescriptorSet<'a>, BackendError> {
    let handle = *command_buffer
        .buffers
        .get(buffer.buffer)
        .ok_or(BackendError::InvalidBufferHandle(buffer.buffer))?;
    Ok(vk::WriteDescriptorSet::default()
        .descriptor_count(1)
        .descriptor_type(descriptor_type)
        .dst_array_element(0)
        .dst_binding(binding as _)
        .buffer_info(slice::from_ref(
            buffers.add(
                vk::DescriptorBufferInfo::default()
                    .buffer(handle)
                    .offset(buffer.offset as _)
                    .range(buffer.size as _),
            ),
        )))
}

fn acceleration_structure_write<'a, 'b>(
    command_buffer: &CommandBuffer<'_>,
    handles: &'a TempArray<vk::AccelerationStructureKHR, MAX_DESCRIPTORS>,
    infos: &'b TempArray<vk::WriteDescriptorSetAccelerationStructureKHR<'a>, MAX_DESCRIPTORS>,
    binding: usize,
    structure: AccelerationStructureHandle,
) -> Result<vk::WriteDescriptorSet<'b>, BackendError> {
    let structure = command_buffer
        .acceleration_structures
        .get(structure)
        .ok_or(BackendError::InvalidAccelerationStructureHandle(structure))?
        .structure;
    let handle = handles.add(structure);
    let info = infos.add(
        vk::WriteDescriptorSetAccelerationStructureKHR::default()
            .acceleration_structures(slice::from_ref(handle)),
    );
    let mut write = vk::WriteDescriptorSet::default()
        .descriptor_count(1)
        .descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
        .dst_array_element(0)
        .dst_binding(binding as _);
    write.p_next = info as *const _ as *const std::ffi::c_void;
    Ok(write)
}

impl SubmitHandle {
    fn build<'a>(
        &self,
        command_buffer: &'a CommandBuffer<'_>,
    ) -> Result<vk::SemaphoreSubmitInfo<'a>, BackendError> {
        Ok(vk::SemaphoreSubmitInfo::default()
            .semaphore(
                command_buffer
                    .syncs
                    .get(self.handle())
                    .ok_or(BackendError::InvalidSyncHandle(self.handle()))?
                    .semaphore,
            )
            .stage_mask(self.stage.to_vk())
            .value(self.count))
    }
}

/// The Sync Points one submission signalled.
///
/// It is handed out by [`CommandBuffer::submit`] and names where the submitted work has got to, in
/// the order the Syncs were given, so later work or the host can wait on it. A submission that
/// signals no Sync hands out an empty `Submission`.
///
/// A point names a Sync, so it stays waitable for as long as that Sync lives; destroying the Sync
/// first turns every wait on its point into [`BackendError::InvalidSyncHandle`].
#[derive(Debug)]
pub struct Submission {
    points: ArrayVec<SubmitHandle, MAX_WAITS>,
}

impl Submission {
    /// The points this submission signalled, in the order its Syncs were given.
    pub fn points(&self) -> &[SubmitHandle] {
        &self.points
    }
}

/// Recording context bound to one Compute Pipeline.
///
/// It is handed out by [`CommandBuffer::bind_compute`], which binds the pipeline, its
/// push Descriptors and the Resource Table. It borrows the recording exclusively, so a Dispatch
/// cannot outlive the submission it belongs to, no other recording can happen while it is alive,
/// and a Dispatch cannot be recorded without that binding.
pub struct Dispatches<'s, 'a> {
    command_buffer: &'s mut CommandBuffer<'a>,
    workgroup_size: [u32; 3],
}

impl fmt::Debug for Dispatches<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dispatches")
            .field("workgroup_size", &self.workgroup_size)
            .finish_non_exhaustive()
    }
}

impl Dispatches<'_, '_> {
    /// Records `barriers` between the Dispatches recorded so far and those that follow.
    ///
    /// The binding stays live across the barrier, so a chain that writes one Image and reads the
    /// other binds once, as long as both Dispatches take the same Descriptor variants.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::barrier`] returns.
    pub fn barrier(&self, barriers: &[Barrier]) -> Result<(), BackendError> {
        self.command_buffer.barrier(barriers)
    }

    /// Records one Dispatch over `invocations`, rounded up to whole Workgroups.
    ///
    /// # Panics
    ///
    /// Panics when a dimension of `invocations` starts more workgroups than
    /// [`GraphicsLimits::max_compute_grid`](crate::vulkan::GraphicsLimits::max_compute_grid) allows.
    pub fn dispatch(&self, invocations: [u32; 3]) {
        let limits = self.command_buffer.device.limits();
        let mut workgroups = [0; 3];
        for axis in 0..3 {
            workgroups[axis] = invocations[axis].div_ceil(self.workgroup_size[axis]);
            assert!(
                workgroups[axis] <= limits.max_compute_grid[axis],
                "one Dispatch starts at most {} workgroups per dimension",
                limits.max_compute_grid[axis]
            );
        }
        unsafe {
            self.command_buffer.device.raw().cmd_dispatch(
                self.command_buffer.command_buffer,
                workgroups[0],
                workgroups[1],
                workgroups[2],
            )
        }
    }

    /// Records one Dispatch whose grid the Gpu reads from a Buffer.
    ///
    /// `arguments` names the entry to read, which holds three `u32` values, in order: the workgroup
    /// counts of the three dimensions. It needs
    /// [`BufferDecl::indirect`](crate::vulkan::BufferDecl::indirect), and the host writes it before
    /// the command runs. A grid the Gpu reads cannot be checked against
    /// [`GraphicsLimits::max_compute_grid`](crate::vulkan::GraphicsLimits::max_compute_grid).
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `arguments` names no live Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `arguments` is shorter than one `vk::DispatchIndirectCommand`.
    pub fn dispatch_indirect(&self, arguments: BufferSlice) -> Result<(), BackendError> {
        let size = mem::size_of::<vk::DispatchIndirectCommand>() as u32;
        assert!(
            arguments.size >= size,
            "Dispatch arguments hold three workgroup counts"
        );
        let buffer = *self
            .command_buffer
            .buffers
            .get(arguments.buffer)
            .ok_or(BackendError::InvalidBufferHandle(arguments.buffer))?;
        unsafe {
            self.command_buffer.device.raw().cmd_dispatch_indirect(
                self.command_buffer.command_buffer,
                buffer,
                arguments.offset as _,
            )
        }
        Ok(())
    }
}

/// Recording context bound to one Ray Tracing Pipeline.
///
/// It is handed out by [`CommandBuffer::bind_ray_tracing`], which binds the pipeline, its
/// push Descriptors and the Resource Table. It borrows the recording exclusively, so a Trace cannot
/// outlive the submission it belongs to and no other recording can happen while it is alive.
pub struct Traces<'s, 'a> {
    command_buffer: &'s mut CommandBuffer<'a>,
    table: ShaderBindingTable,
}

impl fmt::Debug for Traces<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Traces").finish_non_exhaustive()
    }
}

impl Traces<'_, '_> {
    /// Records `barriers` between the Traces recorded so far and those that follow.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::barrier`] returns.
    pub fn barrier(&self, barriers: &[Barrier]) -> Result<(), BackendError> {
        self.command_buffer.barrier(barriers)
    }

    /// Records one Trace over a grid of rays, one ray generation shader invocation per cell.
    ///
    /// `raygen` names the ray generation Shader Group the Trace starts from, by its
    /// [`shader_binding_table_index`](crate::vulkan::RayTracingPipelineDecl::shader_binding_table_index).
    ///
    /// # Panics
    ///
    /// Panics when `raygen` names no group of the pipeline, when a dimension of `size` is over
    /// [`GraphicsLimits::max_compute_grid`](crate::vulkan::GraphicsLimits::max_compute_grid), and
    /// when `size` starts more rays than
    /// [`GraphicsLimits::max_ray_count`](crate::vulkan::GraphicsLimits::max_ray_count) allows.
    pub fn trace(&self, raygen: u32, size: [u32; 3]) {
        let limits = self.command_buffer.device.limits();
        for (size, limit) in size.iter().zip(limits.max_compute_grid) {
            assert!(
                *size <= limit,
                "one Trace starts at most {limit} rays per dimension"
            );
        }
        let rays = u64::from(size[0]) * u64::from(size[1]) * u64::from(size[2]);
        let limit = u64::from(limits.max_ray_count);
        assert!(rays <= limit, "one Trace starts at most {limit} rays");
        let table = self.table;
        let raygen = table.raygen_region(raygen);
        unsafe {
            self.command_buffer
                .device
                .ray_tracing_pipeline
                .cmd_trace_rays(
                    self.command_buffer.command_buffer,
                    &raygen,
                    &table.miss,
                    &table.hit,
                    &table.callable,
                    size[0],
                    size[1],
                    size[2],
                );
        }
    }

    /// Records one Trace whose grid the Gpu reads from a Buffer.
    ///
    /// `raygen` names the ray generation Shader Group the Trace starts from, by its
    /// [`shader_binding_table_index`](crate::vulkan::RayTracingPipelineDecl::shader_binding_table_index).
    /// `arguments` holds three `u32` values, in order: width, height, depth. It needs
    /// [`BufferDecl::indirect`](crate::vulkan::BufferDecl::indirect) and
    /// [`BufferDecl::address`](crate::vulkan::BufferDecl::address), and the host writes it before
    /// the command runs.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `arguments` names no live Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `raygen` names no group of the pipeline, and when `arguments` names a Buffer
    /// without a Device Address. A grid the Gpu reads cannot be checked against
    /// [`GraphicsLimits::max_ray_count`](crate::vulkan::GraphicsLimits::max_ray_count).
    pub fn trace_indirect(&self, raygen: u32, arguments: BufferSlice) -> Result<(), BackendError> {
        let address = self
            .command_buffer
            .buffer_data
            .get(arguments.buffer)
            .ok_or(BackendError::InvalidBufferHandle(arguments.buffer))?
            .address
            .expect("trace arguments require BufferDecl::address")
            .as_u64()
            + u64::from(arguments.offset);
        let table = self.table;
        let raygen = table.raygen_region(raygen);
        unsafe {
            self.command_buffer
                .device
                .ray_tracing_pipeline
                .cmd_trace_rays_indirect(
                    self.command_buffer.command_buffer,
                    &raygen,
                    &table.miss,
                    &table.hit,
                    &table.callable,
                    address,
                );
        }
        Ok(())
    }
}

impl<'a> CommandBuffer<'a> {
    pub(crate) fn raw(&self) -> vk::CommandBuffer {
        self.command_buffer
    }

    /// The queue this recording is submitted to.
    pub fn queue(&self) -> Queue {
        self.role
    }

    /// Ends the recording, submits it to the Gpu Queue and consumes the [`CommandBuffer`].
    ///
    /// The recorded Command Buffer runs once every point in `wait` is reached and signals every
    /// sync in `signal` at [`PipelineStage::AllCommands`]. The returned [`Submission`] names the
    /// points they are signalled at, so later work is ordered against this submission by waiting on
    /// them. A submission that signals no Sync hands out an empty [`Submission`], so fire-and-forget
    /// work needs no Sync at all.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidSyncHandle`] when a sync in `wait` or `signal` is not live.
    /// Returns any Vulkan error raised while ending or submitting the command buffer. A submission
    /// that fails consumes the recording with it, so a retry records the work again.
    ///
    /// # Panics
    ///
    /// Panics if `wait` or `signal` holds more than eight syncs.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::vulkan::GraphicsDevice;
    ///
    /// fn submit(device: &GraphicsDevice) -> Result<(), backend::BackendError> {
    ///     let sync = device.create_sync()?;
    ///     let submission = device.command_buffer()?.submit(&[], &[sync])?;
    ///     for point in submission.points() {
    ///         device.wait_sync(*point)?;
    ///     }
    ///     Ok(())
    /// }
    /// ```
    pub fn submit(
        self,
        wait: &[SubmitHandle],
        signal: &[SyncHandle],
    ) -> Result<Submission, BackendError> {
        assert!(
            wait.len() <= MAX_WAITS,
            "at most {MAX_WAITS} wait syncs per submit"
        );
        assert!(
            signal.len() <= MAX_WAITS,
            "at most {MAX_WAITS} signal syncs per submit"
        );
        let wait_infos = wait
            .iter()
            .map(|point| point.build(&self))
            .collect::<Result<ArrayVec<_, MAX_WAITS>, BackendError>>()?;
        unsafe { self.device.raw().end_command_buffer(self.command_buffer) }.vk()?;
        let _submission = self.queue.submission.lock();
        let mut signal_infos = ArrayVec::<vk::SemaphoreSubmitInfo<'_>, MAX_WAITS>::new();
        let mut points = ArrayVec::<SubmitHandle, MAX_WAITS>::new();
        for handle in signal {
            let sync = self
                .syncs
                .get(*handle)
                .ok_or(BackendError::InvalidSyncHandle(*handle))?;
            let count = sync.next_value();
            signal_infos.push(
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(sync.semaphore)
                    .stage_mask(PipelineStage::AllCommands.to_vk())
                    .value(count),
            );
            points.push(SubmitHandle {
                handle: *handle,
                stage: PipelineStage::AllCommands,
                count,
            });
        }
        unsafe {
            self.device.raw().queue_submit2(
                self.queue.queue,
                &[vk::SubmitInfo2::default()
                    .signal_semaphore_infos(&signal_infos)
                    .wait_semaphore_infos(&wait_infos)
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(self.command_buffer)
                    ])],
                vk::Fence::null(),
            )
        }
        .vk()?;
        Ok(Submission { points })
    }

    /// Ends the recording, submits it to the Gpu Queue and presents the Acquired Image.
    ///
    /// The recorded work waits on every point in `wait` and on the Acquired Image's acquire
    /// semaphore, signals its finished semaphore, and is presented as soon as the Gpu reaches it.
    /// The submission runs on the queue the recording belongs to, while the present itself always
    /// goes to the Main Queue.
    /// Record a barrier into [`ImageAccess::Present`] before this call, or the image reaches the
    /// Swapchain in the layout the copy or render left it in. Pass every point the presented work
    /// depends on in `wait`, or the Swapchain can show the image before the work that fills it has
    /// finished.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidSyncHandle`] when a point in `wait` is not live, any Vulkan
    /// error raised while ending or submitting the command buffer, and
    /// [`BackendError::SurfaceLost`] when the surface no longer exists.
    ///
    /// # Panics
    ///
    /// Panics if `wait` holds more than eight points.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::vulkan::{AcquiredImage, GraphicsDevice, PresentOutcome, SubmitHandle};
    ///
    /// fn present(
    ///     device: &GraphicsDevice,
    ///     acquired: AcquiredImage<'_>,
    ///     scene: SubmitHandle,
    /// ) -> Result<PresentOutcome, backend::BackendError> {
    ///     device.command_buffer()?.present(acquired, &[scene])
    /// }
    /// ```
    pub fn present<'b>(
        self,
        acquired: AcquiredImage<'b>,
        wait: &[SubmitHandle],
    ) -> Result<PresentOutcome, BackendError> {
        assert!(
            wait.len() <= MAX_WAITS,
            "at most {MAX_WAITS} wait points per present"
        );
        let mut wait_infos = wait
            .iter()
            .map(|point| point.build(&self))
            .collect::<Result<ArrayVec<_, { MAX_WAITS + 1 }>, BackendError>>()?;
        wait_infos.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(acquired.acquire)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS),
        );
        let signal_infos = [vk::SemaphoreSubmitInfo::default()
            .semaphore(acquired.finished)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
        unsafe { self.device.raw().end_command_buffer(self.command_buffer) }.vk()?;
        {
            let _submission = self.queue.submission.lock();
            unsafe {
                self.device.raw().queue_submit2(
                    self.queue.queue,
                    &[vk::SubmitInfo2::default()
                        .signal_semaphore_infos(&signal_infos)
                        .wait_semaphore_infos(&wait_infos)
                        .command_buffer_infos(&[vk::CommandBufferSubmitInfo::default()
                            .command_buffer(self.command_buffer)])],
                    vk::Fence::null(),
                )
            }
            .vk()?;
        }
        acquired.present()
    }

    fn bind_descriptors(
        &self,
        pipeline: &CompiledPipeline,
        bind_point: vk::PipelineBindPoint,
        descriptors: &[Descriptor],
    ) -> Result<(), BackendError> {
        assert!(
            descriptors.len() <= MAX_DESCRIPTORS,
            "at most {MAX_DESCRIPTORS} descriptors per bind"
        );
        let images = TempArray::new();
        let samplers = TempArray::new();
        let buffers = TempArray::new();
        let acceleration_structure_handles = TempArray::new();
        let acceleration_structure_infos = TempArray::new();
        let mut writes = ArrayVec::<vk::WriteDescriptorSet<'_>, MAX_DESCRIPTORS>::new();
        for (binding, descriptor) in descriptors.iter().enumerate() {
            match *descriptor {
                Descriptor::Sampler(decl) => writes.push(sampler_write(
                    &samplers,
                    binding,
                    self.device.sampler(&decl),
                )),
                Descriptor::SampledColorImage(image) => writes.push(image_write(
                    self,
                    &images,
                    binding,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageAspect::Color,
                    None,
                    image,
                )?),
                Descriptor::SampledDepthImage(image) => writes.push(image_write(
                    self,
                    &images,
                    binding,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageAspect::Depth,
                    None,
                    image,
                )?),
                Descriptor::CombinedColorImageSampler(image, decl) => writes.push(image_write(
                    self,
                    &images,
                    binding,
                    vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageAspect::Color,
                    Some(self.device.sampler(&decl)),
                    image,
                )?),
                Descriptor::CombinedDepthImageSampler(image, decl) => writes.push(image_write(
                    self,
                    &images,
                    binding,
                    vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageAspect::Depth,
                    Some(self.device.sampler(&decl)),
                    image,
                )?),
                Descriptor::StorageImage(image) => writes.push(image_write(
                    self,
                    &images,
                    binding,
                    vk::DescriptorType::STORAGE_IMAGE,
                    vk::ImageLayout::GENERAL,
                    ImageAspect::Color,
                    None,
                    image,
                )?),
                Descriptor::UniformBuffer(buffer) => writes.push(buffer_write(
                    self,
                    &buffers,
                    binding,
                    vk::DescriptorType::UNIFORM_BUFFER,
                    buffer,
                )?),
                Descriptor::StorageBuffer(buffer) => writes.push(buffer_write(
                    self,
                    &buffers,
                    binding,
                    vk::DescriptorType::STORAGE_BUFFER,
                    buffer,
                )?),
                Descriptor::AccelerationStructure(structure) => {
                    writes.push(acceleration_structure_write(
                        self,
                        &acceleration_structure_handles,
                        &acceleration_structure_infos,
                        binding,
                        structure,
                    )?)
                }
                Descriptor::None => {}
            }
        }
        unsafe {
            self.push_descriptors.cmd_push_descriptor_set(
                self.command_buffer,
                bind_point,
                pipeline.layout,
                PUSH_DESCRIPTOR_SET,
                &writes,
            )
        }
        Ok(())
    }

    fn bind_resource_table(&self, pipeline: &CompiledPipeline, bind_point: vk::PipelineBindPoint) {
        unsafe {
            self.device
                .raw()
                .cmd_bind_pipeline(self.command_buffer, bind_point, pipeline.pipeline);
            self.device.raw().cmd_bind_descriptor_sets(
                self.command_buffer,
                bind_point,
                pipeline.layout,
                RESOURCE_TABLE_SET,
                &[self.device.bindless_descriptor_set],
                &[],
            );
        }
    }

    /// Binds a Compute Pipeline, its push Descriptors and the Resource Table for Dispatch.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidComputePipelineHandle`] when `pipeline` is not live, and
    /// [`BackendError::InvalidImageHandle`] or [`BackendError::InvalidBufferHandle`] when a
    /// descriptor names a resource that is not live. Returns any Vulkan error raised while
    /// creating an image view for a descriptor.
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::vulkan::{CommandBuffer, ComputePipelineHandle};
    ///
    /// fn dispatch(
    ///     command_buffer: &mut CommandBuffer,
    ///     pipeline: ComputePipelineHandle,
    /// ) -> Result<(), backend::BackendError> {
    ///     command_buffer
    ///         .bind_compute(pipeline, &[])?
    ///         .dispatch([1920, 1080, 1]);
    ///     Ok(())
    /// }
    /// ```
    pub fn bind_compute(
        &mut self,
        pipeline: ComputePipelineHandle,
        descriptors: &[Descriptor],
    ) -> Result<Dispatches<'_, 'a>, BackendError> {
        let pipeline = self
            .compute_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidComputePipelineHandle(pipeline))?;
        let workgroup_size = pipeline.workgroup_size();
        self.bind_descriptors(pipeline, vk::PipelineBindPoint::COMPUTE, descriptors)?;
        self.bind_resource_table(pipeline, vk::PipelineBindPoint::COMPUTE);
        Ok(Dispatches {
            command_buffer: self,
            workgroup_size,
        })
    }

    /// Binds a Ray Tracing Pipeline, its push Descriptors and the Resource Table for a Trace.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidRayTracingPipelineHandle`] when `pipeline` is not live,
    /// [`BackendError::InvalidAccelerationStructureHandle`] when a descriptor names an Acceleration
    /// Structure that is not live, and [`BackendError::InvalidImageHandle`] or
    /// [`BackendError::InvalidBufferHandle`] when a descriptor names a resource that is not live.
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries.
    pub fn bind_ray_tracing(
        &mut self,
        pipeline: RayTracingPipelineHandle,
        descriptors: &[Descriptor],
    ) -> Result<Traces<'_, 'a>, BackendError> {
        let pipeline = self
            .ray_tracing_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidRayTracingPipelineHandle(pipeline))?;
        let table = pipeline.shader_binding_table;
        self.bind_descriptors(
            pipeline,
            vk::PipelineBindPoint::RAY_TRACING_KHR,
            descriptors,
        )?;
        self.bind_resource_table(pipeline, vk::PipelineBindPoint::RAY_TRACING_KHR);
        Ok(Traces {
            command_buffer: self,
            table,
        })
    }

    /// Records one build of every Acceleration Structure in `builds`.
    ///
    /// A build reads the geometry its entry's declaration names and writes the structure. The
    /// scratch is the caller's: size each structure's with
    /// [`GraphicsDevice::acceleration_structure_scratch_size`], declare the Buffers with
    /// [`BufferDecl::storage`](crate::vulkan::BufferDecl::storage) and
    /// [`BufferDecl::address`](crate::vulkan::BufferDecl::address), and keep them alive until the
    /// Gpu has run the builds. Slices of one scratch Buffer serve a whole batch, so a caller
    /// suballocates them at
    /// [`GraphicsLimits::scratch_alignment`](crate::vulkan::GraphicsLimits::scratch_alignment)
    /// and passes one entry per structure.
    ///
    /// The call moves each structure's storage from
    /// [`BufferAccess::AccelerationStructureRead`] to [`BufferAccess::AccelerationStructureWrite`]
    /// and back, so the caller records no barrier around the structures. It moves nothing else: a
    /// Buffer a geometry reads, and an instance Buffer a top-level structure reads, have to reach
    /// [`BufferAccess::AccelerationStructureBuildRead`] before the call.
    ///
    /// The Gpu runs the builds of one call in any order, so a top-level structure cannot read a
    /// bottom-level structure that the same call builds; record those in two calls. A call of more
    /// than eight builds is recorded as batches of eight, and the Gpu runs those batches in the
    /// order they were recorded.
    ///
    /// Scratch is not synchronized by the call: the scratch slices of one call have to be disjoint,
    /// and scratch a later call reuses needs its own barrier.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidAccelerationStructureHandle`] when an entry names a structure
    /// that is not live, and [`BackendError::InvalidBufferHandle`] when an entry names scratch or a
    /// buffer a geometry names that is not live.
    ///
    /// # Panics
    ///
    /// When an entry's scratch is smaller than its build needs, when an entry's scratch address is
    /// not aligned to
    /// [`GraphicsLimits::scratch_alignment`](crate::vulkan::GraphicsLimits::scratch_alignment),
    /// and when a buffer a structure's geometry names has no Device Address.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::vulkan::{
    ///     AccelerationStructureBuild, AccelerationStructureDecl, AccelerationStructureHandle,
    ///     BufferSlice, CommandBuffer,
    /// };
    ///
    /// fn build(
    ///     command_buffer: &CommandBuffer,
    ///     scene: AccelerationStructureHandle,
    ///     scratch: BufferSlice,
    ///     decl: AccelerationStructureDecl,
    /// ) -> Result<(), backend::BackendError> {
    ///     command_buffer
    ///         .build_acceleration_structures(&[AccelerationStructureBuild::new(scene, scratch, decl)])
    /// }
    /// ```
    pub fn build_acceleration_structures(
        &self,
        builds: &[AccelerationStructureBuild<'_>],
    ) -> Result<(), BackendError> {
        let alignment = u64::from(self.device.limits().scratch_alignment);
        for batch in builds.chunks(MAX_BUILDS) {
            let mut entries = ArrayVec::<_, MAX_BUILDS>::new();
            for build in batch {
                let structure = self.acceleration_structures.get(build.structure).ok_or(
                    BackendError::InvalidAccelerationStructureHandle(build.structure),
                )?;
                let storage = BufferSlice {
                    buffer: structure.storage,
                    offset: 0,
                    size: self
                        .buffer_data
                        .get(structure.storage)
                        .ok_or(BackendError::InvalidBufferHandle(structure.storage))?
                        .size,
                };
                let scratch = self
                    .buffer_data
                    .get(build.scratch.buffer)
                    .ok_or(BackendError::InvalidBufferHandle(build.scratch.buffer))?;
                self.device.validate_geometry(build.decl.geometry());
                let sizes = self.device.build_sizes(
                    build.decl.geometry(),
                    build.decl.flags(),
                    &self.buffer_data,
                )?;
                let scratch_size = match build.mode {
                    BuildMode::Build => sizes.build_scratch_size,
                    BuildMode::Update => sizes.update_scratch_size,
                };
                assert!(
                    u64::from(build.scratch.size) >= scratch_size,
                    "acceleration structure build requires {scratch_size} bytes of scratch"
                );
                let address = scratch
                    .address
                    .expect("acceleration structure scratch requires BufferDecl::address")
                    .as_u64()
                    + u64::from(build.scratch.offset);
                assert!(
                    address.is_multiple_of(alignment),
                    "acceleration structure scratch requires an address aligned to {alignment} bytes"
                );
                entries.push((storage, structure.structure, address, build));
            }
            self.structure_barriers(&entries, BufferAccess::AccelerationStructureWrite)?;
            let mut geometries = ArrayVec::<_, { MAX_BUILDS * MAX_GEOMETRIES }>::new();
            let mut geometry_spans = ArrayVec::<_, MAX_BUILDS>::new();
            for (_, _, _, build) in &entries {
                let start = geometries.len();
                build
                    .decl
                    .geometry()
                    .infos(&self.buffer_data, &mut geometries)?;
                geometry_spans.push((start, geometries.len() - start));
            }
            let mut ranges = ArrayVec::<_, { MAX_BUILDS * MAX_GEOMETRIES }>::new();
            let mut range_spans = ArrayVec::<_, MAX_BUILDS>::new();
            for (_, _, _, build) in &entries {
                let start = ranges.len();
                build.decl.geometry().ranges(&mut ranges);
                range_spans.push((start, ranges.len() - start));
            }
            let mut infos = ArrayVec::<_, MAX_BUILDS>::new();
            let mut range_slices = ArrayVec::<_, MAX_BUILDS>::new();
            for ((entry, geometry_span), range_span) in
                entries.iter().zip(&geometry_spans).zip(&range_spans)
            {
                let (_, structure, address, build) = entry;
                infos.push(
                    vk::AccelerationStructureBuildGeometryInfoKHR::default()
                        .ty(build.decl.geometry().ty())
                        .mode(build.mode.to_vk())
                        .flags(build.decl.flags().to_vk())
                        .dst_acceleration_structure(*structure)
                        .geometries(&geometries[geometry_span.0..geometry_span.0 + geometry_span.1])
                        .scratch_data(vk::DeviceOrHostAddressKHR {
                            device_address: *address,
                        }),
                );
                range_slices.push(&ranges[range_span.0..range_span.0 + range_span.1]);
            }
            unsafe {
                self.device
                    .acceleration_structure
                    .cmd_build_acceleration_structures(self.command_buffer, &infos, &range_slices)
            }
            self.structure_barriers(&entries, BufferAccess::AccelerationStructureRead)?;
        }
        Ok(())
    }

    fn structure_barriers(
        &self,
        entries: &ArrayVec<
            (
                BufferSlice,
                vk::AccelerationStructureKHR,
                u64,
                &AccelerationStructureBuild<'_>,
            ),
            MAX_BUILDS,
        >,
        to: BufferAccess,
    ) -> Result<(), BackendError> {
        let from = if to == BufferAccess::AccelerationStructureWrite {
            BufferAccess::AccelerationStructureRead
        } else {
            BufferAccess::AccelerationStructureWrite
        };
        let mut barriers = ArrayVec::<vk::BufferMemoryBarrier2<'_>, MAX_BUILDS>::new();
        for (storage, _, _, _) in entries {
            if let Some(barrier) = BufferAccess::transit(from, to) {
                let buffer = *self
                    .buffers
                    .get(storage.buffer)
                    .ok_or(BackendError::InvalidBufferHandle(storage.buffer))?;
                barriers.push(
                    barrier
                        .buffer(buffer)
                        .offset(storage.offset as _)
                        .size(storage.size as _),
                );
            }
        }
        if barriers.is_empty() {
            return Ok(());
        }
        unsafe {
            self.device.raw().cmd_pipeline_barrier2(
                self.command_buffer,
                &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
            )
        }
        Ok(())
    }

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
    /// # Examples
    ///
    /// ```no_run
    /// use backend::vulkan::{Barrier, BufferAccess, BufferSlice, CommandBuffer};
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
        for batch in barriers.chunks(MAX_BARRIERS) {
            let mut images = ArrayVec::<vk::ImageMemoryBarrier2<'_>, MAX_BARRIERS>::new();
            let mut buffers = ArrayVec::<vk::BufferMemoryBarrier2<'_>, MAX_BARRIERS>::new();
            for barrier in batch {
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
                        let image = self
                            .images
                            .get(image)
                            .ok_or(BackendError::InvalidImageHandle(image))?;
                        images.push(
                            barrier
                                .image(image.image)
                                .subresource_range(area.to_vk(image)),
                        );
                    }
                    Barrier::Buffer { slice, from, to } => {
                        let Some(barrier) = BufferAccess::transit(from, to) else {
                            continue;
                        };
                        let buffer = self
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
                continue;
            }
            unsafe {
                self.device.raw().cmd_pipeline_barrier2(
                    self.command_buffer,
                    &vk::DependencyInfo::default()
                        .image_memory_barriers(&images)
                        .buffer_memory_barriers(&buffers),
                )
            }
        }
        Ok(())
    }

    /// Records a copy between two Gpu Buffers.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `src` or `dst` is not live.
    pub fn copy_buffer_to_buffer(
        &self,
        src: BufferHandle,
        dst: BufferHandle,
        regions: &[BufferCopy],
    ) -> Result<(), BackendError> {
        let src = *self
            .buffers
            .get(src)
            .ok_or(BackendError::InvalidBufferHandle(src))?;
        let dst = *self
            .buffers
            .get(dst)
            .ok_or(BackendError::InvalidBufferHandle(dst))?;
        for batch in regions.chunks(MAX_COPIES) {
            let mut copies = ArrayVec::<vk::BufferCopy, MAX_COPIES>::new();
            for region in batch {
                copies.push(vk::BufferCopy {
                    src_offset: region.src_offset,
                    dst_offset: region.dst_offset,
                    size: region.size,
                });
            }
            unsafe {
                self.device
                    .raw()
                    .cmd_copy_buffer(self.command_buffer, src, dst, &copies)
            }
        }
        Ok(())
    }

    /// Records a copy from a Gpu Buffer into an Image at transfer-destination layout.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `src` is not live and
    /// [`BackendError::InvalidImageHandle`] when `dst` is not live.
    pub fn copy_buffer_to_image(
        &self,
        src: BufferHandle,
        dst: ImageHandle,
        regions: &[ImageCopy],
    ) -> Result<(), BackendError> {
        let src = *self
            .buffers
            .get(src)
            .ok_or(BackendError::InvalidBufferHandle(src))?;
        let dst = self
            .images
            .get(dst)
            .ok_or(BackendError::InvalidImageHandle(dst))?
            .image;
        for batch in regions.chunks(MAX_COPIES) {
            let mut copies = ArrayVec::<vk::BufferImageCopy, MAX_COPIES>::new();
            for region in batch {
                copies.push(region.to_vk());
            }
            unsafe {
                self.device.raw().cmd_copy_buffer_to_image(
                    self.command_buffer,
                    src,
                    dst,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &copies,
                )
            }
        }
        Ok(())
    }

    /// Records a copy from an Image at transfer-source layout into a Gpu Buffer.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidImageHandle`] when `src` is not live and
    /// [`BackendError::InvalidBufferHandle`] when `dst` is not live.
    pub fn copy_image_to_buffer(
        &self,
        src: ImageHandle,
        dst: BufferHandle,
        regions: &[ImageCopy],
    ) -> Result<(), BackendError> {
        let src = self
            .images
            .get(src)
            .ok_or(BackendError::InvalidImageHandle(src))?
            .image;
        let dst = *self
            .buffers
            .get(dst)
            .ok_or(BackendError::InvalidBufferHandle(dst))?;
        for batch in regions.chunks(MAX_COPIES) {
            let mut copies = ArrayVec::<vk::BufferImageCopy, MAX_COPIES>::new();
            for region in batch {
                copies.push(region.to_vk());
            }
            unsafe {
                self.device.raw().cmd_copy_image_to_buffer(
                    self.command_buffer,
                    src,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    dst,
                    &copies,
                )
            }
        }
        Ok(())
    }

    /// Records a copy from one Image into another.
    ///
    /// Both Images cover the same regions, so a mip chain is built by copying a level into the one
    /// below it once the level above was filtered, and a render target is duplicated by copying it
    /// whole. The copy is a transfer like any other, so the Images reach
    /// [`ImageAccess::TransferRead`] and [`ImageAccess::TransferWrite`] around it.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidImageHandle`] when `src` or `dst` names no live Image.
    pub fn copy_image_to_image(
        &self,
        src: ImageHandle,
        dst: ImageHandle,
        regions: &[ImageRegion],
    ) -> Result<(), BackendError> {
        let src = self
            .images
            .get(src)
            .ok_or(BackendError::InvalidImageHandle(src))?
            .image;
        let dst = self
            .images
            .get(dst)
            .ok_or(BackendError::InvalidImageHandle(dst))?
            .image;
        for batch in regions.chunks(MAX_COPIES) {
            let mut copies = ArrayVec::<vk::ImageCopy, MAX_COPIES>::new();
            for region in batch {
                copies.push(region.to_vk());
            }
            unsafe {
                self.device.raw().cmd_copy_image(
                    self.command_buffer,
                    src,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    dst,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &copies,
                )
            }
        }
        Ok(())
    }

    fn image_extent(&self, handle: ImageHandle) -> Result<[u32; 3], BackendError> {
        Ok(self
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .size
            .extent())
    }

    /// Begins a Render Pass over the given Attachments and consumes the [`CommandBuffer`].
    ///
    /// The render area is the extent of the first color attachment, or of the depth attachment
    /// when there are no color attachments, and every Attachment has to share it. The pass starts
    /// with a [`Viewport`] and a [`Scissor`] over that area.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidImageHandle`] when an attachment image is not live, and any
    /// Vulkan error raised while creating an image view.
    ///
    /// # Panics
    ///
    /// Panics if `color` and `depth` are both empty, if `color` holds more than sixteen
    /// attachments, and if the Attachments do not all have the extent of the first one.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::vulkan::{
    ///     Attachment, Draw, GraphicsDevice, GraphicsPipelineHandle, ImageHandle,
    /// };
    ///
    /// fn draw_frame(
    ///     device: &GraphicsDevice,
    ///     target: ImageHandle,
    ///     pipeline: GraphicsPipelineHandle,
    /// ) -> Result<(), backend::BackendError> {
    ///     let attachment = Attachment::color(target).clear_color([0.0, 0.0, 0.0, 1.0]);
    ///     let sync = device.create_sync()?;
    ///     let mut render = device.command_buffer()?.render(&[attachment], None)?;
    ///     let triangle = Draw {
    ///         vertex_count: 3,
    ///         instance_count: 1,
    ///         first_vertex: 0,
    ///         first_instance: 0,
    ///     };
    ///     render.bind(pipeline, &[])?.draw(&[triangle]);
    ///     render.end().submit(&[], &[sync])?;
    ///     Ok(())
    /// }
    /// ```
    pub fn render(
        self,
        color: &[Attachment],
        depth: Option<Attachment>,
    ) -> Result<RenderPass<'a>, BackendError> {
        RenderPass::new(self, color, depth)
    }
}

/// One image a Render Pass writes, with how it is loaded and stored.
///
/// Build it with [`Attachment::color`] or [`Attachment::depth`] and refine it with the chained
/// mutators. An attachment loads the previous contents and stores the result unless told
/// otherwise.
#[derive(Clone, Copy)]
pub struct Attachment {
    image: ImageHandle,
    aspect: ImageAspect,
    store: vk::AttachmentStoreOp,
    load: vk::AttachmentLoadOp,
    clear: vk::ClearValue,
}

impl fmt::Debug for Attachment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attachment")
            .field("image", &self.image)
            .field("aspect", &self.aspect)
            .field("load", &self.load)
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}

impl Attachment {
    fn new(image: ImageHandle, aspect: ImageAspect) -> Self {
        Self {
            image,
            aspect,
            store: vk::AttachmentStoreOp::STORE,
            load: vk::AttachmentLoadOp::LOAD,
            clear: vk::ClearValue::default(),
        }
    }

    /// A color Attachment over the color aspect of `image`.
    #[must_use]
    pub fn color(image: ImageHandle) -> Self {
        Self::new(image, ImageAspect::Color)
    }

    /// A depth Attachment over the depth aspect of `image`.
    #[must_use]
    pub fn depth(image: ImageHandle) -> Self {
        Self::new(image, ImageAspect::Depth)
    }

    /// Loads the previous contents of the Attachment and drops any clear value.
    #[must_use]
    pub fn load(mut self) -> Self {
        self.load = vk::AttachmentLoadOp::LOAD;
        self.clear = vk::ClearValue::default();
        self
    }

    /// Clears the Attachment to `value` before the Render Pass reads it.
    ///
    /// # Panics
    ///
    /// Panics if the Attachment was not created by [`Attachment::color`].
    #[must_use]
    pub fn clear_color(mut self, value: [f32; 4]) -> Self {
        assert!(
            self.aspect == ImageAspect::Color,
            "clear_color requires a color attachment"
        );
        self.load = vk::AttachmentLoadOp::CLEAR;
        self.clear = vk::ClearValue {
            color: vk::ClearColorValue { float32: value },
        };
        self
    }

    /// Clears the depth Attachment to `value` before the Render Pass reads it.
    ///
    /// # Panics
    ///
    /// Panics if the Attachment was not created by [`Attachment::depth`].
    #[must_use]
    pub fn clear_depth(mut self, value: f32) -> Self {
        assert!(
            self.aspect == ImageAspect::Depth,
            "clear_depth requires a depth attachment"
        );
        self.load = vk::AttachmentLoadOp::CLEAR;
        self.clear = vk::ClearValue {
            depth_stencil: vk::ClearDepthStencilValue::default().depth(value),
        };
        self
    }

    /// Discards the Attachment contents when the Render Pass ends.
    #[must_use]
    pub fn discard(mut self) -> Self {
        self.store = vk::AttachmentStoreOp::DONT_CARE;
        self
    }

    fn image(&self) -> ImageHandle {
        self.image
    }

    fn build<'a>(
        self,
        command_buffer: &CommandBuffer<'a>,
    ) -> Result<vk::RenderingAttachmentInfo<'a>, BackendError> {
        let view = command_buffer
            .images
            .get(self.image)
            .ok_or(BackendError::InvalidImageHandle(self.image))?
            .view_or_create(command_buffer.device.raw(), self.aspect)?;
        let layout = match self.aspect {
            ImageAspect::Depth => vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
            ImageAspect::Color => vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        };
        Ok(vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(layout)
            .load_op(self.load)
            .store_op(self.store)
            .clear_value(self.clear))
    }
}

/// The vertex and instance range of one Draw Call.
///
/// # Examples
///
/// ```
/// use backend::vulkan::Draw;
///
/// fn draws() -> [Draw; 2] {
///     [
///         Draw {
///             vertex_count: 3,
///             instance_count: 1,
///             first_vertex: 0,
///             first_instance: 0,
///         },
///         Draw {
///             vertex_count: 3,
///             instance_count: 4,
///             first_vertex: 6,
///             first_instance: 1,
///         },
///     ]
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Draw {
    /// How many vertices the Draw Call reads.
    pub vertex_count: u32,
    /// How many instances the Draw Call runs.
    pub instance_count: u32,
    /// The first vertex the Draw Call reads.
    pub first_vertex: u32,
    /// The first instance index the Draw Call uses.
    pub first_instance: u32,
}

/// One indexed Draw Call.
///
/// It reads its indices from the Index Buffer bound before it, and the index each vertex shader
/// invocation runs on is what a vertex shader pulls its vertex data by.
#[derive(Debug, Clone, Copy)]
pub struct DrawIndexed {
    /// How many indices the Draw Call reads.
    pub index_count: u32,
    /// How many instances the Draw Call runs.
    pub instance_count: u32,
    /// The first index the Draw Call reads.
    pub first_index: u32,
    /// The value added to every index the Draw Call reads.
    pub vertex_offset: i32,
    /// The first instance index the Draw Call uses.
    pub first_instance: u32,
}

/// The width of the indices an Index Buffer holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IndexType {
    /// Sixteen-bit indices.
    U16,
    /// Thirty-two-bit indices.
    U32,
}

impl IndexType {
    fn to_vk(self) -> vk::IndexType {
        match self {
            Self::U16 => vk::IndexType::UINT16,
            Self::U32 => vk::IndexType::UINT32,
        }
    }
}

/// Recording context for the inside of one Render Pass.
///
/// A `RenderPass` owns the [`CommandBuffer`] it was created from, so nothing else can be recorded
/// while the Render Pass is open. Call [`RenderPass::end`] to get the [`CommandBuffer`] back.
/// Dropping it without `end` discards the recording.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::{
///     Attachment, Draw, GraphicsDevice, GraphicsPipelineHandle, ImageHandle, RenderPass,
/// };
///
/// fn draw_frame(
///     device: &GraphicsDevice,
///     target: ImageHandle,
///     pipeline: GraphicsPipelineHandle,
/// ) -> Result<(), backend::BackendError> {
///     let attachment = Attachment::color(target).clear_color([0.0, 0.0, 0.0, 1.0]);
///     let sync = device.create_sync()?;
///     let mut render: RenderPass<'_> = device.command_buffer()?.render(&[attachment], None)?;
///     let triangle = Draw {
///         vertex_count: 3,
///         instance_count: 1,
///         first_vertex: 0,
///         first_instance: 0,
///     };
///     render.bind(pipeline, &[])?.draw(&[triangle]);
///     render.end().submit(&[], &[sync])?;
///     Ok(())
/// }
/// ```
pub struct RenderPass<'a> {
    inner: CommandBuffer<'a>,
}

impl fmt::Debug for RenderPass<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RenderPass")
            .field("command_buffer", &self.inner)
            .finish_non_exhaustive()
    }
}

impl<'a> RenderPass<'a> {
    fn new(
        inner: CommandBuffer<'a>,
        color: &[Attachment],
        depth: Option<Attachment>,
    ) -> Result<Self, BackendError> {
        assert!(
            !color.is_empty() || depth.is_some(),
            "render requires at least one attachment"
        );
        assert!(
            color.len() <= MAX_ATTACHMENTS,
            "at most {MAX_ATTACHMENTS} color attachments per render"
        );
        let mut color_infos = ArrayVec::<vk::RenderingAttachmentInfo<'a>, MAX_ATTACHMENTS>::new();
        for attachment in color {
            color_infos.push(attachment.build(&inner)?);
        }
        let depth_info = depth
            .map(|attachment| attachment.build(&inner))
            .transpose()?;
        let reference = color
            .first()
            .or(depth.as_ref())
            .expect("render requires at least one attachment");
        let extent = inner.image_extent(reference.image())?;
        for attachment in color.iter().chain(depth.as_ref()) {
            assert_eq!(
                inner.image_extent(attachment.image())?,
                extent,
                "every attachment shares the render area"
            );
        }
        let default_depth = vk::RenderingAttachmentInfo::default();
        let rendering_info = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: vk::Extent2D {
                    width: extent[0],
                    height: extent[1],
                },
            })
            .layer_count(1)
            .color_attachments(&color_infos)
            .depth_attachment(depth_info.as_ref().unwrap_or(&default_depth));
        unsafe {
            inner
                .device
                .raw()
                .cmd_begin_rendering(inner.command_buffer, &rendering_info)
        }
        let render_pass = RenderPass { inner };
        render_pass.record_viewport(Viewport::new(extent[0] as f32, extent[1] as f32));
        render_pass.record_scissor(Scissor::new(extent[0], extent[1]));
        Ok(render_pass)
    }

    /// Ends the Render Pass and returns the [`CommandBuffer`] it was opened from.
    pub fn end(self) -> CommandBuffer<'a> {
        unsafe {
            self.inner
                .device
                .raw()
                .cmd_end_rendering(self.inner.command_buffer)
        }
        self.inner
    }

    fn record_viewport(&self, viewport: Viewport) {
        unsafe {
            self.inner.device.raw().cmd_set_viewport(
                self.inner.command_buffer,
                0,
                &[vk::Viewport {
                    x: viewport.x,
                    y: viewport.y,
                    width: viewport.width,
                    height: viewport.height,
                    min_depth: viewport.min_depth,
                    max_depth: viewport.max_depth,
                }],
            )
        }
    }

    fn record_scissor(&self, scissor: Scissor) {
        unsafe {
            self.inner.device.raw().cmd_set_scissor(
                self.inner.command_buffer,
                0,
                &[vk::Rect2D {
                    offset: vk::Offset2D {
                        x: scissor.x,
                        y: scissor.y,
                    },
                    extent: vk::Extent2D {
                        width: scissor.width,
                        height: scissor.height,
                    },
                }],
            )
        }
    }

    /// Binds a Graphics Pipeline, its push Descriptors and the Resource Table for Draw Calls.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidGraphicsPipelineHandle`] when `pipeline` is not live, and
    /// [`BackendError::InvalidImageHandle`] or [`BackendError::InvalidBufferHandle`] when a
    /// descriptor names a resource that is not live. Returns any Vulkan error raised while
    /// creating an image view for a descriptor.
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries.
    pub fn bind(
        &mut self,
        pipeline: GraphicsPipelineHandle,
        descriptors: &[Descriptor],
    ) -> Result<Draws<'_, 'a>, BackendError> {
        let pipeline = self
            .inner
            .graphics_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidGraphicsPipelineHandle(pipeline))?;
        self.inner
            .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors)?;
        self.inner
            .bind_resource_table(pipeline, vk::PipelineBindPoint::GRAPHICS);
        Ok(Draws { pass: self })
    }

    /// Binds a Mesh Pipeline, its push Descriptors and the Resource Table for Mesh Shader draws.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidMeshPipelineHandle`] when `pipeline` is not live, and
    /// [`BackendError::InvalidImageHandle`] or [`BackendError::InvalidBufferHandle`] when a
    /// descriptor names a resource that is not live. Returns any Vulkan error raised while
    /// creating an image view for a descriptor.
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries.
    pub fn bind_mesh(
        &mut self,
        pipeline: MeshPipelineHandle,
        descriptors: &[Descriptor],
    ) -> Result<MeshDraws<'_, 'a>, BackendError> {
        let pipeline = self
            .inner
            .mesh_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidMeshPipelineHandle(pipeline))?;
        self.inner
            .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors)?;
        self.inner
            .bind_resource_table(pipeline, vk::PipelineBindPoint::GRAPHICS);
        Ok(MeshDraws { pass: self })
    }
}

/// Recording context bound to one Graphics Pipeline.
///
/// It is handed out by [`RenderPass::bind`], which binds the pipeline, its push Descriptors
/// and the Resource Table. It borrows the Render Pass exclusively, so a Draw Call cannot be recorded
/// without that binding, cannot outlive the pass it draws into, and no other recording can happen
/// while it is alive.
pub struct Draws<'r, 'a> {
    pass: &'r mut RenderPass<'a>,
}

impl fmt::Debug for Draws<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Draws").finish_non_exhaustive()
    }
}

impl Draws<'_, '_> {
    /// Records `viewport` for the Draw Calls that follow.
    pub fn viewport(&self, viewport: Viewport) {
        self.pass.record_viewport(viewport);
    }

    /// Records `scissor` for the Draw Calls that follow.
    pub fn scissor(&self, scissor: Scissor) {
        self.pass.record_scissor(scissor);
    }

    /// Records `barriers` between the Draw Calls recorded so far and those that follow.
    ///
    /// The Render Pass stays open, so a Draw Call that writes an Image can be synchronized against
    /// one that samples it without ending the pass. A barrier recorded here has to leave the Images
    /// the Bind's Descriptors read in the layout they were bound with, and the Attachments in the
    /// layout the Render Pass pinned them to; anything else reads them in a layout the Gpu was not
    /// told about.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::barrier`] returns.
    pub fn barrier(&self, barriers: &[Barrier]) -> Result<(), BackendError> {
        self.pass.inner.barrier(barriers)
    }

    /// Binds `indices` as the Index Buffer the indexed Draw Calls read.
    ///
    /// The Draw Calls index from the first index of the binding, so `first_index` in a
    /// [`DrawIndexed`] counts from there. The Buffer needs
    /// [`BufferDecl::index`](crate::vulkan::BufferDecl::index), and `offset` has to be a multiple of
    /// the index width.
    ///
    /// The binding is command buffer state, not part of the Bind: it survives later Binds, barriers
    /// and Render Passes until another Index Buffer is bound.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `indices` names no live Buffer.
    pub fn bind_index_buffer(
        &self,
        indices: BufferSlice,
        ty: IndexType,
    ) -> Result<(), BackendError> {
        let buffer = *self
            .pass
            .inner
            .buffers
            .get(indices.buffer)
            .ok_or(BackendError::InvalidBufferHandle(indices.buffer))?;
        unsafe {
            self.pass.inner.device.raw().cmd_bind_index_buffer(
                self.pass.inner.command_buffer,
                buffer,
                indices.offset as _,
                ty.to_vk(),
            )
        }
        Ok(())
    }

    /// Records one indexed Draw Call per entry of `draws`.
    pub fn draw_indexed(&self, draws: &[DrawIndexed]) {
        let device = self.pass.inner.device.raw();
        let command_buffer = self.pass.inner.command_buffer;
        draws.iter().for_each(|draw| unsafe {
            device.cmd_draw_indexed(
                command_buffer,
                draw.index_count,
                draw.instance_count,
                draw.first_index,
                draw.vertex_offset,
                draw.first_instance,
            )
        });
    }

    /// Records one indexed Draw Call for each `vk::DrawIndexedIndirectCommand`-shaped entry.
    ///
    /// Each entry holds, in order: the index count, the instance count, the first index, the vertex
    /// offset, and the first instance. The number of Draw Calls is the byte size of `arguments` over
    /// the size of one entry.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `arguments` names no live Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `arguments` is not a whole number of entries.
    pub fn draw_indexed_indirect(&self, arguments: BufferSlice) -> Result<(), BackendError> {
        let buffer = *self
            .pass
            .inner
            .buffers
            .get(arguments.buffer)
            .ok_or(BackendError::InvalidBufferHandle(arguments.buffer))?;
        let stride = mem::size_of::<vk::DrawIndexedIndirectCommand>() as u32;
        assert_eq!(
            arguments.size % stride,
            0,
            "one indirect indexed Draw Call takes {stride} bytes"
        );
        unsafe {
            self.pass.inner.device.raw().cmd_draw_indexed_indirect(
                self.pass.inner.command_buffer,
                buffer,
                arguments.offset as _,
                arguments.size / stride,
                stride,
            )
        }
        Ok(())
    }

    /// Records one Draw Call per entry of `draws`.
    pub fn draw(&self, draws: &[Draw]) {
        let device = self.pass.inner.device.raw();
        let command_buffer = self.pass.inner.command_buffer;
        draws.iter().for_each(|draw| unsafe {
            device.cmd_draw(
                command_buffer,
                draw.vertex_count,
                draw.instance_count,
                draw.first_vertex,
                draw.first_instance,
            )
        });
    }

    /// Records one Draw Call per entry of `arguments`, as many as `count` says.
    ///
    /// `count` holds a `u32` the Gpu writes: how many of the entries of `arguments` to run, up to
    /// `max_draws`. The Gpu reads it after the work that wrote it, so a compute pass decides how
    /// many Draw Calls a visible set needs.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `arguments` or `count` names no live
    /// Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `arguments` is not a whole number of entries.
    pub fn draw_indirect_count(
        &self,
        arguments: BufferSlice,
        count: BufferSlice,
        max_draws: u32,
    ) -> Result<(), BackendError> {
        let arguments_buffer = *self
            .pass
            .inner
            .buffers
            .get(arguments.buffer)
            .ok_or(BackendError::InvalidBufferHandle(arguments.buffer))?;
        let count_buffer = *self
            .pass
            .inner
            .buffers
            .get(count.buffer)
            .ok_or(BackendError::InvalidBufferHandle(count.buffer))?;
        let stride = mem::size_of::<vk::DrawIndirectCommand>() as u32;
        assert_eq!(
            arguments.size % stride,
            0,
            "one indirect Draw Call takes {stride} bytes"
        );
        unsafe {
            self.pass.inner.device.raw().cmd_draw_indirect_count(
                self.pass.inner.command_buffer,
                arguments_buffer,
                arguments.offset as _,
                count_buffer,
                count.offset as _,
                max_draws,
                stride,
            )
        }
        Ok(())
    }

    /// Records one indexed Draw Call per entry of `arguments`, as many as `count` says.
    ///
    /// `count` holds a `u32` the Gpu writes: how many of the entries of `arguments` to run, up to
    /// `max_draws`.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `arguments` or `count` names no live
    /// Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `arguments` is not a whole number of entries.
    pub fn draw_indexed_indirect_count(
        &self,
        arguments: BufferSlice,
        count: BufferSlice,
        max_draws: u32,
    ) -> Result<(), BackendError> {
        let arguments_buffer = *self
            .pass
            .inner
            .buffers
            .get(arguments.buffer)
            .ok_or(BackendError::InvalidBufferHandle(arguments.buffer))?;
        let count_buffer = *self
            .pass
            .inner
            .buffers
            .get(count.buffer)
            .ok_or(BackendError::InvalidBufferHandle(count.buffer))?;
        let stride = mem::size_of::<vk::DrawIndexedIndirectCommand>() as u32;
        assert_eq!(
            arguments.size % stride,
            0,
            "one indirect indexed Draw Call takes {stride} bytes"
        );
        unsafe {
            self.pass
                .inner
                .device
                .raw()
                .cmd_draw_indexed_indirect_count(
                    self.pass.inner.command_buffer,
                    arguments_buffer,
                    arguments.offset as _,
                    count_buffer,
                    count.offset as _,
                    max_draws,
                    stride,
                )
        }
        Ok(())
    }

    /// Records one Draw Call for each `vk::DrawIndirectCommand`-shaped entry of `arguments`.
    ///
    /// Each entry holds, in order: the vertex count, the instance count, the first vertex, and the
    /// first instance. The number of Draw Calls is the byte size of `arguments` over the size of
    /// one entry.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `arguments` names no live Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `arguments` is not a whole number of entries.
    pub fn draw_indirect(&self, arguments: BufferSlice) -> Result<(), BackendError> {
        let buffer = *self
            .pass
            .inner
            .buffers
            .get(arguments.buffer)
            .ok_or(BackendError::InvalidBufferHandle(arguments.buffer))?;
        let stride = mem::size_of::<vk::DrawIndirectCommand>() as u32;
        assert_eq!(
            arguments.size % stride,
            0,
            "one indirect Draw Call takes {stride} bytes"
        );
        unsafe {
            self.pass.inner.device.raw().cmd_draw_indirect(
                self.pass.inner.command_buffer,
                buffer,
                arguments.offset as _,
                arguments.size / stride,
                stride,
            )
        }
        Ok(())
    }
}

/// Recording context bound to one Mesh Pipeline.
///
/// It is handed out by [`RenderPass::bind_mesh`], which binds the pipeline, its push
/// Descriptors and the Resource Table. It borrows the Render Pass exclusively, so a Mesh Shader draw
/// cannot be recorded without that binding and no other recording can happen while it is alive.
pub struct MeshDraws<'r, 'a> {
    pass: &'r mut RenderPass<'a>,
}

impl fmt::Debug for MeshDraws<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MeshDraws").finish_non_exhaustive()
    }
}

impl MeshDraws<'_, '_> {
    /// Records `viewport` for the Mesh Shader draws that follow.
    pub fn viewport(&self, viewport: Viewport) {
        self.pass.record_viewport(viewport);
    }

    /// Records `scissor` for the Mesh Shader draws that follow.
    pub fn scissor(&self, scissor: Scissor) {
        self.pass.record_scissor(scissor);
    }

    /// Records `barriers` between the Mesh Shader draws recorded so far and those that follow.
    ///
    /// A barrier recorded here has to leave the Attachments in the layout the Render Pass pinned
    /// them to.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::barrier`] returns.
    pub fn barrier(&self, barriers: &[Barrier]) -> Result<(), BackendError> {
        self.pass.inner.barrier(barriers)
    }

    /// Records one Mesh Shader draw of `workgroups` workgroups per dimension.
    pub fn draw_tasks(&self, workgroups: [u32; 3]) {
        unsafe {
            self.pass.inner.mesh_shaders.cmd_draw_mesh_tasks(
                self.pass.inner.command_buffer,
                workgroups[0],
                workgroups[1],
                workgroups[2],
            )
        }
    }

    /// Records one Mesh Shader draw for each `vk::DrawMeshTasksIndirectCommandEXT`-shaped entry of
    /// `draws`.
    ///
    /// Each entry holds, in order: the workgroup counts of the three dimensions. The number of
    /// draws is the byte size of `draws` over the size of one entry.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `draws` names no live Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `draws` is not a whole number of entries.
    pub fn draw_tasks_indirect(&self, draws: BufferSlice) -> Result<(), BackendError> {
        let buffer = *self
            .pass
            .inner
            .buffers
            .get(draws.buffer)
            .ok_or(BackendError::InvalidBufferHandle(draws.buffer))?;
        let stride = mem::size_of::<vk::DrawMeshTasksIndirectCommandEXT>() as u32;
        assert_eq!(
            draws.size % stride,
            0,
            "one indirect Mesh Shader draw takes {stride} bytes"
        );
        unsafe {
            self.pass.inner.mesh_shaders.cmd_draw_mesh_tasks_indirect(
                self.pass.inner.command_buffer,
                buffer,
                draws.offset as _,
                draws.size / stride,
                stride,
            )
        }
        Ok(())
    }

    /// Records one Mesh Shader draw per entry of `draws`, as many as `count` says.
    ///
    /// `count` holds a `u32` the Gpu writes: how many of the entries of `draws` to run, up to
    /// `max_workgroups`.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `draws` or `count` names no live Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `draws` is not a whole number of entries.
    pub fn draw_tasks_indirect_count(
        &self,
        draws: BufferSlice,
        count: BufferSlice,
        max_workgroups: u32,
    ) -> Result<(), BackendError> {
        let draws_buffer = *self
            .pass
            .inner
            .buffers
            .get(draws.buffer)
            .ok_or(BackendError::InvalidBufferHandle(draws.buffer))?;
        let count_buffer = *self
            .pass
            .inner
            .buffers
            .get(count.buffer)
            .ok_or(BackendError::InvalidBufferHandle(count.buffer))?;
        let stride = mem::size_of::<vk::DrawMeshTasksIndirectCommandEXT>() as u32;
        assert_eq!(
            draws.size % stride,
            0,
            "one indirect Mesh Shader draw takes {stride} bytes"
        );
        unsafe {
            self.pass
                .inner
                .mesh_shaders
                .cmd_draw_mesh_tasks_indirect_count(
                    self.pass.inner.command_buffer,
                    draws_buffer,
                    draws.offset as _,
                    count_buffer,
                    count.offset as _,
                    max_workgroups,
                    stride,
                )
        }
        Ok(())
    }
}

impl GraphicsDevice {
    /// Opens a one-time command buffer for the Main Queue and returns the [`CommandBuffer`] that
    /// records into it.
    ///
    /// Pending texture updates are written to the Resource Table before recording begins.
    ///
    /// The returned context borrows the device and holds read guards over every resource pool, so
    /// resource creation and destruction wait until the recording is submitted or dropped.
    ///
    /// # Errors
    ///
    /// Returns any Vulkan error raised while allocating or beginning the command buffer.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::vulkan::GraphicsDevice;
    ///
    /// fn submit_empty(device: &GraphicsDevice) -> Result<(), backend::BackendError> {
    ///     let sync = device.create_sync()?;
    ///     device.command_buffer()?.submit(&[], &[sync])?;
    ///     Ok(())
    /// }
    /// ```
    pub fn command_buffer(&self) -> Result<CommandBuffer<'_>, BackendError> {
        self.open_command_buffer(Queue::Main)
    }

    /// Opens a one-time command buffer for `queue` and returns the [`CommandBuffer`] that records
    /// into it.
    ///
    /// Work on a Queue other than the Main Queue runs independently of the Main Queue once the Gpu
    /// schedules it, so order it against Main Queue work with the Syncs
    /// [`CommandBuffer::submit`] signals and waits on. A Gpu whose queue family offers fewer queues
    /// than there are roles serves several roles from one queue, and their work runs in submission
    /// order instead.
    ///
    /// # Errors
    ///
    /// Returns any Vulkan error raised while allocating or beginning the command buffer.
    pub fn command_buffer_on(&self, queue: Queue) -> Result<CommandBuffer<'_>, BackendError> {
        self.open_command_buffer(queue)
    }

    fn open_command_buffer(&self, role: Queue) -> Result<CommandBuffer<'_>, BackendError> {
        self.update_texture_descriptors()?;
        let command_buffer = self.allocate_command_buffer()?;
        unsafe {
            self.raw().begin_command_buffer(
                command_buffer,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
        }
        .vk()?;
        Ok(CommandBuffer {
            device: self,
            queue: self.queue(role),
            role,
            command_buffer,
            push_descriptors: self.push_descriptors(),
            mesh_shaders: self.mesh_shaders(),
            buffers: self.buffers.read(),
            buffer_data: self.buffer_data.read(),
            images: self.images.read(),
            graphics_pipelines: self.graphics_pipelines.read(),
            mesh_pipelines: self.mesh_pipelines.read(),
            compute_pipelines: self.compute_pipelines.read(),
            ray_tracing_pipelines: self.ray_tracing_pipelines.read(),
            acceleration_structures: self.acceleration_structures.read(),
            syncs: self.syncs.read(),
        })
    }

    /// The size of a Gpu Buffer in bytes.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `handle` is not live.
    pub fn buffer_size(&self, handle: BufferHandle) -> Result<u32, BackendError> {
        Ok(self
            .buffer_data
            .read()
            .get(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?
            .size)
    }

    /// The size of an Image.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidImageHandle`] when `handle` is not live.
    pub fn image_size(&self, handle: ImageHandle) -> Result<ImageSize, BackendError> {
        Ok(self
            .images
            .read()
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .size)
    }

    /// The texel format of an Image.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidImageHandle`] when `handle` is not live.
    pub fn image_format(&self, handle: ImageHandle) -> Result<Format, BackendError> {
        Ok(self
            .images
            .read()
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .format)
    }

    pub(crate) fn run_once(
        &self,
        record: impl FnOnce(&mut CommandBuffer<'_>),
    ) -> Result<(), BackendError> {
        let sync = self.create_sync()?;
        let result = self
            .command_buffer()
            .and_then(|mut command_buffer| {
                record(&mut command_buffer);
                command_buffer.submit(&[], &[sync])
            })
            .and_then(|submission| match submission.points() {
                [point] => self.wait_sync(*point),
                _ => Ok(()),
            });
        self.destroy_sync(sync);
        result
    }
}
