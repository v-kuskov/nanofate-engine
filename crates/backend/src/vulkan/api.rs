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
        CompiledPipeline, ComputePipelineHandle, ComputePipelinePool, GraphicsDevice,
        GraphicsPipelineHandle, GraphicsPipelinePool, ImageHandle, ImagePool, ImageSize,
        MeshPipelineHandle, MeshPipelinePool, PipelineStage, RayTracingPipeline,
        RayTracingPipelineHandle, RayTracingPipelinePool, SamplerDecl, SubmitHandle, SyncPool,
        format::Format,
        image::{ImageArea, ImageAspect},
    },
};

const MAX_WAITS: usize = 8;
const MAX_DESCRIPTORS: usize = 16;
const MAX_ATTACHMENTS: usize = 16;
const RESOURCE_TABLE_SET: u32 = 0;
const PUSH_DESCRIPTOR_SET: u32 = 1;

/// The way a pass uses an image.
///
/// Each variant stands for one pipeline stage, access mask and image layout
/// triple, so declaring a usage also declares the layout the image is left in.
/// A barrier names the usage before and the usage after, and the Vulkan state of
/// the barrier is derived from that pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageAccess {
    /// No access recorded yet; the image is left in `UNDEFINED` and is transitioned away on first use.
    None,
    /// Read as a sampled image by a fragment shader, in `SHADER_READ_ONLY_OPTIMAL`.
    SampledFragmentShaderRead,
    /// Read as a sampled image by a compute shader, in `SHADER_READ_ONLY_OPTIMAL`.
    SampledComputeShaderRead,
    /// Read as a storage image by a compute shader, in `GENERAL`.
    ComputeShaderRead,
    /// Written as a storage image by a compute shader, in `GENERAL`.
    ComputeShaderWrite,
    /// Read as a storage image by a ray tracing shader, in `GENERAL`.
    RayTracingShaderRead,
    /// Written as a storage image by a ray tracing shader, in `GENERAL`.
    RayTracingShaderWrite,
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

