use std::{marker::PhantomData, mem, slice};

use arrayvec::ArrayVec;
use ash::vk;
use parking_lot::RwLockReadGuard;

use crate::{
    BackendError,
    temp_list::TempList,
    vulkan::{
        BufferDataPool, BufferHandle, BufferPool, BufferSlice, CompiledPipeline,
        ComputePipelineHandle, ComputePipelinePool, Device, GraphicsPipelineHandle,
        GraphicsPipelinePool, ImageHandle, ImagePool, ImageViewDecl, SamplerDecl,
        wrapper::TimelineSemaphoreWrapper,
    },
};

const MAX_WAITS: usize = 8;
const MAX_DESCRIPTORS: usize = 16;
const RESOURCE_TABLE_SET: u32 = 0;
const PUSH_DESCRIPTOR_SET: u32 = 1;

#[derive(Debug, Clone, Copy)]
pub struct TimelineSemaphore {
    semaphore: vk::Semaphore,
    pub count: u64,
}

impl TimelineSemaphore {
    pub(crate) fn new(device: &ash::Device) -> Result<Self, BackendError> {
        let semaphore = TimelineSemaphoreWrapper::new(device)?;
        Ok(TimelineSemaphore {
            semaphore: semaphore.take(),
            count: 0,
        })
    }

    pub(crate) fn wait(&self, device: &ash::Device) -> Result<(), BackendError> {
        unsafe {
            device.wait_semaphores(
                &vk::SemaphoreWaitInfo::default()
                    .semaphores(&[self.semaphore])
                    .values(&[self.count]),
                u64::MAX,
            )
        }?;
        Ok(())
    }

    pub(crate) fn dispose(&self, device: &ash::Device) {
        unsafe { device.destroy_semaphore(self.semaphore, None) }
    }

    pub fn bump(mut self) -> Self {
        self.count += 1;
        self
    }
}

pub struct Api<'a> {
    device: &'a Device,
    queue: vk::Queue,
    command_buffer: vk::CommandBuffer,
    push_descriptors: &'a ash::khr::push_descriptor::Device,
    mesh_shaders: &'a ash::ext::mesh_shader::Device,
    buffers: RwLockReadGuard<'a, BufferPool>,
    _buffer_data: RwLockReadGuard<'a, BufferDataPool>,
    images: RwLockReadGuard<'a, ImagePool>,
    graphics_pipelines: RwLockReadGuard<'a, GraphicsPipelinePool>,
    compute_pipelines: RwLockReadGuard<'a, ComputePipelinePool>,
}

#[derive(Debug, Clone, Copy)]
enum Semaphore {
    Binary(vk::Semaphore),
    Timeline(vk::Semaphore, u64),
}

#[derive(Debug, Clone, Copy)]
pub struct SemaphoreDecl<'a> {
    semaphore: Semaphore,
    stage_mask: vk::PipelineStageFlags2,
    _phantom: PhantomData<&'a ()>,
}

impl<'a> SemaphoreDecl<'a> {
    pub fn binary(semaphore: vk::Semaphore, stage_mask: vk::PipelineStageFlags2) -> Self {
        Self {
            semaphore: Semaphore::Binary(semaphore),
            stage_mask,
            _phantom: PhantomData,
        }
    }

    pub fn timeline(semaphore: &TimelineSemaphore, stage_mask: vk::PipelineStageFlags2) -> Self {
        Self {
            semaphore: Semaphore::Timeline(semaphore.semaphore, semaphore.count),
            stage_mask,
            _phantom: PhantomData,
        }
    }

