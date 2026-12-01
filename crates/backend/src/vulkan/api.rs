use std::{fmt, mem, slice};

use arrayvec::ArrayVec;
use ash::vk;
use parking_lot::RwLockReadGuard;

use crate::{
    BackendError,
    temp_list::TempList,
    vulkan::{
        AcquiredImage, BufferDataPool, BufferHandle, BufferPool, BufferSlice, CompiledPipeline,
        ComputePipelineHandle, ComputePipelinePool, Device, GraphicsPipelineHandle,
        GraphicsPipelinePool, ImageHandle, ImagePool, ImageSize, ImageViewDecl, SamplerDecl, Sync,
        SyncPool,
    },
};

const MAX_WAITS: usize = 8;
const MAX_DESCRIPTORS: usize = 16;
const MAX_ATTACHMENTS: usize = 16;
const RESOURCE_TABLE_SET: u32 = 0;
const PUSH_DESCRIPTOR_SET: u32 = 1;

pub struct Api<'a> {
    device: &'a Device,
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

impl fmt::Debug for Api<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Api")
            .field("queue", &self.queue)
            .field("command_buffer", &self.command_buffer)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Descriptor {
    Sampler(SamplerDecl),
    SampledColorImage(ImageHandle),
    SampledDepthImage(ImageHandle),
    CombinedColorImageSampler(ImageHandle, SamplerDecl),
    CombinedDepthImageSampler(ImageHandle, SamplerDecl),
    StorageImage(ImageHandle),
    UniformBuffer(BufferSlice),
    StorageBuffer(BufferSlice),
    None,
}

#[expect(clippy::too_many_arguments)]
fn image_write<'a>(
    api: &Api<'_>,
    images: &'a TempList<vk::DescriptorImageInfo>,
    binding: usize,
    descriptor_type: vk::DescriptorType,
    layout: vk::ImageLayout,
    view_decl: ImageViewDecl,
    sampler: Option<vk::Sampler>,
    image: ImageHandle,
) -> Result<vk::WriteDescriptorSet<'a>, BackendError> {
    let view = api
        .images
        .get(image)
        .ok_or(BackendError::InvalidImageHandle(image))?
        .view_or_create(api.device.device(), view_decl)?;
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
    api: &Api<'_>,
    buffers: &'a TempList<vk::DescriptorBufferInfo>,
    binding: usize,
    descriptor_type: vk::DescriptorType,
    buffer: BufferSlice,
) -> Result<vk::WriteDescriptorSet<'a>, BackendError> {
    let handle = *api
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

impl Sync {
    fn build<'a>(&self, api: &'a Api<'_>) -> Result<vk::SemaphoreSubmitInfo<'a>, BackendError> {
        Ok(vk::SemaphoreSubmitInfo::default()
            .semaphore(
                *api.syncs
                    .get(self.handle())
                    .ok_or(BackendError::InvalidSyncHandle(self.handle()))?,
            )
            .stage_mask(self.stage)
            .value(self.count))
    }
}

impl<'a> Api<'a> {
    pub fn submit(self, wait: &[Sync], signal: &[Sync]) -> Result<(), BackendError> {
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
        unsafe { self.device.device().end_command_buffer(self.command_buffer) }?;
        Ok(unsafe {
            self.device.device().queue_submit2(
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

    pub fn present<'b>(
        self,
        backbuffer: AcquiredImage<'b>,
        wait: &[Sync],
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
                .semaphore(backbuffer.acquire)
                .stage_mask(vk::PipelineStageFlags2::TRANSFER),
        );
        let signal_infos = [vk::SemaphoreSubmitInfo::default()
            .semaphore(backbuffer.finished)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
        unsafe { self.device.device().end_command_buffer(self.command_buffer) }?;
        unsafe {
            self.device.device().queue_submit2(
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
        Ok(backbuffer)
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
            self.device.device().cmd_bind_pipeline(
                self.command_buffer,
                vk::PipelineBindPoint::COMPUTE,
                pipeline.pipeline,
            );
            self.device.device().cmd_bind_descriptor_sets(
                self.command_buffer,
                vk::PipelineBindPoint::COMPUTE,
                pipeline.layout,
                RESOURCE_TABLE_SET,
                &[resource_table],
                &[],
            );
            self.device.device().cmd_dispatch(
                self.command_buffer,
                (size[0] as u32).div_ceil(pipeline.group_size()[0]),
                (size[1] as u32).div_ceil(pipeline.group_size()[1]),
                (size[2] as u32).div_ceil(pipeline.group_size()[2]),
            );
        }
        Ok(())
    }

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
                .device()
                .cmd_pipeline_barrier2(self.command_buffer, &dependency)
        }
    }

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
                .device()
                .cmd_copy_buffer(self.command_buffer, src, dst, regions)
        }
        Ok(())
    }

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
            self.device.device().cmd_copy_buffer_to_image(
                self.command_buffer,
                src,
                dst,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                regions,
            )
        }
        Ok(())
    }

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
            self.device.device().cmd_copy_image_to_buffer(
                self.command_buffer,
                src,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                dst,
                regions,
            )
        }
        Ok(())
    }

    pub fn buffer_size(&self, handle: BufferHandle) -> Result<u32, BackendError> {
        Ok(self
            .buffer_data
            .get(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?
            .size)
    }

    pub fn image_size(&self, handle: ImageHandle) -> Result<ImageSize, BackendError> {
        Ok(self
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .size)
    }

    pub fn image_format(&self, handle: ImageHandle) -> Result<vk::Format, BackendError> {
        Ok(self
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .format)
    }

    pub fn render(
        self,
        color: &[Attachment],
        depth: Option<Attachment>,
    ) -> Result<RenderApi<'a>, BackendError> {
        RenderApi::new(self, color, depth)
    }
}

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

    #[must_use]
    pub fn color(image: ImageHandle) -> Self {
        Self::new(image, vk::ImageAspectFlags::COLOR)
    }

    #[must_use]
    pub fn depth(image: ImageHandle) -> Self {
        Self::new(image, vk::ImageAspectFlags::DEPTH)
    }

    #[must_use]
    pub fn load(mut self) -> Self {
        self.load = vk::AttachmentLoadOp::LOAD;
        self.clear = vk::ClearValue::default();
        self
    }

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

    #[must_use]
    pub fn discard(mut self) -> Self {
        self.store = vk::AttachmentStoreOp::DONT_CARE;
        self
    }

    fn image(&self) -> ImageHandle {
        self.image
    }

    fn build<'a>(self, api: &Api<'a>) -> Result<vk::RenderingAttachmentInfo<'a>, BackendError> {
        let view = api
            .images
            .get(self.image)
            .ok_or(BackendError::InvalidImageHandle(self.image))?
            .view_or_create(api.device.device(), ImageViewDecl::new(self.aspect))?;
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

