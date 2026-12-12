// SPDX-License-Identifier: GPL-3.0-or-later

use std::{fmt, mem};

use arrayvec::ArrayVec;
use ash::vk;

use super::{Barrier, CommandBuffer, Descriptor, MAX_ATTACHMENTS};
use crate::{
    BackendError,
    vulkan::{
        BufferSlice, GraphicsPipelineHandle, ImageHandle, Label, MeshPipelineHandle, Profiler,
        ZoneHandle, ZoneScope, image::ImageAspect,
    },
};

/// The rectangle a Render Pass draws into, in framebuffer coordinates.
///
/// A Render Pass starts with a viewport over its whole render area; [`RenderPass::viewport`]
/// records another for the Draw Calls that follow.
///
/// # Examples
///
/// ```no_run
/// use backend::Viewport;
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
/// use backend::Scissor;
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

    /// Ignores the previous contents of the Attachment, leaving them undefined until the pass
    /// writes, and drops any clear value.
    #[must_use]
    pub fn ignore(mut self) -> Self {
        self.load = vk::AttachmentLoadOp::DONT_CARE;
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
            .pools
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
/// use backend::Draw;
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
/// A `RenderPass` borrows the [`CommandBuffer`] it was opened on, so nothing else can be recorded
/// while the Render Pass is open. It says which Attachments the Gpu renders into; call
/// [`RenderPass::end`] to close it and keep recording, or open another Render Pass over the same
/// [`CommandBuffer`] for a different target.
///
/// The [`Viewport`] and [`Scissor`] the Draw Calls render through belong to the Render Pass, so
/// they are recorded on it, and a Bind records its own before the Draw Calls that need it.
///
/// # Examples
///
/// ```no_run
/// use backend::{
///     Attachment, Draw, GraphicsDevice, GraphicsPipelineHandle, ImageHandle, RenderPass,
/// };
///
/// fn draw_frame(
///     device: &GraphicsDevice,
///     target: ImageHandle,
///     pipeline: GraphicsPipelineHandle,
/// ) -> Result<(), backend::BackendError> {
///     let attachment = Attachment::color(target).clear_color([0.0, 0.0, 0.0, 1.0]);
///     let point = device.create_sync()?.point().bump();
///     let mut command_buffer = device.command_buffer()?;
///     let mut render: RenderPass<'_, '_> = command_buffer.render(&[attachment], None)?;
///     let triangle = Draw {
///         vertex_count: 3,
///         instance_count: 1,
///         first_vertex: 0,
///         first_instance: 0,
///     };
///     render.bind(pipeline, &[])?.draw(&[triangle]);
///     render.end();
///     command_buffer.submit(&[], &[point])?;
///     Ok(())
/// }
/// ```
pub struct RenderPass<'r, 'a> {
    inner: &'r mut CommandBuffer<'a>,
}
impl fmt::Debug for RenderPass<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RenderPass")
            .field("command_buffer", &self.inner)
            .finish_non_exhaustive()
    }
}
impl Drop for RenderPass<'_, '_> {
    fn drop(&mut self) {
        // SAFETY: the command buffer of the recording is still in the recording state, and
        // `RenderPass::new` began the rendering this call ends. A `RenderPass` is created only by
        // `new`, and `Drop` runs once, so rendering is begun and ended once per pass.
        unsafe {
            self.inner
                .device
                .raw()
                .cmd_end_rendering(self.inner.command_buffer)
        };
    }
}
impl<'r, 'a> RenderPass<'r, 'a> {
    fn new(
        inner: &'r mut CommandBuffer<'a>,
        color: &[Attachment],
        depth: Option<Attachment>,
    ) -> Result<Self, BackendError> {
        assert!(
            !color.is_empty() || depth.is_some(),
            "render requires at least one attachment"
        );
        let max = (inner.device.limits.max_color_attachments as usize).min(MAX_ATTACHMENTS);
        assert!(
            color.len() <= max,
            "at most {max} color attachments per render"
        );
        let mut color_infos = ArrayVec::<vk::RenderingAttachmentInfo<'a>, MAX_ATTACHMENTS>::new();
        for attachment in color {
            color_infos.push(attachment.build(inner)?);
        }
        let depth_info = depth
            .map(|attachment| attachment.build(inner))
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
        // SAFETY: the command buffer is recording and belongs to this device, and
        // `rendering_info` borrows `color_infos`, `depth_info` and `default_depth`, which are
        // locals of this function. The image views it names were created on this device by
        // `Attachment::build`, so they stay valid for the call.
        unsafe {
            inner
                .device
                .raw()
                .cmd_begin_rendering(inner.command_buffer, &rendering_info)
        }
        let render_pass = RenderPass { inner };
        render_pass.viewport(Viewport::new(extent[0] as f32, extent[1] as f32));
        render_pass.scissor(Scissor::new(extent[0], extent[1]));
        Ok(render_pass)
    }