    fn build(&'a self) -> vk::SemaphoreSubmitInfo<'a> {
        match self.semaphore {
            Semaphore::Binary(semaphore) => vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .stage_mask(self.stage_mask),
            Semaphore::Timeline(semaphore, count) => vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .stage_mask(self.stage_mask)
                .value(count),
        }
    }
}

#[derive(Clone, Copy)]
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
) -> vk::WriteDescriptorSet<'a> {
    vk::WriteDescriptorSet::default()
        .descriptor_count(1)
        .descriptor_type(descriptor_type)
        .dst_array_element(0)
        .dst_binding(binding as _)
        .image_info(slice::from_ref(
            images.add(
                vk::DescriptorImageInfo::default()
                    .sampler(sampler.unwrap_or_default())
                    .image_layout(layout)
                    .image_view(
                        api.images
                            .get(image)
                            .expect("valid image handle expected")
                            .get_or_create_view(&api.device.device, view_decl)
                            .unwrap(),
                    ),
            ),
        ))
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
) -> vk::WriteDescriptorSet<'a> {
    vk::WriteDescriptorSet::default()
        .descriptor_count(1)
        .descriptor_type(descriptor_type)
        .dst_array_element(0)
        .dst_binding(binding as _)
        .buffer_info(slice::from_ref(
            buffers.add(
                vk::DescriptorBufferInfo::default()
                    .buffer(
                        *api.buffers
                            .get(buffer.buffer)
                            .expect("valid buffer handle expected"),
                    )
                    .offset(buffer.offset as _)
                    .range(buffer.size as _),
            ),
        ))
}

