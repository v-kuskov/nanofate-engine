use std::{fmt, mem, slice};

use arrayvec::ArrayVec;
use ash::vk;
use parking_lot::RwLockReadGuard;

use crate::{
    BackendError,
    temp_list::TempList,
    vulkan::{
        AcquiredImage, BufferDataPool, BufferHandle, BufferPool, BufferSlice, CompiledPipeline,
        ComputePipelineHandle, ComputePipelinePool, GraphicsDevice, GraphicsPipelineHandle,
        GraphicsPipelinePool, ImageHandle, ImagePool, ImageSize, ImageViewDecl, SamplerDecl,
        SubmitHandle, SyncPool,
    },
};

const MAX_WAITS: usize = 8;
const MAX_DESCRIPTORS: usize = 16;
const MAX_ATTACHMENTS: usize = 16;
const RESOURCE_TABLE_SET: u32 = 0;
const PUSH_DESCRIPTOR_SET: u32 = 1;

/// Borrowed command-recording context for one submission to the Gpu Queue.
///
/// A `CommandBuffer` holds a one-time command buffer plus read guards over every resource pool of
/// the [`GraphicsDevice`], so recording never blocks resource creation or destruction for longer than the
/// submission. It is opened by [`GraphicsDevice::command_buffer`] and consumed by [`CommandBuffer::submit`],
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
///     command_buffer.barrier(&[], &[]);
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
    compute_pipelines: RwLockReadGuard<'a, ComputePipelinePool>,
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
    /// An unused binding slot.
    None,
}

#[expect(clippy::too_many_arguments)]
fn image_write<'a>(
    command_buffer: &CommandBuffer<'_>,
    images: &'a TempList<vk::DescriptorImageInfo>,
    binding: usize,
    descriptor_type: vk::DescriptorType,
    layout: vk::ImageLayout,
    view_decl: ImageViewDecl,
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
    samplers: &'a TempList<vk::DescriptorImageInfo>,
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
    buffers: &'a TempList<vk::DescriptorBufferInfo>,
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
            .stage_mask(self.stage)
            .value(self.count))
    }
}