/// The way a pass uses a buffer, as tracked by the render graph.
///
/// Each variant stands for one pipeline stage and access mask pair. Unlike
/// [`ImageAccess`] a buffer has no layout, so a usage only decides which stages
/// the buffer is read or written by.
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
    /// Read as a storage buffer by a ray tracing shader.
    RayTracingShaderRead,
    /// Written as a storage buffer by a ray tracing shader.
    RayTracingShaderWrite,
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
            Self::VertexBuffer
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
///
trait Transition<Barrier> {
    /// Returns the barrier moving a resource from `from` to `to`, or `None`
    /// when that pair needs no synchronization.
    ///
    /// Which pairs need no barrier is decided per implementation. Returning
    /// `None` is a promise that the two states are already synchronized, so an
    /// implementation must be conservative when it is unsure.
    fn transit(from: Self, to: Self) -> Option<Barrier>;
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
        BufferAccess::RayTracingShaderRead => (
            vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::SHADER_STORAGE_READ,
        ),
        BufferAccess::RayTracingShaderWrite => (
            vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
            vk::AccessFlags2::SHADER_STORAGE_WRITE,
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

impl<'a> Transition<vk::BufferMemoryBarrier2<'a>> for BufferAccess {
    fn transit(from: Self, to: Self) -> Option<vk::BufferMemoryBarrier2<'a>> {
        match (from, to) {
            (BufferAccess::None, BufferAccess::None) => None,
            (from, to) if from.is_read() && to.is_read() => None,
            _ => {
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
    }
}

impl<'a> Transition<vk::ImageMemoryBarrier2<'a>> for ImageAccess {
    fn transit(from: Self, to: Self) -> Option<vk::ImageMemoryBarrier2<'a>> {
        match (from, to) {
            (ImageAccess::None, ImageAccess::None)
            | (ImageAccess::SampledFragmentShaderRead, ImageAccess::SampledFragmentShaderRead)
            | (ImageAccess::SampledComputeShaderRead, ImageAccess::SampledComputeShaderRead)
            | (ImageAccess::ComputeShaderRead, ImageAccess::ComputeShaderRead)
            | (ImageAccess::RayTracingShaderRead, ImageAccess::RayTracingShaderRead)
            | (ImageAccess::DepthAttachmentRead, ImageAccess::DepthAttachmentRead)
            | (ImageAccess::TransferRead, ImageAccess::TransferRead)
            | (ImageAccess::Present, ImageAccess::Present) => None,
            _ => {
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
    }
}

/// One image barrier: the image area, and the usage before and after.
///
/// Build it with [`ImageBarrier::new`] and narrow the area with [`ImageBarrier::area`].
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::{ImageAccess, ImageArea, ImageAspect, ImageBarrier, ImageHandle};
///
/// fn barrier(image: ImageHandle) -> ImageBarrier {
///     ImageBarrier::new(
///         image,
///         ImageAspect::Color,
///         ImageAccess::TransferWrite,
///         ImageAccess::SampledFragmentShaderRead,
///     )
///     .area(ImageArea::whole(ImageAspect::Color).base_mip_level(1))
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ImageBarrier {
    /// The Image the barrier applies to.
    pub handle: ImageHandle,
    /// The part of the Image the barrier applies to.
    pub area: ImageArea,
    /// The usage the Image is in before the barrier.
    pub from: ImageAccess,
    /// The usage the Image is left in after the barrier.
    pub to: ImageAccess,
}

impl ImageBarrier {
    /// A barrier over the whole `aspect` of `handle`, moving it from `from` to `to`.
    #[must_use]
    pub fn new(
        handle: ImageHandle,
        aspect: ImageAspect,
        from: ImageAccess,
        to: ImageAccess,
    ) -> Self {
        Self {
            handle,
            area: ImageArea::whole(aspect),
            from,
            to,
        }
    }

    /// Narrows the barrier to `area`.
    #[must_use]
    pub fn area(mut self, area: ImageArea) -> Self {
        self.area = area;
        self
    }
}

/// One buffer barrier: the buffer region, and the usage before and after.
///
/// Build it with [`BufferBarrier::new`].
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::{BufferAccess, BufferBarrier, BufferHandle, BufferSlice};
///
/// fn barrier(handle: BufferHandle) -> BufferBarrier {
///     let slice = BufferSlice {
///         buffer: handle,
///         offset: 0,
///         size: 256,
///     };
///     BufferBarrier::new(slice, BufferAccess::ComputeStorageWrite, BufferAccess::GraphicsStorageRead)
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct BufferBarrier {
    /// The buffer region the barrier applies to.
    pub slice: BufferSlice,
    /// The usage the region is in before the barrier.
    pub from: BufferAccess,
    /// The usage the region is left in after the barrier.
    pub to: BufferAccess,
}

impl BufferBarrier {
    /// A barrier over `slice`, moving it from `from` to `to`.
    #[must_use]
    pub fn new(slice: BufferSlice, from: BufferAccess, to: BufferAccess) -> Self {
        Self { slice, from, to }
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

/// Borrowed command-recording context for one submission to the Gpu Queue.
///
/// A `CommandBuffer` holds a one-time command buffer plus read guards over every resource pool of
/// the [`GraphicsDevice`], so creating or destroying a resource while it is open blocks the caller
/// forever. Open it after the last creation and before the next destruction. It is opened by
/// [`GraphicsDevice::command_buffer`] and consumed by [`CommandBuffer::submit`],
/// [`CommandBuffer::present`] or [`CommandBuffer::render`], so a recording session ends exactly
/// once.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::GraphicsDevice;
///
/// fn record(device: &GraphicsDevice) -> Result<(), backend::BackendError> {
///     let command_buffer = device.command_buffer()?;
///     command_buffer.barrier(&[], &[])?;
///     command_buffer.submit(&[], &[])?;
///     Ok(())
/// }
/// ```
pub struct CommandBuffer<'a> {
    device: &'a GraphicsDevice,
    queue: vk::Queue,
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
            .field("queue", &self.queue)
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
                *command_buffer
                    .syncs
                    .get(self.handle())
                    .ok_or(BackendError::InvalidSyncHandle(self.handle()))?,
            )
            .stage_mask(self.stage.to_vk())
            .value(self.count))
    }
}

impl<'a> CommandBuffer<'a> {
    pub(crate) fn raw(&self) -> vk::CommandBuffer {
        self.command_buffer
    }

    /// Ends the recording, submits it to the Gpu Queue and consumes the [`CommandBuffer`].
    ///
    /// The recorded Command Buffer runs once every sync in `wait` is signalled and signals every
    /// sync in `signal` when it completes. No extra Sync is submitted with it: completion is
    /// observed through the Syncs in `signal` alone.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidSyncHandle`] when a sync in `wait` or `signal` is not live.
    /// Returns any Vulkan error raised while ending or submitting the command buffer.
    ///
    /// # Panics
    ///
    /// Panics if `wait` or `signal` holds more than eight syncs.
    pub fn submit(
        self,
        wait: &[SubmitHandle],
        signal: &[SubmitHandle],
    ) -> Result<(), BackendError> {
        assert!(
            wait.len() <= MAX_WAITS,
            "at most {MAX_WAITS} wait syncs per submit"
        );
        assert!(
            signal.len() <= MAX_WAITS,
            "at most {MAX_WAITS} signal syncs per submit"
        );
        let signal_infos = signal
            .iter()
            .map(|sync| sync.build(&self))
            .collect::<Result<ArrayVec<_, MAX_WAITS>, BackendError>>()?;
        let wait_infos = wait
            .iter()
            .map(|sync| sync.build(&self))
            .collect::<Result<ArrayVec<_, MAX_WAITS>, BackendError>>()?;
        unsafe { self.device.raw().end_command_buffer(self.command_buffer) }.vk()?;
        unsafe {
            self.device.raw().queue_submit2(
                self.queue,
                &[vk::SubmitInfo2::default()
                    .signal_semaphore_infos(&signal_infos)
                    .wait_semaphore_infos(&wait_infos)
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(self.command_buffer)
                    ])],
                vk::Fence::null(),
            )
        }
        .vk()
    }

