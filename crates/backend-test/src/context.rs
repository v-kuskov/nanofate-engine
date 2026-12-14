// SPDX-License-Identifier: GPL-3.0-or-later

//! The Gpu a test runs on, and the helpers every test records and reads work through.
//!
//! Vulkan is the RHI: a test records raw Vulkan into the Command Buffer it receives and asks the
//! [`Resolver`] for the Vulkan objects that backend handles name. The helpers here keep that
//! recording short: a barrier, a Render Pass, and the host side of a Buffer or an Image.

use std::sync::Arc;

use backend::{
    BackendError, BufferDecl, BufferHandle, GraphicsDevice, GraphicsLimits, ImageHandle,
    PhysicalGraphicsDevice, PresentOutcome, Queue, Resolver, SubmitHandle, Swapchain, SyncHandle,
    VulkanInstance, vk,
};
use parking_lot::Mutex;
use winit::dpi::PhysicalSize;

use crate::window::HiddenWindow;

/// The size of the hidden Window every test presents from.
pub const WINDOW_SIZE: PhysicalSize<u32> = PhysicalSize::new(320, 240);

/// The Gpu a test runs on, with the helpers every test records and reads work through.
///
/// Every recording presents, so the Gpu always owns a Swapchain over the surface of a hidden
/// Window. The Window is never shown, and no test reads what a recording presents.
pub struct Ctx<'a> {
    /// The Vulkan Instance the Gpu was opened from.
    pub instance: &'a Arc<VulkanInstance>,
    /// The physical Gpu the Graphics Device runs on.
    pub physical: &'a PhysicalGraphicsDevice<'a>,
    /// The Graphics Device the test records work on.
    pub device: &'a Arc<GraphicsDevice>,
    /// The limits of `device`, copied out once so tests need no repeated query.
    pub limits: GraphicsLimits,
    /// The Swapchain every recording presents through, over the surface of `window`.
    ///
    /// It holds a Swapchain except while a test replaces it, because a surface carries one
    /// Swapchain at a time and the old one goes before the new one is created.
    pub swapchain: Mutex<Option<Swapchain>>,
    /// The hidden Window the Swapchain presents to.
    pub window: Mutex<HiddenWindow>,
}

impl<'a> Ctx<'a> {
    /// The context of a test running on `device`, opened from `physical`, which presents through
    /// a Swapchain over `window`.
    #[must_use]
    pub fn new(
        instance: &'a Arc<VulkanInstance>,
        physical: &'a PhysicalGraphicsDevice<'a>,
        device: &'a Arc<GraphicsDevice>,
        window: HiddenWindow,
    ) -> Self {
        Self {
            instance,
            physical,
            device,
            limits: device.limits(),
            swapchain: Mutex::new(Some(
                device
                    .create_swapchain()
                    .expect("a Swapchain opens over the hidden Window surface"),
            )),
            window: Mutex::new(window),
        }
    }

    /// Records `record` in a Frame, presents the Acquired Image, and waits for the Gpu.
    ///
    /// The hidden Window never shows what the Frame presents.
    pub fn run(&self, record: impl FnOnce(vk::CommandBuffer, &Resolver) + 'static) {
        let mut slot = self.swapchain.lock();
        let swapchain = slot.as_mut().expect("the Swapchain is live");
        let outcome = self
            .device
            .frame(swapchain, &[], move |image, command_buffer, resolver| {
                // The Acquired Image starts undefined, and a present reads the layout it
                // was acquired in only once the recording put it there.
                let raw = resolver.image(image).expect("the Acquired Image is live");
                image_barrier(
                    resolver,
                    command_buffer,
                    raw,
                    vk::ImageAspectFlags::COLOR,
                    vk::ImageLayout::UNDEFINED,
                    vk::ImageLayout::PRESENT_SRC_KHR,
                );
                record(command_buffer, resolver);
            })
            .expect("the recording presents");
        assert_eq!(
            outcome,
            PresentOutcome::Shown,
            "a recording must present, and the hidden Window keeps its size, so the Swapchain never needs recreating"
        );
        drop(slot);
        self.wait_idle();
    }

    /// Waits until the Gpu finished every Submission it holds.
    pub fn wait_idle(&self) {
        let sync = self.device.create_sync().expect("a Sync is created");
        let done = sync.point().bump();
        // The Submission records nothing, and the Queue runs it after the work already submitted
        // to it, so the point it signals is reached once that work finished.
        self.device
            .submit(Queue::Main, &[], &[done], |_, _| {})
            .expect("an empty Submission is recorded");
        self.device
            .wait_sync(done)
            .expect("the Gpu reaches the Sync Point");
        self.device.destroy_sync(sync);
    }