impl<'a> Api<'a> {
    pub fn submit(
        self,
        wait: &[SemaphoreDecl],
        signal: &[SemaphoreDecl],
    ) -> Result<(), BackendError> {
        unsafe { self.device.device().end_command_buffer(self.command_buffer) }?;
        Ok(unsafe {
            self.device.device().queue_submit2(
                self.queue,
                &[vk::SubmitInfo2::default()
                    .signal_semaphore_infos(
                        &signal
                            .iter()
                            .map(SemaphoreDecl::build)
                            .collect::<ArrayVec<_, MAX_WAITS>>(),
                    )
                    .wait_semaphore_infos(
                        &wait
                            .iter()
                            .map(SemaphoreDecl::build)
                            .collect::<ArrayVec<_, MAX_WAITS>>(),
                    )
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(self.command_buffer)
                    ])],
                vk::Fence::null(),
            )
        }?)
    }

    fn bind_descriptors(
        &self,
        pipeline: &CompiledPipeline,
        bind_point: vk::PipelineBindPoint,
        descriptors: &[Descriptor],
    ) {
        let images = TempList::new();
        let samplers = TempList::new();
        let buffers = TempList::new();
        let writes = descriptors
            .iter()
            .enumerate()
            .filter_map(|(index, descriptor)| match *descriptor {
                Descriptor::Sampler(decl) => {
                    Some(sampler_write(&samplers, index, self.device.sampler(&decl)))
                }
                Descriptor::SampledColorImage(image) => Some(image_write(
                    self,
                    &images,
                    index,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageViewDecl::color(),
                    None,
                    image,
                )),
                Descriptor::SampledDepthImage(image) => Some(image_write(
                    self,
                    &images,
                    index,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageViewDecl::depth(),
                    None,
                    image,
                )),
                Descriptor::CombinedColorImageSampler(image, decl) => Some(image_write(
                    self,
                    &images,
                    index,
                    vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageViewDecl::color(),
                    Some(self.device.sampler(&decl)),
                    image,
                )),
                Descriptor::CombinedDepthImageSampler(image, decl) => Some(image_write(
                    self,
                    &images,
                    index,
                    vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    ImageViewDecl::depth(),
                    Some(self.device.sampler(&decl)),
                    image,
                )),
                Descriptor::StorageImage(image) => Some(image_write(
                    self,
                    &images,
                    index,
                    vk::DescriptorType::STORAGE_IMAGE,
                    vk::ImageLayout::GENERAL,
                    ImageViewDecl::color(),
                    None,
                    image,
                )),
                Descriptor::UniformBuffer(buffer) => Some(buffer_write(
                    self,
                    &buffers,
                    index,
                    vk::DescriptorType::UNIFORM_BUFFER,
                    buffer,
                )),
                Descriptor::StorageBuffer(buffer) => Some(buffer_write(
                    self,
                    &buffers,
                    index,
                    vk::DescriptorType::STORAGE_BUFFER,
                    buffer,
                )),
                Descriptor::None => None,
            })
            .collect::<ArrayVec<_, MAX_DESCRIPTORS>>();
        unsafe {
            self.push_descriptors.cmd_push_descriptor_set(
                self.command_buffer,
                bind_point,
                pipeline.layout,
                PUSH_DESCRIPTOR_SET,
                &writes,
            )
        }
    }

    pub fn dispatch(
        &self,
        pipeline: ComputePipelineHandle,
        resource_table: vk::DescriptorSet,
        descriptors: &[Descriptor],
        size: [usize; 3],
    ) {
        let pipeline = self
            .compute_pipelines
            .get(pipeline)
            .expect("valid compute pipeline handle expected");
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
            self.bind_descriptors(pipeline, vk::PipelineBindPoint::COMPUTE, descriptors);
            self.device.device().cmd_dispatch(
                self.command_buffer,
                (size[0] as u32).div_ceil(pipeline.group_size()[0]),
                (size[1] as u32).div_ceil(pipeline.group_size()[1]),
                (size[2] as u32).div_ceil(pipeline.group_size()[2]),
            );
        }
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
    ) {
        unsafe {
            self.device.device().cmd_copy_buffer(
                self.command_buffer,
                *self.buffers.get(src).expect("valid buffer handle expected"),
                *self.buffers.get(dst).expect("valid buffer handle expected"),
                regions,
            )
        }
    }

    pub fn copy_buffer_to_image(
        &self,
        src: BufferHandle,
        dst: ImageHandle,
        regions: &[vk::BufferImageCopy],
    ) {
        unsafe {
            self.device.device().cmd_copy_buffer_to_image(
                self.command_buffer,
                *self.buffers.get(src).expect("valid buffer handle expected"),
                self.images
                    .get(dst)
                    .expect("valid image handle expected")
                    .image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                regions,
            )
        }
    }

    pub fn copy_image_to_buffer(
        &self,
        src: ImageHandle,
        dst: BufferHandle,
        regions: &[vk::BufferImageCopy],
    ) {
        unsafe {
            self.device.device().cmd_copy_image_to_buffer(
                self.command_buffer,
                self.images
                    .get(src)
                    .expect("valid image handle expected")
                    .image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                *self.buffers.get(dst).expect("valid buffer handle expected"),
                regions,
            )
        }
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
    pub image: ImageHandle,
    pub aspect: vk::ImageAspectFlags,
    pub store: vk::AttachmentStoreOp,
    pub load: vk::AttachmentLoadOp,
    pub clear: Option<vk::ClearValue>,
}

impl Attachment {
    fn new(image: ImageHandle, aspect: vk::ImageAspectFlags) -> Self {
        Self {
            image,
            aspect,
            store: vk::AttachmentStoreOp::STORE,
            load: vk::AttachmentLoadOp::LOAD,
            clear: None,
        }
    }

    pub fn color(image: ImageHandle) -> Self {
        Self::new(image, vk::ImageAspectFlags::COLOR)
    }

    pub fn depth(image: ImageHandle) -> Self {
        Self::new(image, vk::ImageAspectFlags::DEPTH)
    }

    pub fn clear_color(mut self, value: [f32; 4]) -> Self {
        self.load = vk::AttachmentLoadOp::CLEAR;
        self.clear = Some(vk::ClearValue {
            color: vk::ClearColorValue { float32: value },
        });
        self
    }

    pub fn clear_depth(mut self, value: f32) -> Self {
        self.load = vk::AttachmentLoadOp::CLEAR;
        self.clear = Some(vk::ClearValue {
            depth_stencil: vk::ClearDepthStencilValue::default().depth(value),
        });
        self
    }