#[derive(Debug, Clone, Copy)]
pub struct Draw {
    vertex_count: u32,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
}

impl Draw {
    #[must_use]
    pub fn new(vertex_count: u32) -> Self {
        Self {
            vertex_count,
            instance_count: 1,
            first_vertex: 0,
            first_instance: 0,
        }
    }

    #[must_use]
    pub fn instances(mut self, instance_count: u32) -> Self {
        self.instance_count = instance_count;
        self
    }

    #[must_use]
    pub fn first_vertex(mut self, first_vertex: u32) -> Self {
        self.first_vertex = first_vertex;
        self
    }

    #[must_use]
    pub fn first_instance(mut self, first_instance: u32) -> Self {
        self.first_instance = first_instance;
        self
    }
}

pub struct RenderApi<'a> {
    api: Api<'a>,
}

impl fmt::Debug for RenderApi<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RenderApi")
            .field("api", &self.api)
            .finish_non_exhaustive()
    }
}

impl<'a> RenderApi<'a> {
    fn new(
        api: Api<'a>,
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
            color_infos.push(attachment.build(&api)?);
        }
        let depth_info = depth.map(|attachment| attachment.build(&api)).transpose()?;
        let reference = color
            .first()
            .or(depth.as_ref())
            .expect("render requires at least one attachment");
        let extent = api.image_size(reference.image())?.extent();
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
            api.device
                .device()
                .cmd_begin_rendering(api.command_buffer, &rendering_info)
        }
        Ok(RenderApi { api })
    }

    pub fn end(self) -> Api<'a> {
        unsafe {
            self.api
                .device
                .device()
                .cmd_end_rendering(self.api.command_buffer)
        }
        self.api
    }

    pub fn draw(
        &self,
        pipeline: GraphicsPipelineHandle,
        resource_table: vk::DescriptorSet,
        descriptors: &[Descriptor],
        draws: &[Draw],
    ) -> Result<(), BackendError> {
        let pipeline = self
            .api
            .graphics_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidGraphicsPipelineHandle(pipeline))?;
        self.api
            .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors)?;
        let device = self.api.device.device();
        let command_buffer = self.api.command_buffer;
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
                self.api.device.device().cmd_draw(
                    self.api.command_buffer,
                    draw.vertex_count,
                    draw.instance_count,
                    draw.first_vertex,
                    draw.first_instance,
                );
            });
        }
        Ok(())
    }

    pub fn draw_tasks(
        &self,
        pipeline: GraphicsPipelineHandle,
        resource_table: vk::DescriptorSet,
        descriptors: &[Descriptor],
        count: [u32; 3],
    ) -> Result<(), BackendError> {
        let pipeline = self
            .api
            .graphics_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidGraphicsPipelineHandle(pipeline))?;
        self.api
            .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors)?;
        let device = self.api.device.device();
        let command_buffer = self.api.command_buffer;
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
            self.api
                .mesh_shaders
                .cmd_draw_mesh_tasks(command_buffer, count[0], count[1], count[2]);
        }
        Ok(())
    }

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
            .api
            .graphics_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidGraphicsPipelineHandle(pipeline))?;
        let buffer = *self
            .api
            .buffers
            .get(draws)
            .ok_or(BackendError::InvalidBufferHandle(draws))?;
        let size = self.api.buffer_size(draws)?;
        let stride = mem::size_of::<vk::DrawMeshTasksIndirectCommandEXT>();
        assert!(
            (draws_offset as usize)
                .checked_add((draw_count as usize).saturating_mul(stride))
                .is_some_and(|end| end <= size as usize),
            "indirect draw range of {draw_count} commands at offset {draws_offset} \
             exceeds buffer size {size}"
        );
        self.api
            .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors)?;
        let device = self.api.device.device();
        let command_buffer = self.api.command_buffer;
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
            self.api.mesh_shaders.cmd_draw_mesh_tasks_indirect(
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

impl Device {
    pub fn api<'a>(&'a self) -> Result<Api<'a>, BackendError> {
        let command_buffer = self.allocate_command_buffer()?;
        unsafe {
            self.device().begin_command_buffer(
                command_buffer,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
        }?;
        Ok(Api {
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