    /// Hands `inspect` the Resolver of an empty recording, so a test reads what the backend
    /// reports about a handle.
    pub fn resolve(&self, inspect: impl FnOnce(&Resolver) + 'static) {
        self.run(move |_, resolver| inspect(resolver));
    }

    /// Creates an upload Buffer holding `bytes`, written from the host.
    pub fn upload(&self, bytes: &[u8]) -> BufferHandle {
        let buffer = self
            .device
            .create_buffer(BufferDecl::upload(
                u32::try_from(bytes.len()).expect("the bytes fit a Buffer"),
            ))
            .expect("an upload Buffer is created");
        self.write_bytes(buffer, bytes);
        buffer
    }

    /// Creates a download Buffer of `len` bytes for the Gpu to fill.
    pub fn download(&self, len: usize) -> BufferHandle {
        self.device
            .create_buffer(BufferDecl::download(
                u32::try_from(len).expect("the bytes fit a Buffer"),
            ))
            .expect("a download Buffer is created")
    }

    /// Writes `bytes` into `buffer` through a host mapping.
    pub fn write_bytes(&self, buffer: BufferHandle, bytes: &[u8]) {
        write_bytes(self.device, buffer, bytes);
    }

    /// Reads `size` bytes of `buffer` through a host mapping.
    pub fn read_bytes(&self, buffer: BufferHandle, size: usize) -> Vec<u8> {
        let pointer = self
            .device
            .map_buffer::<u8>(buffer)
            .expect("the Buffer maps");
        // SAFETY: `map_buffer` maps the whole Buffer until `unmap_buffer`, and every caller
        // passes the size the Buffer was declared with, so `pointer` is valid for `size` bytes.
        let bytes = unsafe { std::slice::from_raw_parts(pointer.as_ptr(), size) }.to_vec();
        self.device.unmap_buffer(buffer).expect("the Buffer unmaps");
        bytes
    }

    /// Copies the RGBA8 Image `image`, which `from` is the layout of, into host memory.
    ///
    /// The Image is left in the transfer-source layout.
    pub fn read_rgba8(
        &self,
        image: ImageHandle,
        width: u32,
        height: u32,
        from: vk::ImageLayout,
    ) -> Vec<u8> {
        let size = width as usize * height as usize * 4;
        let download = self.download(size);
        self.run(move |command_buffer, resolver| {
            assert_eq!(
                resolver
                    .image_format(image)
                    .expect("the read back Image is live"),
                vk::Format::R8G8B8A8_UNORM,
                "a read back Image holds RGBA8 texels"
            );
            let raw = resolver.image(image).expect("the read back Image is live");
            image_barrier(
                resolver,
                command_buffer,
                raw,
                vk::ImageAspectFlags::COLOR,
                from,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            );
            let copy = vk::BufferImageCopy::default()
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .layer_count(1),
                )
                .image_extent(vk::Extent3D::default().width(width).height(height).depth(1));
            let target = resolver
                .buffer(download)
                .expect("the download Buffer is live");
            // SAFETY: `command_buffer` is recording on the device that owns `raw` and
            // `target`, the Image is in the transfer-source layout, and `copy` outlives the
            // call.
            unsafe {
                resolver.device().cmd_copy_image_to_buffer(
                    command_buffer,
                    raw,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    target,
                    std::slice::from_ref(&copy),
                );
            }
        });
        let bytes = self.read_bytes(download, size);
        self.device.destroy_buffer(download);
        bytes
    }

    /// Creates a Sync and returns it with its first point.
    pub fn sync_point(&self) -> (SyncHandle, SubmitHandle) {
        let sync = self.device.create_sync().expect("a Sync is created");
        (sync, sync.point())
    }
}