    /// Ends the recording, submits it and hands the Acquired Image to the Swapchain.
    ///
    /// The recorded work waits on every sync in `wait` and on the Acquired Image's acquire
    /// semaphore at the transfer stage, then signals its finished semaphore. The returned image
    /// still has to be presented through [`AcquiredImage::present`].
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidSyncHandle`] when a sync in `wait` is not live. Returns any
    /// Vulkan error raised while ending or submitting the command buffer.
    ///
    /// # Panics
    ///
    /// Panics if `wait` holds more than eight syncs.
    pub fn present<'b>(
        self,
        acquired: AcquiredImage<'b>,
        wait: &[SubmitHandle],
    ) -> Result<AcquiredImage<'b>, BackendError> {
        assert!(
            wait.len() <= MAX_WAITS,
            "at most {MAX_WAITS} wait syncs per present"
        );
        let mut wait_infos = wait
            .iter()
            .map(|sync| sync.build(&self))
            .collect::<Result<ArrayVec<_, { MAX_WAITS + 1 }>, BackendError>>()?;
        wait_infos.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(acquired.acquire)
                .stage_mask(vk::PipelineStageFlags2::TRANSFER),
        );
        let signal_infos = [vk::SemaphoreSubmitInfo::default()
            .semaphore(acquired.finished)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
        unsafe { self.device.raw().end_command_buffer(self.command_buffer) }.vk()?;
        unsafe {
            self.device.raw().queue_submit2(
                self.queue,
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
        Ok(acquired)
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

    /// Records one Dispatch of a Compute Pipeline.
    ///
    /// `size` is the invocation grid; it is rounded up to whole workgroups using the pipeline's
    /// Workgroup Size. `descriptors` fill the push-descriptor set of the pipeline and the
    /// Resource Table is bound at set 0.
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
    pub fn dispatch(
        &self,
        pipeline: ComputePipelineHandle,
        descriptors: &[Descriptor],
        size: [usize; 3],
    ) -> Result<(), BackendError> {
        let pipeline = self
            .compute_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidComputePipelineHandle(pipeline))?;
        self.bind_descriptors(pipeline, vk::PipelineBindPoint::COMPUTE, descriptors)?;
        unsafe {
            self.device.raw().cmd_bind_pipeline(
                self.command_buffer,
                vk::PipelineBindPoint::COMPUTE,
                pipeline.pipeline,
            );
            self.device.raw().cmd_bind_descriptor_sets(
                self.command_buffer,
                vk::PipelineBindPoint::COMPUTE,
                pipeline.layout,
                RESOURCE_TABLE_SET,
                &[self.device.bindless_descriptor_set],
                &[],
            );
            self.device.raw().cmd_dispatch(
                self.command_buffer,
                (size[0] as u32).div_ceil(pipeline.workgroup_size()[0]),
                (size[1] as u32).div_ceil(pipeline.workgroup_size()[1]),
                (size[2] as u32).div_ceil(pipeline.workgroup_size()[2]),
            );
        }
        Ok(())
    }

    /// Records one trace of rays through a Ray Tracing Pipeline.
    ///
    /// `raygen` names the ray generation Shader Group the trace starts from, by its
    /// [`shader_binding_table_index`](crate::vulkan::RayTracingPipelineDecl::shader_binding_table_index).
    /// `size` is the grid of rays the ray generation shader runs for, one invocation per cell.
    /// `descriptors` fill the push-descriptor set of the pipeline and the Resource Table is bound
    /// at set 0.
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
    /// Panics if `descriptors` holds more than sixteen entries, when `raygen` names no group of the
    /// pipeline, when a dimension of `size` is over
    /// [`GraphicsLimits::max_compute_grid`](crate::vulkan::GraphicsLimits::max_compute_grid), and
    /// when `size` starts more rays than
    /// [`GraphicsLimits::max_ray_count`](crate::vulkan::GraphicsLimits::max_ray_count) allows.
    pub fn trace_rays(
        &self,
        pipeline: RayTracingPipelineHandle,
        raygen: u32,
        descriptors: &[Descriptor],
        size: [u32; 3],
    ) -> Result<(), BackendError> {
        let pipeline = self
            .ray_tracing_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidRayTracingPipelineHandle(pipeline))?;
        let limits = self.device.limits();
        for (size, limit) in size.iter().zip(limits.max_compute_grid) {
            assert!(
                *size <= limit,
                "one Trace starts at most {limit} rays per dimension"
            );
        }
        let rays = u64::from(size[0]) * u64::from(size[1]) * u64::from(size[2]);
        let limit = u64::from(limits.max_ray_count);
        assert!(rays <= limit, "one Trace starts at most {limit} rays");
        let table = &pipeline.shader_binding_table;
        let raygen = table.raygen_region(raygen);
        self.bind_ray_tracing(pipeline, descriptors)?;
        unsafe {
            self.device.ray_tracing_pipeline.cmd_trace_rays(
                self.command_buffer,
                &raygen,
                &table.miss,
                &table.hit,
                &table.callable,
                size[0],
                size[1],
                size[2],
            );
        }
        Ok(())
    }

    /// Records one trace of rays whose grid the Gpu reads from a Buffer.
    ///
    /// `raygen` names the ray generation Shader Group the trace starts from, by its
    /// [`shader_binding_table_index`](crate::vulkan::RayTracingPipelineDecl::shader_binding_table_index).
    /// `arguments` holds three `u32` values, in order: width, height, depth. It needs
    /// [`BufferDecl::indirect`](crate::vulkan::BufferDecl::indirect) and
    /// [`BufferDecl::address`](crate::vulkan::BufferDecl::address), and the host writes it before
    /// the command runs. `descriptors` fill the push-descriptor set of the pipeline and the
    /// Resource Table is bound at set 0.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidRayTracingPipelineHandle`] when `pipeline` is not live,
    /// [`BackendError::InvalidAccelerationStructureHandle`] when a descriptor names an Acceleration
    /// Structure that is not live, [`BackendError::InvalidImageHandle`] or
    /// [`BackendError::InvalidBufferHandle`] when a descriptor names a resource that is not live,
    /// and [`BackendError::InvalidBufferHandle`] when `arguments` names no live Buffer.
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries, when `raygen` names no group of the
    /// pipeline, and when `arguments` names a Buffer without a Device Address. A grid the Gpu reads
    /// cannot be checked against
    /// [`GraphicsLimits::max_ray_count`](crate::vulkan::GraphicsLimits::max_ray_count).
    pub fn trace_rays_indirect(
        &self,
        pipeline: RayTracingPipelineHandle,
        raygen: u32,
        descriptors: &[Descriptor],
        arguments: BufferSlice,
    ) -> Result<(), BackendError> {
        let pipeline = self
            .ray_tracing_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidRayTracingPipelineHandle(pipeline))?;
        let address = self
            .buffer_data
            .get(arguments.buffer)
            .ok_or(BackendError::InvalidBufferHandle(arguments.buffer))?
            .address
            .expect("trace arguments require BufferDecl::address")
            .as_u64()
            + u64::from(arguments.offset);
        let table = &pipeline.shader_binding_table;
        let raygen = table.raygen_region(raygen);
        self.bind_ray_tracing(pipeline, descriptors)?;
        unsafe {
            self.device.ray_tracing_pipeline.cmd_trace_rays_indirect(
                self.command_buffer,
                &raygen,
                &table.miss,
                &table.hit,
                &table.callable,
                address,
            );
        }
        Ok(())
    }

    fn bind_ray_tracing(
        &self,
        pipeline: &RayTracingPipeline,
        descriptors: &[Descriptor],
    ) -> Result<(), BackendError> {
        self.bind_descriptors(
            pipeline,
            vk::PipelineBindPoint::RAY_TRACING_KHR,
            descriptors,
        )?;
        unsafe {
            self.device.raw().cmd_bind_pipeline(
                self.command_buffer,
                vk::PipelineBindPoint::RAY_TRACING_KHR,
                pipeline.pipeline,
            );
            self.device.raw().cmd_bind_descriptor_sets(
                self.command_buffer,
                vk::PipelineBindPoint::RAY_TRACING_KHR,
                pipeline.layout,
                RESOURCE_TABLE_SET,
                &[self.device.bindless_descriptor_set],
                &[],
            );
        }
        Ok(())
    }

    /// Records one build of every Acceleration Structure in `builds`.
    ///
    /// A build reads the geometry its entry's declaration names and writes the structure. The
    /// scratch is the caller's: size each structure's with
    /// [`GraphicsDevice::acceleration_structure_scratch_size`], declare the Buffers with
    /// [`BufferDecl::storage`](crate::vulkan::BufferDecl::storage) and
    /// [`BufferDecl::address`](crate::vulkan::BufferDecl::address), and keep them alive until the
    /// Gpu has run the builds. Slices of one scratch Buffer serve a whole batch, so a caller suballocates them at
    /// [`GraphicsLimits::scratch_alignment`](crate::vulkan::GraphicsLimits::scratch_alignment)
    /// and passes one entry per structure.
    ///
    /// The Gpu runs the builds of one batch in any order, so a top-level structure cannot read a
    /// bottom-level structure that the same batch builds; record those in two calls.
    ///
    /// Barrier each structure's storage with
    /// [`GraphicsDevice::acceleration_structure_storage`] from
    /// [`BufferAccess::AccelerationStructureRead`] to [`BufferAccess::AccelerationStructureWrite`]
    /// before the build, and back afterwards.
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
    ///     BufferAccess, BufferBarrier, BufferSlice, CommandBuffer, GraphicsDevice,
    /// };
    ///
    /// fn build(
    ///     device: &GraphicsDevice,
    ///     command_buffer: &CommandBuffer,
    ///     scene: AccelerationStructureHandle,
    ///     scratch: BufferSlice,
    ///     decl: AccelerationStructureDecl,
    /// ) -> Result<(), backend::BackendError> {
    ///     let storage = device.acceleration_structure_storage(scene)?;
    ///     let written = BufferAccess::AccelerationStructureWrite;
    ///     let read = BufferAccess::AccelerationStructureRead;
    ///     command_buffer.barrier(&[], &[BufferBarrier::new(storage, read, written)])?;
    ///     command_buffer
    ///         .build_acceleration_structures(&[AccelerationStructureBuild::new(scene, scratch, decl)])?;
    ///     command_buffer.barrier(&[], &[BufferBarrier::new(storage, written, read)])?;
    ///     Ok(())
    /// }
    /// ```
    pub fn build_acceleration_structures<'b>(
        &self,
        builds: &[AccelerationStructureBuild<'b>],
    ) -> Result<(), BackendError> {
        if builds.is_empty() {
            return Ok(());
        }
        let alignment = u64::from(self.device.limits().scratch_alignment);
        let mut entries = Vec::with_capacity(builds.len());
        for build in builds {
            let structure = self.acceleration_structures.get(build.structure).ok_or(
                BackendError::InvalidAccelerationStructureHandle(build.structure),
            )?;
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
            entries.push((structure, address, build.decl, build.mode));
        }
        let geometries = entries
            .iter()
            .map(|(_, _, decl, _)| decl.geometry().infos(&self.buffer_data))
            .collect::<Result<Vec<_>, _>>()?;
        let ranges = entries
            .iter()
            .map(|(_, _, decl, _)| decl.geometry().ranges())
            .collect::<Vec<_>>();
        let infos = entries
            .iter()
            .zip(&geometries)
            .map(|((structure, address, decl, mode), geometry)| {
                vk::AccelerationStructureBuildGeometryInfoKHR::default()
                    .ty(decl.geometry().ty())
                    .mode(mode.to_vk())
                    .flags(decl.flags().to_vk())
                    .dst_acceleration_structure(structure.structure)
                    .geometries(geometry)
                    .scratch_data(vk::DeviceOrHostAddressKHR {
                        device_address: *address,
                    })
            })
            .collect::<Vec<_>>();
        let ranges = ranges.iter().map(Vec::as_slice).collect::<Vec<_>>();
        unsafe {
            self.device
                .acceleration_structure
                .cmd_build_acceleration_structures(self.command_buffer, &infos, &ranges)
        }
        Ok(())
    }

    /// Records a pipeline barrier from image and buffer barriers.
    ///
    /// Pairs that need no synchronization are dropped, so both slices may be empty.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidImageHandle`] when a barrier names an Image that is not live,
    /// and [`BackendError::InvalidBufferHandle`] when it names a buffer that is not live.
    pub fn barrier(
        &self,
        image_barriers: &[ImageBarrier],
        buffer_barriers: &[BufferBarrier],
    ) -> Result<(), BackendError> {
        let image_barriers = image_barriers
            .iter()
            .filter_map(|barrier| {
                ImageAccess::transit(barrier.from, barrier.to).map(|result| (barrier, result))
            })
            .map(|(barrier, vulkan_barrier)| {
                let image = self
                    .images
                    .get(barrier.handle)
                    .ok_or(BackendError::InvalidImageHandle(barrier.handle))?;
                Ok(vulkan_barrier
                    .image(image.image)
                    .subresource_range(barrier.area.to_vk(image)))
            })
            .collect::<Result<Vec<_>, BackendError>>()?;
        let buffer_barriers = buffer_barriers
            .iter()
            .filter_map(|barrier| {
                BufferAccess::transit(barrier.from, barrier.to)
                    .map(|result| (barrier.slice, result))
            })
            .map(|(slice, vulkan_barrier)| {
                let buffer = self
                    .buffers
                    .get(slice.buffer)
                    .ok_or(BackendError::InvalidBufferHandle(slice.buffer))?;
                Ok(vulkan_barrier
                    .buffer(*buffer)
                    .offset(slice.offset as _)
                    .size(slice.size as _))
            })
            .collect::<Result<Vec<_>, BackendError>>()?;
        unsafe {
            self.device.raw().cmd_pipeline_barrier2(
                self.command_buffer,
                &vk::DependencyInfo::default()
                    .image_memory_barriers(&image_barriers)
                    .buffer_memory_barriers(&buffer_barriers),
            )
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
        let regions = regions
            .iter()
            .map(|region| vk::BufferCopy {
                src_offset: region.src_offset,
                dst_offset: region.dst_offset,
                size: region.size,
            })
            .collect::<Vec<_>>();
        unsafe {
            self.device
                .raw()
                .cmd_copy_buffer(self.command_buffer, src, dst, &regions)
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
        let regions = regions
            .iter()
            .map(|region| region.to_vk())
            .collect::<Vec<_>>();
        unsafe {
            self.device.raw().cmd_copy_buffer_to_image(
                self.command_buffer,
                src,
                dst,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &regions,
            )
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
        let regions = regions
            .iter()
            .map(|region| region.to_vk())
            .collect::<Vec<_>>();
        unsafe {
            self.device.raw().cmd_copy_image_to_buffer(
                self.command_buffer,
                src,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                dst,
                &regions,
            )
        }
        Ok(())
    }

    /// The size of a Gpu Buffer in bytes.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `handle` is not live.
    pub fn buffer_size(&self, handle: BufferHandle) -> Result<u32, BackendError> {
        Ok(self
            .buffer_data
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
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .format)
    }

    /// Begins a Render Pass over the given Attachments and consumes the [`CommandBuffer`].
    ///
    /// The render area is the extent of the first color attachment, or of the depth attachment
    /// when there are no color attachments.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidImageHandle`] when an attachment image is not live, and any
    /// Vulkan error raised while creating an image view.
    ///
    /// # Panics
    ///
    /// Panics if `color` and `depth` are both empty, or if `color` holds more than sixteen
    /// attachments.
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
    ///     let render = device.command_buffer()?.render(&[attachment], None)?;
    ///     let triangle = Draw {
    ///         vertex_count: 3,
    ///         instance_count: 1,
    ///         first_vertex: 0,
    ///         first_instance: 0,
    ///     };
    ///     render.draw(pipeline, &[], &[triangle])?;
    ///     render.end().submit(&[], &[])?;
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

/// Recording context for the inside of one Render Pass.
///
/// A `RenderPass` owns the [`CommandBuffer`] it was created from, so nothing else can be recorded
/// while the Render Pass is open. Call [`RenderPass::end`] to get the [`CommandBuffer`] back.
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
///     let render: RenderPass<'_> = device.command_buffer()?.render(&[attachment], None)?;
///     let triangle = Draw {
///         vertex_count: 3,
///         instance_count: 1,
///         first_vertex: 0,
///         first_instance: 0,
///     };
///     render.draw(pipeline, &[], &[triangle])?;
///     render.end().submit(&[], &[])?;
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
        let extent = inner.image_size(reference.image())?.extent();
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
        Ok(RenderPass { inner })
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

    /// Records one Draw Call per entry of `draws` with the given Graphics Pipeline.
    ///
    /// `descriptors` fill the push-descriptor set of the pipeline and the Resource Table is bound
    /// at set 0.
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
    pub fn draw(
        &self,
        pipeline: GraphicsPipelineHandle,
        descriptors: &[Descriptor],
        draws: &[Draw],
    ) -> Result<(), BackendError> {
        let pipeline = self
            .inner
            .graphics_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidGraphicsPipelineHandle(pipeline))?;
        self.inner
            .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors)?;
        let device = self.inner.device.raw();
        let command_buffer = self.inner.command_buffer;
        unsafe {
            device.cmd_bind_pipeline(
                command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                pipeline.pipeline,
            );
            device.cmd_bind_descriptor_sets(
                command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                pipeline.layout,
                RESOURCE_TABLE_SET,
                &[self.inner.device.bindless_descriptor_set],
                &[],
            );
            draws.iter().for_each(|draw| {
                self.inner.device.raw().cmd_draw(
                    self.inner.command_buffer,
                    draw.vertex_count,
                    draw.instance_count,
                    draw.first_vertex,
                    draw.first_instance,
                );
            });
        }
        Ok(())
    }

    /// Records a Mesh Shader draw of `count` workgroups per dimension.
    ///
    /// `descriptors` fill the push-descriptor set of the pipeline and the Resource Table is bound
    /// at set 0.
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
    pub fn draw_tasks(
        &self,
        pipeline: MeshPipelineHandle,
        descriptors: &[Descriptor],
        count: [u32; 3],
    ) -> Result<(), BackendError> {
        let pipeline = self
            .inner
            .mesh_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidMeshPipelineHandle(pipeline))?;
        self.inner
            .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors)?;
        let device = self.inner.device.raw();
        let command_buffer = self.inner.command_buffer;
        unsafe {
            device.cmd_bind_pipeline(
                command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                pipeline.pipeline,
            );
            device.cmd_bind_descriptor_sets(
                command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                pipeline.layout,
                RESOURCE_TABLE_SET,
                &[self.inner.device.bindless_descriptor_set],
                &[],
            );
            self.inner.mesh_shaders.cmd_draw_mesh_tasks(
                command_buffer,
                count[0],
                count[1],
                count[2],
            );
        }
        Ok(())
    }

    /// Records indirect Mesh Shader draws read from a Gpu Buffer.
    ///
    /// `draws` holds `draw_count` mesh task draw commands starting at `draws_offset` bytes.
    /// `descriptors` fill the push-descriptor set of the pipeline and the Resource Table is bound
    /// at set 0.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidMeshPipelineHandle`] when `pipeline` is not live and
    /// [`BackendError::InvalidBufferHandle`] when `draws` is not live. Returns the descriptor
    /// errors of [`RenderPass::draw`].
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries.
    pub fn draw_tasks_indirect(
        &self,
        pipeline: MeshPipelineHandle,
        descriptors: &[Descriptor],
        draws: BufferHandle,
        draws_offset: u32,
        draw_count: u32,
    ) -> Result<(), BackendError> {
        let pipeline = self
            .inner
            .mesh_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidMeshPipelineHandle(pipeline))?;
        let buffer = *self
            .inner
            .buffers
            .get(draws)
            .ok_or(BackendError::InvalidBufferHandle(draws))?;
        self.inner
            .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors)?;
        let device = self.inner.device.raw();
        let command_buffer = self.inner.command_buffer;
        unsafe {
            device.cmd_bind_pipeline(
                command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                pipeline.pipeline,
            );
            device.cmd_bind_descriptor_sets(
                command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                pipeline.layout,
                RESOURCE_TABLE_SET,
                &[self.inner.device.bindless_descriptor_set],
                &[],
            );
            self.inner.mesh_shaders.cmd_draw_mesh_tasks_indirect(
                command_buffer,
                buffer,
                draws_offset as _,
                draw_count,
                mem::size_of::<vk::DrawMeshTasksIndirectCommandEXT>() as _,
            );
        }
        Ok(())
    }
}

impl GraphicsDevice {
    /// Opens a one-time command buffer and returns the [`CommandBuffer`] that records into it.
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
    ///     device.command_buffer()?.submit(&[], &[])?;
    ///     Ok(())
    /// }
    /// ```
    pub fn command_buffer<'a>(&'a self) -> Result<CommandBuffer<'a>, BackendError> {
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
            queue: self.main_queue().queue,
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

    pub(crate) fn run_once(
        &self,
        record: impl FnOnce(&CommandBuffer<'_>),
    ) -> Result<(), BackendError> {
        let sync = self.create_sync()?;
        let submit = SubmitHandle::new(sync, PipelineStage::AllCommands).bump();
        let result = self
            .command_buffer()
            .and_then(|command_buffer| {
                record(&command_buffer);
                command_buffer.submit(&[], &[submit])
            })
            .and_then(|()| self.wait_sync(submit));
        self.destroy_sync(sync);
        result
    }
}