    pub fn discard(mut self) -> Self {
        self.store = vk::AttachmentStoreOp::DONT_CARE;
        self
    }

    fn build<'a>(self, api: &Api<'a>) -> vk::RenderingAttachmentInfo<'a> {
        let view = api
            .images
            .get(self.image)
            .expect("valid image handle expected")
            .get_or_create_view(&api.device.device, ImageViewDecl::new(self.aspect))
            .unwrap();
        let layout = if self.aspect == vk::ImageAspectFlags::DEPTH {
            vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL
        } else {
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
        };
        vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(layout)
            .load_op(self.load)
            .store_op(self.store)
            .clear_value(self.clear.unwrap_or_default())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Draw {
    pub vertex_count: u32,
    pub instance_count: u32,
    pub first_vertex: u32,
    pub first_instance: u32,
}

pub struct RenderApi<'a> {
    api: Api<'a>,
}

impl<'a> RenderApi<'a> {
    fn new(
        api: Api<'a>,
        color: &[Attachment],
        depth: Option<Attachment>,
    ) -> Result<Self, BackendError> {
        let color_infos: ArrayVec<vk::RenderingAttachmentInfo<'a>, MAX_DESCRIPTORS> = color
            .iter()
            .map(|attachment| attachment.build(&api))
            .collect();
        let depth_info = depth.map(|attachment| attachment.build(&api));
        let default_depth = vk::RenderingAttachmentInfo::default();
        let extent = color
            .first()
            .or(depth.as_ref())
            .map(|attachment| {
                api.images
                    .get(attachment.image)
                    .expect("valid image handle expected")
                    .size
                    .extent()
            })
            .unwrap_or_default();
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
    ) {
        let pipeline = self
            .api
            .graphics_pipelines
            .get(pipeline)
            .expect("valid graphics pipeline handle expected");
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
                .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors);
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
    }

    pub fn draw_tasks(
        &self,
        pipeline: GraphicsPipelineHandle,
        resource_table: vk::DescriptorSet,
        descriptors: &[Descriptor],
        count: [u32; 3],
    ) {
        let pipeline = self
            .api
            .graphics_pipelines
            .get(pipeline)
            .expect("valid graphics pipeline handle expected");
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
                .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors);
            self.api
                .mesh_shaders
                .cmd_draw_mesh_tasks(command_buffer, count[0], count[1], count[2]);
        }
    }

    pub fn draw_tasks_indirect(
        &self,
        pipeline: GraphicsPipelineHandle,
        resource_table: vk::DescriptorSet,
        descriptors: &[Descriptor],
        draws: BufferHandle,
        draws_offset: u32,
        draw_count: u32,
    ) {
        let pipeline = self
            .api
            .graphics_pipelines
            .get(pipeline)
            .expect("valid graphics pipeline handle expected");
        let draws = *self
            .api
            .buffers
            .get(draws)
            .expect("valid buffer handle expected");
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
                .bind_descriptors(pipeline, vk::PipelineBindPoint::GRAPHICS, descriptors);
            self.api.mesh_shaders.cmd_draw_mesh_tasks_indirect(
                command_buffer,
                draws,
                draws_offset as _,
                draw_count,
                mem::size_of::<vk::DrawMeshTasksIndirectCommandEXT>() as _,
            );
        }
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
            _buffer_data: self.buffer_data.read(),
            images: self.images.read(),
            graphics_pipelines: self.graphics_pipelines.read(),
            compute_pipelines: self.compute_pipelines.read(),
        })
    }

    pub fn create_timeline_semaphore(&self) -> Result<TimelineSemaphore, BackendError> {
        TimelineSemaphore::new(self.device())
    }

    pub fn destroy_timeline_semaphore(&self, semaphore: TimelineSemaphore) {
        semaphore.dispose(self.device());
    }
}