/// Moves the Image `image` from the layout `from` to the layout `to`.
///
/// The barrier waits for every earlier command and holds back every later one, so a test states
/// the order of the work it records and nothing else.
pub fn image_barrier(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    image: vk::Image,
    aspect: vk::ImageAspectFlags,
    from: vk::ImageLayout,
    to: vk::ImageLayout,
) {
    let barrier = vk::ImageMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(if from == vk::ImageLayout::UNDEFINED {
            vk::AccessFlags2::NONE
        } else {
            vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE
        })
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
        .old_layout(from)
        .new_layout(to)
        .image(image)
        .subresource_range(
            vk::ImageSubresourceRange::default()
                .aspect_mask(aspect)
                .level_count(vk::REMAINING_MIP_LEVELS)
                .layer_count(vk::REMAINING_ARRAY_LAYERS),
        );
    let barriers = [barrier];
    let dependency = vk::DependencyInfo::default().image_memory_barriers(&barriers);
    // SAFETY: `command_buffer` is recording on the device that owns `image`, and the barrier
    // and the dependency that names it outlive the call.
    unsafe {
        resolver
            .device()
            .cmd_pipeline_barrier2(command_buffer, &dependency);
    }
}

/// Records the copy of `size` bytes of `source` into `target`.
pub fn copy_buffer(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    source: BufferHandle,
    target: BufferHandle,
    size: u64,
) {
    let region = vk::BufferCopy::default().size(size);
    let src = resolver.buffer(source).expect("the source Buffer is live");
    let dst = resolver.buffer(target).expect("the target Buffer is live");
    // SAFETY: `command_buffer` is recording on the device that owns both Buffers, and `region`
    // outlives the call.
    unsafe {
        resolver
            .device()
            .cmd_copy_buffer(command_buffer, src, dst, std::slice::from_ref(&region));
    }
}

/// Makes the writes to the Buffer `buffer` of `size` bytes visible to the commands that follow.
pub fn buffer_barrier(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    buffer: vk::Buffer,
    size: u64,
) {
    let barrier = vk::BufferMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
        .buffer(buffer)
        .offset(0)
        .size(size);
    let barriers = [barrier];
    let dependency = vk::DependencyInfo::default().buffer_memory_barriers(&barriers);
    // SAFETY: `command_buffer` is recording on the device that owns `buffer`, and the barrier
    // and the dependency that names it outlive the call.
    unsafe {
        resolver
            .device()
            .cmd_pipeline_barrier2(command_buffer, &dependency);
    }
}

/// The Rendering Attachment that `view` names, cleared to `clear` on entry and kept on exit.
pub fn color_attachment(
    view: vk::ImageView,
    clear: [f32; 4],
) -> vk::RenderingAttachmentInfo<'static> {
    vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::CLEAR)
        .store_op(vk::AttachmentStoreOp::STORE)
        .clear_value(vk::ClearValue {
            color: vk::ClearColorValue { float32: clear },
        })
}

/// The Rendering Attachment that `view` names, kept as it is on entry and on exit.
pub fn loaded_color_attachment(view: vk::ImageView) -> vk::RenderingAttachmentInfo<'static> {
    vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::LOAD)
        .store_op(vk::AttachmentStoreOp::STORE)
}

/// The depth Rendering Attachment that `view` names, cleared to `clear` on entry and kept on
/// exit.
pub fn depth_attachment(view: vk::ImageView, clear: f32) -> vk::RenderingAttachmentInfo<'static> {
    vk::RenderingAttachmentInfo::default()
        .image_view(view)
        .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
        .load_op(vk::AttachmentLoadOp::CLEAR)
        .store_op(vk::AttachmentStoreOp::STORE)
        .clear_value(vk::ClearValue {
            depth_stencil: vk::ClearDepthStencilValue {
                depth: clear,
                stencil: 0,
            },
        })
}