    /// Ends the Render Pass, so recording continues on the [`CommandBuffer`] it was opened on.
    ///
    /// Dropping the Render Pass does the same, so it is a scope over the recording rather than
    /// something the caller hands back.
    pub fn end(self) {}

    /// Records `viewport` for the Draw Calls that follow.
    pub fn viewport(&self, viewport: Viewport) {
        // SAFETY: the command buffer is recording and belongs to this device, and the viewport
        // array is a temporary that lives for the call.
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

    /// Records `scissor` for the Draw Calls that follow.
    pub fn scissor(&self, scissor: Scissor) {
        // SAFETY: the command buffer is recording and belongs to this device, and the scissor
        // array is a temporary that lives for the call.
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
    /// An empty `descriptors` pushes nothing, so whatever the previous Bind pushed stays bound. It
    /// stays bound for this pipeline only if the two declare the same push Descriptors, which is
    /// what a caller rebinding the same layout relies on.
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
    ) -> Result<Draws<'_, 'r, 'a>, BackendError> {
        let pipeline = self
            .inner
            .pools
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
    /// An empty `descriptors` pushes nothing, so whatever the previous Bind pushed stays bound. It
    /// stays bound for this pipeline only if the two declare the same push Descriptors, which is
    /// what a caller rebinding the same layout relies on.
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
    ) -> Result<MeshDraws<'_, 'r, 'a>, BackendError> {
        let pipeline = self
            .inner
            .pools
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
pub struct Draws<'s, 'r, 'a> {
    pass: &'s mut RenderPass<'r, 'a>,
}
impl fmt::Debug for Draws<'_, '_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Draws").finish_non_exhaustive()
    }
}
impl<'s, 'r, 'a> Draws<'s, 'r, 'a> {
    /// Measures the Gpu time of `zone` from here until the returned scope drops.
    ///
    /// # Panics
    ///
    /// Panics when `zone` was declared by another Profiler.
    pub fn profile(&self, profiler: &Profiler, zone: ZoneHandle) -> ZoneScope<'a> {
        self.pass.inner.profile(profiler, zone)
    }

    /// Marks the recorded Gpu work from here until the returned label drops.
    ///
    /// # Panics
    ///
    /// Panics when `name` holds a nul byte.
    pub fn label(&self, name: &str) -> Label<'a> {
        self.pass.inner.label(name)
    }

    /// Records `viewport` for the Draw Calls that follow.
    pub fn viewport(&self, viewport: Viewport) {
        self.pass.viewport(viewport);
    }

    /// Records `scissor` for the Draw Calls that follow.
    pub fn scissor(&self, scissor: Scissor) {
        self.pass.scissor(scissor);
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

    /// Records one Draw Call per entry of `draws`.
    pub fn draw(&self, draws: &[Draw]) {
        let device = self.pass.inner.device.raw();
        let command_buffer = self.pass.inner.command_buffer;
        draws.iter().for_each(|draw| {
            // SAFETY: the command buffer is recording and belongs to `device`, and the counts are
            // plain values read from `draw`.
            unsafe {
                device.cmd_draw(
                    command_buffer,
                    draw.vertex_count,
                    draw.instance_count,
                    draw.first_vertex,
                    draw.first_instance,
                )
            }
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
        let stride = mem::size_of::<vk::DrawIndirectCommand>() as u32;
        let arguments_buffer = self.pass.inner.indirect(arguments, stride, "Draw Call")?;
        let count_buffer = self.pass.inner.buffer(count.buffer)?;
        // SAFETY: both handles were resolved from the live buffer pool of this device,
        // `arguments` holds whole `vk::DrawIndirectCommand` entries as `indirect` asserted, and
        // the offsets are where each slice starts, which a `BufferSlice` promises lies inside its
        // buffer. The command buffer is recording.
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
        let stride = mem::size_of::<vk::DrawIndirectCommand>() as u32;
        let buffer = self.pass.inner.indirect(arguments, stride, "Draw Call")?;
        // SAFETY: `buffer` was resolved from the live buffer pool of this device, `arguments`
        // holds whole `vk::DrawIndirectCommand` entries as `indirect` asserted, and its offset
        // and size stay inside the buffer, which a `BufferSlice` promises. The command buffer is
        // recording.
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
pub struct MeshDraws<'s, 'r, 'a> {
    pass: &'s mut RenderPass<'r, 'a>,
}
impl fmt::Debug for MeshDraws<'_, '_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MeshDraws").finish_non_exhaustive()
    }
}
impl<'s, 'r, 'a> MeshDraws<'s, 'r, 'a> {
    /// Measures the Gpu time of `zone` from here until the returned scope drops.
    ///
    /// # Panics
    ///
    /// Panics when `zone` was declared by another Profiler.
    pub fn profile(&self, profiler: &Profiler, zone: ZoneHandle) -> ZoneScope<'a> {
        self.pass.inner.profile(profiler, zone)
    }

    /// Marks the recorded Gpu work from here until the returned label drops.
    ///
    /// # Panics
    ///
    /// Panics when `name` holds a nul byte.
    pub fn label(&self, name: &str) -> Label<'a> {
        self.pass.inner.label(name)
    }

    /// Records `viewport` for the Mesh Shader draws that follow.
    pub fn viewport(&self, viewport: Viewport) {
        self.pass.viewport(viewport);
    }

    /// Records `scissor` for the Mesh Shader draws that follow.
    pub fn scissor(&self, scissor: Scissor) {
        self.pass.scissor(scissor);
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
        // SAFETY: `mesh_shaders` is the mesh shader loader of this device, and the command buffer
        // is recording. The workgroup counts are plain values from the caller.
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
        let stride = mem::size_of::<vk::DrawMeshTasksIndirectCommandEXT>() as u32;
        let buffer = self
            .pass
            .inner
            .indirect(draws, stride, "Mesh Shader draw")?;
        // SAFETY: `mesh_shaders` is the mesh shader loader of this device, `buffer` was resolved
        // from the live buffer pool, and `draws` holds whole
        // `vk::DrawMeshTasksIndirectCommandEXT` entries as `indirect` asserted, with an offset and
        // size inside its buffer. The command buffer is recording.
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
        let stride = mem::size_of::<vk::DrawMeshTasksIndirectCommandEXT>() as u32;
        let draws_buffer = self
            .pass
            .inner
            .indirect(draws, stride, "Mesh Shader draw")?;
        let count_buffer = self.pass.inner.buffer(count.buffer)?;
        // SAFETY: `mesh_shaders` is the mesh shader loader of this device, and both handles were
        // resolved from the live buffer pool. `draws` holds whole
        // `vk::DrawMeshTasksIndirectCommandEXT` entries as `indirect` asserted, and each offset is
        // where its slice starts, which a `BufferSlice` promises lies inside its buffer. The
        // command buffer is recording.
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

impl<'a> CommandBuffer<'a> {
    /// Begins a Render Pass over the given Attachments and borrows the [`CommandBuffer`].
    ///
    /// The render area is the extent of the first color attachment, or of the depth attachment
    /// when there are no color attachments, and every Attachment has to share it. The pass starts
    /// with a [`Viewport`] and a [`Scissor`] over that area.
    ///
    /// Only one Render Pass is open on a recording at a time: the pass holds the recording for its
    /// whole scope, so a second one does not compile until the first has ended. The one way to
    /// break that is to drop the pass without dropping it, which also skips the command that ends
    /// rendering:
    ///
    /// ```compile_fail
    /// use backend::{Attachment, GraphicsDevice, ImageHandle};
    ///
    /// fn two_passes(
    ///     device: &GraphicsDevice,
    ///     first: ImageHandle,
    ///     second: ImageHandle,
    /// ) -> Result<(), backend::BackendError> {
    ///     let mut command_buffer = device.command_buffer()?;
    ///     let mut shadow = command_buffer.render(&[Attachment::color(first)], None)?;
    ///     let mut main = command_buffer.render(&[Attachment::color(second)], None)?;
    ///     shadow.end();
    ///     main.end();
    ///     Ok(())
    /// }
    /// ```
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
    /// use backend::{
    ///     Attachment, Draw, GraphicsDevice, GraphicsPipelineHandle, ImageHandle,
    /// };
    ///
    /// fn draw_frame(
    ///     device: &GraphicsDevice,
    ///     target: ImageHandle,
    ///     pipeline: GraphicsPipelineHandle,
    /// ) -> Result<(), backend::BackendError> {
    ///     let attachment = Attachment::color(target).clear_color([0.0, 0.0, 0.0, 1.0]);
    ///     let point = device.create_sync()?.point().bump();
    ///     let mut command_buffer = device.command_buffer()?;
    ///     let mut render = command_buffer.render(&[attachment], None)?;
    ///     let triangle = Draw {
    ///         vertex_count: 3,
    ///         instance_count: 1,
    ///         first_vertex: 0,
    ///         first_instance: 0,
    ///     };
    ///     render.bind(pipeline, &[])?.draw(&[triangle]);
    ///     render.end();
    ///     command_buffer.submit(&[], &[point])?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// One [`CommandBuffer`] records as many Render Passes as the frame needs, and recording carries
    /// on between them:
    ///
    /// ```no_run
    /// use backend::{
    ///     Attachment, Draw, GraphicsDevice, GraphicsPipelineHandle, ImageHandle,
    /// };
    ///
    /// fn two_passes(
    ///     device: &GraphicsDevice,
    ///     shadow: ImageHandle,
    ///     target: ImageHandle,
    ///     pipeline: GraphicsPipelineHandle,
    /// ) -> Result<(), backend::BackendError> {
    ///     let mut command_buffer = device.command_buffer()?;
    ///     let point = device.create_sync()?.point().bump();
    ///     let draws = [Draw {
    ///         vertex_count: 3,
    ///         instance_count: 1,
    ///         first_vertex: 0,
    ///         first_instance: 0,
    ///     }];
    ///     let mut pass = command_buffer.render(&[Attachment::color(shadow)], None)?;
    ///     pass.bind(pipeline, &[])?.draw(&draws);
    ///     pass.end();
    ///     let mut pass = command_buffer.render(&[Attachment::color(target)], None)?;
    ///     pass.bind(pipeline, &[])?.draw(&draws);
    ///     pass.end();
    ///     command_buffer.submit(&[], &[point])?;
    ///     Ok(())
    /// }
    /// ```
    pub fn render(
        &mut self,
        color: &[Attachment],
        depth: Option<Attachment>,
    ) -> Result<RenderPass<'_, 'a>, BackendError> {
        RenderPass::new(self, color, depth)
    }
}