impl<'a> CommandBuffer<'a> {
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
        unsafe { self.device.raw().end_command_buffer(self.command_buffer) }?;
        Ok(unsafe {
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
        }?)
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
        unsafe { self.device.raw().end_command_buffer(self.command_buffer) }?;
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
        }?;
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
        let images = TempList::new();
        let samplers = TempList::new();
        let buffers = TempList::new();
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
                    ImageViewDecl::color(),
                    None,
                    image,
                )?),
                Descriptor::SampledDepthImage(image) => writes.push(image_write(
                    self,
                    &images,
                    binding,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageViewDecl::depth(),
                    None,
                    image,
                )?),
                Descriptor::CombinedColorImageSampler(image, decl) => writes.push(image_write(
                    self,
                    &images,
                    binding,
                    vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageViewDecl::color(),
                    Some(self.device.sampler(&decl)),
                    image,
                )?),
                Descriptor::CombinedDepthImageSampler(image, decl) => writes.push(image_write(
                    self,
                    &images,
                    binding,
                    vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageViewDecl::depth(),
                    Some(self.device.sampler(&decl)),
                    image,
                )?),
                Descriptor::StorageImage(image) => writes.push(image_write(
                    self,
                    &images,
                    binding,
                    vk::DescriptorType::STORAGE_IMAGE,
                    vk::ImageLayout::GENERAL,
                    ImageViewDecl::color(),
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
    /// Workgroup Size. `descriptors` fill the push-descriptor set of the pipeline and
    /// `resource_table` is bound at set 0.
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
        resource_table: vk::DescriptorSet,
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
                &[resource_table],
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

    /// Records a pipeline barrier from image and buffer memory barriers.
    ///
    /// Both slices may be empty, which makes the call record nothing.
    pub fn barrier(
        &self,
        image_barriers: &[vk::ImageMemoryBarrier2],
        buffer_barriers: &[vk::BufferMemoryBarrier2],
    ) {
        let dependency = vk::DependencyInfo::default()
            .image_memory_barriers(image_barriers)
            .buffer_memory_barriers(buffer_barriers);
        unsafe {
            self.device
                .raw()
                .cmd_pipeline_barrier2(self.command_buffer, &dependency)
        }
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
        regions: &[vk::BufferCopy],
    ) -> Result<(), BackendError> {
        let src = *self
            .buffers
            .get(src)
            .ok_or(BackendError::InvalidBufferHandle(src))?;
        let dst = *self
            .buffers
            .get(dst)
            .ok_or(BackendError::InvalidBufferHandle(dst))?;
        unsafe {
            self.device
                .raw()
                .cmd_copy_buffer(self.command_buffer, src, dst, regions)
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
        regions: &[vk::BufferImageCopy],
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
        unsafe {
            self.device.raw().cmd_copy_buffer_to_image(
                self.command_buffer,
                src,
                dst,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                regions,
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
        regions: &[vk::BufferImageCopy],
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
        unsafe {
            self.device.raw().cmd_copy_image_to_buffer(
                self.command_buffer,
                src,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                dst,
                regions,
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
    pub fn image_format(&self, handle: ImageHandle) -> Result<vk::Format, BackendError> {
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
    /// use backend::vulkan::{Attachment, DrawCall, GraphicsDevice, GraphicsPipelineHandle, ImageHandle};
    /// use backend::vk;
    ///
    /// fn draw_frame(
    ///     device: &GraphicsDevice,
    ///     target: ImageHandle,
    ///     pipeline: GraphicsPipelineHandle,
    ///     resource_table: vk::DescriptorSet,
    /// ) -> Result<(), backend::BackendError> {
    ///     let attachment = Attachment::color(target).clear_color([0.0, 0.0, 0.0, 1.0]);
    ///     let render = device.command_buffer()?.render(&[attachment], None)?;
    ///     render.draw(pipeline, resource_table, &[], &[DrawCall::new(3)])?;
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
    aspect: vk::ImageAspectFlags,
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
    fn new(image: ImageHandle, aspect: vk::ImageAspectFlags) -> Self {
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
        Self::new(image, vk::ImageAspectFlags::COLOR)
    }

    /// A depth Attachment over the depth aspect of `image`.
    #[must_use]
    pub fn depth(image: ImageHandle) -> Self {
        Self::new(image, vk::ImageAspectFlags::DEPTH)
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
            self.aspect == vk::ImageAspectFlags::COLOR,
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
            self.aspect == vk::ImageAspectFlags::DEPTH,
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
            .view_or_create(command_buffer.device.raw(), ImageViewDecl::new(self.aspect))?;
        let layout = if self.aspect == vk::ImageAspectFlags::DEPTH {
            vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL
        } else {
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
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
/// use backend::vulkan::DrawCall;
///
/// fn draws() -> [DrawCall; 2] {
///     [
///         DrawCall::new(3),
///         DrawCall::new(3).instances(4).first_vertex(6).first_instance(1),
///     ]
/// }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct DrawCall {
    vertex_count: u32,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
}

impl DrawCall {
    /// A Draw Call of `vertex_count` vertices and one instance, starting at vertex zero.
    #[must_use]
    pub fn new(vertex_count: u32) -> Self {
        Self {
            vertex_count,
            instance_count: 1,
            first_vertex: 0,
            first_instance: 0,
        }
    }

    /// Sets how many instances the Draw Call runs.
    #[must_use]
    pub fn instances(mut self, instance_count: u32) -> Self {
        self.instance_count = instance_count;
        self
    }

    /// Sets the first vertex the Draw Call reads.
    #[must_use]
    pub fn first_vertex(mut self, first_vertex: u32) -> Self {
        self.first_vertex = first_vertex;
        self
    }

    /// Sets the first instance index the Draw Call uses.
    #[must_use]
    pub fn first_instance(mut self, first_instance: u32) -> Self {
        self.first_instance = first_instance;
        self
    }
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
///     Attachment, DrawCall, GraphicsDevice, GraphicsPipelineHandle, ImageHandle, RenderPass,
/// };
/// use backend::vk;
///
/// fn draw_frame(
///     device: &GraphicsDevice,
///     target: ImageHandle,
///     pipeline: GraphicsPipelineHandle,
///     resource_table: vk::DescriptorSet,
/// ) -> Result<(), backend::BackendError> {
///     let attachment = Attachment::color(target).clear_color([0.0, 0.0, 0.0, 1.0]);
///     let render: RenderPass<'_> = device.command_buffer()?.render(&[attachment], None)?;
///     render.draw(pipeline, resource_table, &[], &[DrawCall::new(3)])?;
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
                    width: extent.width,
                    height: extent.height,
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
    /// `descriptors` fill the push-descriptor set of the pipeline and `resource_table` is bound at
    /// set 0.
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
        resource_table: vk::DescriptorSet,
        descriptors: &[Descriptor],
        draws: &[DrawCall],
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
                0,
                &[resource_table],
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
    /// `descriptors` fill the push-descriptor set of the pipeline and `resource_table` is bound at
    /// set 0.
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
    pub fn draw_tasks(
        &self,
        pipeline: GraphicsPipelineHandle,
        resource_table: vk::DescriptorSet,
        descriptors: &[Descriptor],
        count: [u32; 3],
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
                0,
                &[resource_table],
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
    /// `draws` holds `draw_count` [`vk::DrawMeshTasksIndirectCommandEXT`] commands starting at
    /// `draws_offset` bytes. `descriptors` fill the push-descriptor set of the pipeline and
    /// `resource_table` is bound at set 0.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidGraphicsPipelineHandle`] when `pipeline` is not live and
    /// [`BackendError::InvalidBufferHandle`] when `draws` is not live. Returns the descriptor
    /// errors of [`RenderPass::draw`].
    ///
    /// # Panics
    ///
    /// Panics if the range from `draws_offset` covering `draw_count` commands does not fit in the
    /// buffer, or if `descriptors` holds more than sixteen entries.
    pub fn draw_tasks_indirect(
        &self,
        pipeline: GraphicsPipelineHandle,
        resource_table: vk::DescriptorSet,
        descriptors: &[Descriptor],
        draws: BufferHandle,
        draws_offset: u32,
        draw_count: u32,
    ) -> Result<(), BackendError> {
        let pipeline = self
            .inner
            .graphics_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidGraphicsPipelineHandle(pipeline))?;
        let buffer = *self
            .inner
            .buffers
            .get(draws)
            .ok_or(BackendError::InvalidBufferHandle(draws))?;
        let size = self.inner.buffer_size(draws)?;
        let stride = mem::size_of::<vk::DrawMeshTasksIndirectCommandEXT>();
        assert!(
            (draws_offset as usize)
                .checked_add((draw_count as usize).saturating_mul(stride))
                .is_some_and(|end| end <= size as usize),
            "indirect draw range of {draw_count} commands at offset {draws_offset} \
             exceeds buffer size {size}"
        );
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
                0,
                &[resource_table],
                &[],
            );
            self.inner.mesh_shaders.cmd_draw_mesh_tasks_indirect(
                command_buffer,
                buffer,
                draws_offset as _,
                draw_count,
                stride as _,
            );
        }
        Ok(())
    }
}

impl GraphicsDevice {
    /// Opens a one-time command buffer and returns the [`CommandBuffer`] that records into it.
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
        let command_buffer = self.allocate_command_buffer()?;
        unsafe {
            self.raw().begin_command_buffer(
                command_buffer,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
        }?;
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
            compute_pipelines: self.compute_pipelines.read(),
            syncs: self.syncs.read(),
        })
    }
}