/// Opens a Render Pass over `colors` and `depth` for the `extent` of its render area.
pub fn begin_rendering(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    extent: vk::Extent2D,
    colors: &[vk::RenderingAttachmentInfo<'_>],
    depth: Option<&vk::RenderingAttachmentInfo<'_>>,
) {
    let mut info = vk::RenderingInfo::default()
        .render_area(vk::Rect2D::default().extent(extent))
        .layer_count(1)
        .color_attachments(colors);
    if let Some(depth) = depth {
        info = info.depth_attachment(depth);
    }
    // SAFETY: `command_buffer` is recording on the device that owns the views `info` names, and
    // `info` and the Attachments it borrows outlive the call.
    unsafe { resolver.device().cmd_begin_rendering(command_buffer, &info) };
}

/// Closes the Render Pass that `begin_rendering` opened.
pub fn end_rendering(resolver: &Resolver, command_buffer: vk::CommandBuffer) {
    // SAFETY: `command_buffer` is recording, and the Render Pass this call closes is the one
    // `begin_rendering` opened on it.
    unsafe { resolver.device().cmd_end_rendering(command_buffer) };
}

/// Sets the Viewport and the Scissor of the Render Pass to `area`.
pub fn set_area(resolver: &Resolver, command_buffer: vk::CommandBuffer, area: vk::Rect2D) {
    set_viewport(resolver, command_buffer, area, 0.0..1.0);
    set_scissor(resolver, command_buffer, area);
}

/// Sets the Viewport of the Render Pass to `area`, mapping the depth range `depth_range`.
pub fn set_viewport(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    area: vk::Rect2D,
    depth_range: std::ops::Range<f32>,
) {
    let viewport = vk::Viewport {
        x: area.offset.x as f32,
        y: area.offset.y as f32,
        width: area.extent.width as f32,
        height: area.extent.height as f32,
        min_depth: depth_range.start,
        max_depth: depth_range.end,
    };
    let viewports = [viewport];
    // SAFETY: `command_buffer` is recording inside a Render Pass, and `viewports` outlives the
    // call.
    unsafe {
        resolver
            .device()
            .cmd_set_viewport(command_buffer, 0, &viewports);
    }
}

/// Sets the Scissor of the Render Pass to `area`.
pub fn set_scissor(resolver: &Resolver, command_buffer: vk::CommandBuffer, area: vk::Rect2D) {
    let scissors = [area];
    // SAFETY: `command_buffer` is recording inside a Render Pass, and `scissors` outlives the
    // call.
    unsafe {
        resolver
            .device()
            .cmd_set_scissor(command_buffer, 0, &scissors);
    }
}

/// The Image View of the color aspect of the Image `handle`.
pub fn color_view(resolver: &Resolver, handle: ImageHandle) -> vk::ImageView {
    view(resolver, handle, vk::ImageAspectFlags::COLOR)
}

/// The Image View of the depth aspect of the Image `handle`.
pub fn depth_view(resolver: &Resolver, handle: ImageHandle) -> vk::ImageView {
    view(resolver, handle, vk::ImageAspectFlags::DEPTH)
}

/// The Image View of the `aspect` of the Image `handle`, over its whole mip chain and layers.
fn view(resolver: &Resolver, handle: ImageHandle, aspect: vk::ImageAspectFlags) -> vk::ImageView {
    resolver
        .image_view(
            handle,
            backend::ImageViewDecl {
                format: None,
                aspect,
                base_array_level: None,
                layer_count: None,
                base_mip_level: None,
                level_count: None,
            },
        )
        .expect("the Image View is created")
}

/// Writes `bytes` into `buffer` through a host mapping.
pub fn write_bytes(device: &GraphicsDevice, buffer: BufferHandle, bytes: &[u8]) {
    let pointer = device.map_buffer::<u8>(buffer).expect("the Buffer maps");
    // SAFETY: `map_buffer` maps the whole Buffer and keeps it mapped until `unmap_buffer`, so
    // `pointer` is valid for the size the Buffer was declared with, and every caller passes a
    // `buffer` declared with at least `bytes.len()` bytes.
    unsafe { std::slice::from_raw_parts_mut(pointer.as_ptr(), bytes.len()) }.copy_from_slice(bytes);
    device.unmap_buffer(buffer).expect("the Buffer unmaps");
}

/// Presents one Frame that fills the Acquired Image with the bytes of `buffer`.
pub fn present_filled(
    device: &GraphicsDevice,
    swapchain: &mut Swapchain,
    buffer: BufferHandle,
) -> Result<PresentOutcome, BackendError> {
    let [width, height, _] = swapchain.size().extent();
    device.frame(swapchain, &[], move |image, command_buffer, resolver| {
        let raw = resolver.image(image).expect("the Acquired Image is live");
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        );
        let copy = vk::BufferImageCopy::default()
            .image_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .image_extent(vk::Extent3D::default().width(width).height(height).depth(1));
        // SAFETY: `command_buffer` is recording on the device that owns the Acquired Image and
        // `buffer`, the Image is in the transfer-destination layout, and `copy` outlives the
        // call.
        unsafe {
            resolver.device().cmd_copy_buffer_to_image(
                command_buffer,
                resolver.buffer(buffer).expect("the fill Buffer is live"),
                raw,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                std::slice::from_ref(&copy),
            );
        }
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::ImageLayout::PRESENT_SRC_KHR,
        );
    })
}
