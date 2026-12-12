// SPDX-License-Identifier: GPL-3.0-or-later

pub use barrier::{Barrier, BufferAccess, ImageAccess};
pub use compute::Dispatches;
pub use device_api::GraphicsDeviceApi;
pub use raytracing::Traces;
pub use render::{Attachment, Draw, Draws, MeshDraws, RenderPass, Scissor, Viewport};

mod barrier;
mod compute;
mod device_api;
mod raytracing;
mod render;

use std::{ffi::CString, fmt, slice, sync::Arc};

use arrayvec::ArrayVec;
use ash::vk;
use parking_lot::{Mutex, RwLockReadGuard};
use smallvec::SmallVec;

use crate::{
    BackendError,
    temp_list::TempArray,
    vulkan::{
        AccelerationStructureHandle, AcquiredImage, BufferHandle, BufferSlice, CompiledPipeline,
        GpuQueue, GraphicsDevice, ImageHandle, ImageSize, PresentOutcome, ResourcePools,
        SamplerDecl, SubmitHandle, SyncPool,
        format::Format,
        frame::SyncPoint,
        image::ImageAspect,
        profiler::{Label, Profiler, Recording, ZoneHandle, ZoneScope},
    },
};

const MAX_WAITS: usize = 8;
const MAX_DESCRIPTORS: usize = 16;
const MAX_ATTACHMENTS: usize = 16;
// A barrier call and a copy call each carry as many operations as the caller passes. The lists stay
// on the stack up to this many entries, and move to the heap past it. Recording one call per list is
// what makes a big batch cheap: splitting it hands the Gpu several barriers or copies to execute in
// order, while the rare heap move costs one allocation on a path that records thousands of them.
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

impl BufferCopy {
    /// The whole of both buffers: `size` bytes from offset zero.
    #[must_use]
    pub fn whole(size: u64) -> Self {
        Self {
            src_offset: 0,
            dst_offset: 0,
            size,
        }
    }
}
/// One region of an Image to copy into another Image.
///
/// Both Images cover the same region: the texel at `offset` of one is copied to the texel at
/// `offset` of the other.
///
/// # Examples
///
/// ```no_run
/// use backend::ImageRegion;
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
/// use backend::{ImageAspect, ImageCopy};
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
    /// The whole of one mip level: offset zero, tightly packed rows, its first array layer.
    #[must_use]
    pub fn whole_mip(aspect: ImageAspect, extent: [u32; 3]) -> Self {
        Self {
            buffer_offset: 0,
            buffer_row_length: None,
            buffer_image_height: None,
            aspect,
            mip_level: 0,
            base_array_layer: 0,
            layer_count: 1,
            offset: [0; 3],
            extent,
        }
    }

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

/// Borrowed command-recording context for one submission to one Gpu Queue.
///
/// A `CommandBuffer` holds a one-time command buffer plus one read guard over every resource pool
/// of the [`GraphicsDevice`], so creating or destroying a resource while it is open blocks the
/// caller forever. Open it after the last creation and before the next destruction. It is opened by
/// [`GraphicsDevice::command_buffer`] or [`GraphicsDevice::command_buffer_on`] and consumed by
/// [`CommandBuffer::submit`] or [`CommandBuffer::present`], so a recording session ends exactly
/// once. A [`RenderPass`] borrows it for as long as it renders, and records as many Draw Calls as
/// the Attachments need.
///
/// Dropping a `CommandBuffer` without submitting it abandons the recording: the command buffer goes
/// back to its pool at the next Frame reset, and nothing it recorded runs.
///
/// # Examples
///
/// ```no_run
/// use backend::GraphicsDevice;
///
/// fn record(device: &GraphicsDevice) -> Result<(), backend::BackendError> {
///     let point = device.create_sync()?.point().bump();
///     let command_buffer = device.command_buffer()?;
///     command_buffer.barrier(&[])?;
///     command_buffer.submit(&[], &[point])?;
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
    pools: RwLockReadGuard<'a, ResourcePools>,
    recording: Mutex<Option<Arc<Recording<'a>>>>,
}

impl fmt::Debug for CommandBuffer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommandBuffer")
            .field("queue", &self.role)
            .field("command_buffer", &self.command_buffer)
            .finish_non_exhaustive()
    }
}

impl<'a> CommandBuffer<'a> {
    fn recording(&self) -> Arc<Recording<'a>> {
        let mut recording = self.recording.lock();
        if let Some(recording) = recording.as_ref() {
            return Arc::clone(recording);
        }
        let created = Arc::new(Recording::new(self.device, self.command_buffer));
        *recording = Some(Arc::clone(&created));
        created
    }

    fn close_recording(&mut self) -> Option<Arc<Recording<'a>>> {
        let recording = self.recording.get_mut().take()?;
        recording.close();
        Some(recording)
    }

    /// Measures the Gpu time of `zone` from here until the returned scope drops.
    ///
    /// The scope does not borrow the recording, so it can span Render Passes. A recording that
    /// finds no free session is not measured, and its scope does nothing. A Zone opened several
    /// times in one recording sums its durations into one Sample.
    ///
    /// # Panics
    ///
    /// Panics when `zone` was declared by another Profiler.
    pub fn profile(&self, profiler: &Profiler, zone: ZoneHandle) -> ZoneScope<'a> {
        let recording = self.recording();
        let session = match recording.session_for(profiler) {
            Some(session) => session,
            None => match profiler.begin_session() {
                Some(session) => {
                    recording.add_session(profiler, session);
                    session
                }
                None => return ZoneScope::inactive(recording),
            },
        };
        let Some(start) = profiler.begin_zone(session, zone) else {
            return ZoneScope::inactive(recording);
        };
        // SAFETY: `recording` holds the command buffer and the device it was allocated from, and
        // the buffer is still recording. `start.pool` and `start.begin` are the query pool and
        // the first query `begin_zone` just reserved for this zone, which it keeps inside the
        // pool's capacity.
        unsafe {
            recording.device().cmd_write_timestamp2(
                recording.command_buffer(),
                vk::PipelineStageFlags2::ALL_COMMANDS,
                start.pool,
                start.begin,
            )
        };
        recording.open_zone(start.pool, start.begin + 1, start.tracy.clone());
        ZoneScope::new(recording, start.pool, start.begin + 1, start.tracy)
    }

    /// Marks the recorded Gpu work from here until the returned label drops.
    ///
    /// The label does nothing unless the Vulkan Instance was opened with debug reporting. It does
    /// not borrow the recording, so it can span Render Passes.
    ///
    /// # Panics
    ///
    /// Panics when `name` holds a nul byte.
    pub fn label(&self, name: &str) -> Label<'a> {
        let Some(debug_utils) = self.device.debug_utils() else {
            return Label::inactive();
        };
        let recording = self.recording();
        let name = CString::new(name).expect("a Label name has no nul byte");
        let info = vk::DebugUtilsLabelEXT::default().label_name(&name);
        // SAFETY: `debug_utils` is the debug loader of the device the command buffer came from,
        // and the command buffer is recording. `info` borrows `name`, a local of this function,
        // so the label string outlives the call.
        unsafe { debug_utils.cmd_begin_debug_utils_label(recording.command_buffer(), &info) };
        recording.open_label();
        Label::new(recording)
    }
}

impl Drop for CommandBuffer<'_> {
    fn drop(&mut self) {
        if let Some(recording) = self.recording.get_mut().take() {
            recording.abandon();
            for (profiler, session) in recording.sessions() {
                profiler.abandon_session(session);
            }
        }
    }
}

struct SessionGuard {
    sessions: Vec<(Profiler, usize)>,
    armed: Vec<(Profiler, usize, u64)>,
    committed: bool,
}

impl SessionGuard {
    fn new(sessions: Vec<(Profiler, usize)>) -> Self {
        Self {
            sessions,
            armed: Vec::new(),
            committed: false,
        }
    }

    fn arm(&mut self, infos: &mut SmallVec<[vk::SemaphoreSubmitInfo<'_>; MAX_WAITS]>) {
        for (profiler, session) in &self.sessions {
            let (semaphore, value) = profiler.arm_session(*session);
            self.armed.push((profiler.clone(), *session, value));
            infos.push(
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(semaphore)
                    .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                    .value(value),
            );
        }
    }

    fn commit(mut self) {
        for (profiler, session, value) in &self.armed {
            profiler.commit_session(*session, *value);
        }
        self.committed = true;
    }
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        let attempted = !self.armed.is_empty();
        for (profiler, session) in &self.sessions {
            if attempted {
                profiler.fail_session(*session);
            } else {
                profiler.abandon_session(*session);
            }
        }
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
#[expect(
    clippy::too_many_arguments,
    reason = "one write needs the temp array, the binding, the descriptor type, the layout, the \
              aspect, the sampler and the image, and grouping them would hide which values belong \
              to one descriptor"
)]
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
        .pools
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
        .pools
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
        .pools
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
    fn build<'a>(&self, syncs: &'a SyncPool) -> Result<vk::SemaphoreSubmitInfo<'a>, BackendError> {
        Ok(vk::SemaphoreSubmitInfo::default()
            .semaphore(
                *syncs
                    .get(self.handle())
                    .ok_or(BackendError::InvalidSyncHandle(self.handle()))?,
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
    points: SmallVec<[SubmitHandle; MAX_WAITS]>,
}
impl Submission {
    /// The points this submission signalled, in the order they were given.
    pub fn points(&self) -> &[SubmitHandle] {
        &self.points
    }
}

impl<'a> CommandBuffer<'a> {
    /// The queue this recording is submitted to.
    pub fn queue(&self) -> Queue {
        self.role
    }

    /// Ends the recording, submits it to the Gpu Queue and consumes the [`CommandBuffer`].
    ///
    /// The recorded Command Buffer runs once every point in `wait` is reached and signals every
    /// point in `signal` at the [`PipelineStage`](crate::PipelineStage) that point names. The returned [`Submission`]
    /// names the points it signalled, so later work is ordered against this submission by waiting
    /// on them, and the caller asks whether it ran with
    /// [`GraphicsDevice::is_reached`](crate::GraphicsDevice::is_reached). A submission that
    /// signals no point hands out an empty [`Submission`], so fire-and-forget work needs no Sync.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidSyncHandle`] when a point in `wait` or `signal` names no live
    /// Sync. Returns any Vulkan error raised while ending or submitting the command buffer. A
    /// submission that fails consumes the recording with it, so a retry records the work again.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::GraphicsDevice;
    ///
    /// fn submit(device: &GraphicsDevice) -> Result<(), backend::BackendError> {
    ///     let point = device.create_sync()?.point().bump();
    ///     let submission = device.command_buffer()?.submit(&[], &[point])?;
    ///     for point in submission.points() {
    ///         device.wait_sync(*point)?;
    ///     }
    ///     Ok(())
    /// }
    /// ```
    pub fn submit(
        mut self,
        wait: &[SubmitHandle],
        signal: &[SubmitHandle],
    ) -> Result<Submission, BackendError> {
        let recording = self.close_recording();
        let mut guard = recording
            .as_ref()
            .map(|recording| SessionGuard::new(recording.sessions()));
        let wait_infos = wait
            .iter()
            .map(|point| point.build(&self.pools.syncs))
            .collect::<Result<SmallVec<[_; MAX_WAITS]>, BackendError>>()?;
        // SAFETY: `self.command_buffer` was allocated from this device's pool and is in the
        // recording state, and `submit` consumes the `CommandBuffer`, so it is ended once.
        unsafe { self.device.raw().end_command_buffer(self.command_buffer) }
            .map_err(BackendError::from_vk)?;
        let mut signal_infos = SmallVec::<[vk::SemaphoreSubmitInfo<'_>; MAX_WAITS]>::new();
        let mut points = SmallVec::<[SubmitHandle; MAX_WAITS]>::new();
        for point in signal {
            let sync = self
                .pools
                .syncs
                .get(point.handle)
                .ok_or(BackendError::InvalidSyncHandle(point.handle))?;
            signal_infos.push(
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(*sync)
                    .stage_mask(point.stage.to_vk())
                    .value(point.count),
            );
            points.push(*point);
        }
        if let Some(guard) = &mut guard {
            guard.arm(&mut signal_infos);
        }
        self.device.submit(
            self.queue,
            &[vk::CommandBufferSubmitInfo::default().command_buffer(self.command_buffer)],
            &wait_infos,
            &signal_infos,
        )?;
        if let Some(guard) = guard {
            guard.commit();
        }
        Ok(Submission { points })
    }

    /// Ends the recording and submits it, waiting on `wait` and signalling `mark`.
    ///
    /// [`Frame::submit`](crate::Frame::submit) calls it: the Frame signals its own Sync, so the
    /// mark is a [`SyncPoint`] and the submission hands out no [`Submission`]. The Command Buffer
    /// runs even when it recorded nothing, so an empty recording still marks the Frame.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidSyncHandle`] when a point in `wait` names no live Sync, and
    /// any Vulkan error raised while ending or submitting the Command Buffer.
    pub(crate) fn submit_marking(
        mut self,
        mark: SyncPoint,
        wait: &[SubmitHandle],
    ) -> Result<(), BackendError> {
        let recording = self.close_recording();
        let mut guard = recording
            .as_ref()
            .map(|recording| SessionGuard::new(recording.sessions()));
        let wait_infos = wait
            .iter()
            .map(|point| point.build(&self.pools.syncs))
            .collect::<Result<SmallVec<[_; MAX_WAITS]>, BackendError>>()?;
        // SAFETY: `self.command_buffer` was allocated from this device's pool and is in the
        // recording state, and `submit_marking` consumes the `CommandBuffer`, so it is ended once.
        unsafe { self.device.raw().end_command_buffer(self.command_buffer) }
            .map_err(BackendError::from_vk)?;
        let mut signal_infos = SmallVec::<[vk::SemaphoreSubmitInfo<'_>; MAX_WAITS]>::new();
        signal_infos.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(mark.sync)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .value(mark.value),
        );
        if let Some(guard) = &mut guard {
            guard.arm(&mut signal_infos);
        }
        // The waits were read from the live `syncs` pool, the mark's Sync is the one the Frame's
        // `FrameState` created on this device and holds until the device is disposed, and the
        // session guard armed its own. The mark's value is above the one the Device Frame last
        // waited for, because it raised the value when the Frame opened, and a Frame submits once.
        self.device.submit(
            self.queue,
            &[vk::CommandBufferSubmitInfo::default().command_buffer(self.command_buffer)],
            &wait_infos,
            &signal_infos,
        )?;
        if let Some(guard) = guard {
            guard.commit();
        }
        Ok(())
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
    /// `frame` is the Frame this present belongs to. The submission signals the Frame's own Sync at
    /// a point above the last one, and that signal marks the Frame. The next
    /// [`GraphicsDevice::frame`] waits for it before it frees what the Frame queued.
    ///
    /// Present once per Frame. Present from the one Gpu Queue that joins the work of the others,
    /// because a Sync takes its values in execution order.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidSyncHandle`] when a point in `wait` is not live, any Vulkan
    /// error raised while ending or submitting the command buffer, and
    /// [`BackendError::SurfaceLost`] when the surface no longer exists.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::{AcquiredImage, GraphicsDevice, PresentOutcome, SubmitHandle};
    ///
    /// fn present(
    ///     device: &GraphicsDevice,
    ///     acquired: AcquiredImage<'_>,
    ///     scene: SubmitHandle,
    /// ) -> Result<PresentOutcome, backend::BackendError> {
    ///     let frame = device.frame()?;
    ///     let outcome = device
    ///         .command_buffer()?
    ///         .present(acquired, &[scene], frame.sync_point())?;
    ///     frame.end();
    ///     Ok(outcome)
    /// }
    /// ```
    pub fn present<'b>(
        mut self,
        acquired: AcquiredImage<'b>,
        wait: &[SubmitHandle],
        sync_point: SyncPoint,
    ) -> Result<PresentOutcome, BackendError> {
        let recording = self.close_recording();
        let mut guard = recording
            .as_ref()
            .map(|recording| SessionGuard::new(recording.sessions()));
        let mut wait_infos = wait
            .iter()
            .map(|point| point.build(&self.pools.syncs))
            .collect::<Result<SmallVec<[_; MAX_WAITS]>, BackendError>>()?;
        wait_infos.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(acquired.acquire)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS),
        );
        let mut signal_infos = SmallVec::<[vk::SemaphoreSubmitInfo<'_>; MAX_WAITS]>::new();
        signal_infos.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(acquired.finished)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS),
        );
        signal_infos.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(sync_point.sync)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .value(sync_point.value),
        );
        // SAFETY: `self.command_buffer` was allocated from this device's pool and is in the
        // recording state, and `present` consumes the `CommandBuffer`, so it is ended once.
        unsafe {
            self.device
                .raw()
                .end_command_buffer(self.command_buffer)
                .map_err(BackendError::from_vk)?;
        }
        if let Some(guard) = &mut guard {
            guard.arm(&mut signal_infos);
        }
        // The waits were read from the live `syncs` pool, the acquire and finished semaphores are
        // the ones the Swapchain created on this device for the acquired image, the Frame's Sync
        // is the one its `FrameState` created on this device and holds until the device is
        // disposed, and the session guard armed its own. The point `sync_point` names is above the
        // one the Frame last waited for, and a Frame is presented once, so the signal raises the
        // Sync.
        self.device.submit(
            self.queue,
            &[vk::CommandBufferSubmitInfo::default().command_buffer(self.command_buffer)],
            &wait_infos,
            &signal_infos,
        )?;
        if let Some(guard) = guard {
            guard.commit();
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
        if writes.is_empty() {
            return Ok(());
        }
        // SAFETY: `self.push_descriptors` is the push descriptor loader of this device, the
        // command buffer belongs to it and is recording, and `pipeline.layout` is the layout the
        // pipeline was compiled with, so each write names a binding that layout declares with the
        // descriptor type it expects. `writes` points only at values that outlive the call: the
        // descriptor infos live in the `TempArray`s above, and the image views live in the
        // `images` pool behind this `CommandBuffer`'s read guard.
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
        // SAFETY: both handles belong to this device: the command buffer was allocated from its
        // pool and is recording, the pipeline is one it created, and the descriptor set is its
        // bindless Resource Table, which was created against the set layout the pipeline layout
        // declares for `RESOURCE_TABLE_SET`.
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
        let src = self.buffer(src)?;
        let dst = self.buffer(dst)?;
        let mut copies = SmallVec::<[vk::BufferCopy; MAX_COPIES]>::new();
        for region in regions {
            copies.push(vk::BufferCopy {
                src_offset: region.src_offset,
                dst_offset: region.dst_offset,
                size: region.size,
            });
        }
        if copies.is_empty() {
            return Ok(());
        }
        // SAFETY: `src` and `dst` were resolved from the live `buffers` pool of this device,
        // the command buffer is recording, and `copies` is a local that outlives the call.
        unsafe {
            self.device
                .raw()
                .cmd_copy_buffer(self.command_buffer, src, dst, &copies)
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
        let src = self.buffer(src)?;
        let dst = self
            .pools
            .images
            .get(dst)
            .ok_or(BackendError::InvalidImageHandle(dst))?
            .image;
        let mut copies = SmallVec::<[vk::BufferImageCopy; MAX_COPIES]>::new();
        for region in regions {
            copies.push(region.to_vk());
        }
        if copies.is_empty() {
            return Ok(());
        }
        // SAFETY: `src` was resolved from the live `buffers` pool and `dst` from the live
        // `images` pool of this device, the command buffer is recording, and `copies` is a local
        // that outlives the call. `TRANSFER_DST_OPTIMAL` is the layout the caller put the image
        // in with a `Barrier` into `ImageAccess::TransferWrite`, which this copy requires.
        unsafe {
            self.device.raw().cmd_copy_buffer_to_image(
                self.command_buffer,
                src,
                dst,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &copies,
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
            .pools
            .images
            .get(src)
            .ok_or(BackendError::InvalidImageHandle(src))?
            .image;
        let dst = self.buffer(dst)?;
        let mut copies = SmallVec::<[vk::BufferImageCopy; MAX_COPIES]>::new();
        for region in regions {
            copies.push(region.to_vk());
        }
        if copies.is_empty() {
            return Ok(());
        }
        // SAFETY: `src` was resolved from the live `images` pool and `dst` from the live
        // `buffers` pool of this device, the command buffer is recording, and `copies` is a local
        // that outlives the call. `TRANSFER_SRC_OPTIMAL` is the layout the caller put the image in
        // with a `Barrier` into `ImageAccess::TransferRead`, which this copy requires.
        unsafe {
            self.device.raw().cmd_copy_image_to_buffer(
                self.command_buffer,
                src,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                dst,
                &copies,
            )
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
            .pools
            .images
            .get(src)
            .ok_or(BackendError::InvalidImageHandle(src))?
            .image;
        let dst = self
            .pools
            .images
            .get(dst)
            .ok_or(BackendError::InvalidImageHandle(dst))?
            .image;
        let mut copies = SmallVec::<[vk::ImageCopy; MAX_COPIES]>::new();
        for region in regions {
            copies.push(region.to_vk());
        }
        if copies.is_empty() {
            return Ok(());
        }
        // SAFETY: both images were resolved from the live `images` pool of this device, the
        // command buffer is recording, and `copies` is a local that outlives the call. The two
        // layouts are the ones the caller put the images in with `Barrier`s into
        // `ImageAccess::TransferRead` and `ImageAccess::TransferWrite`.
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
        Ok(())
    }

    fn image_extent(&self, handle: ImageHandle) -> Result<[u32; 3], BackendError> {
        Ok(self
            .pools
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .size
            .extent())
    }

    fn buffer(&self, handle: BufferHandle) -> Result<vk::Buffer, BackendError> {
        self.pools
            .buffers
            .get(handle)
            .copied()
            .ok_or(BackendError::InvalidBufferHandle(handle))
    }

    fn indirect(
        &self,
        arguments: BufferSlice,
        stride: u32,
        command: &str,
    ) -> Result<vk::Buffer, BackendError> {
        assert_eq!(
            arguments.size % stride,
            0,
            "one indirect {command} takes {stride} bytes"
        );
        self.buffer(arguments.buffer)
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
    /// use backend::GraphicsDevice;
    ///
    /// fn submit_empty(device: &GraphicsDevice) -> Result<(), backend::BackendError> {
    ///     let point = device.create_sync()?.point().bump();
    ///     device.command_buffer()?.submit(&[], &[point])?;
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
        // SAFETY: `command_buffer` was allocated from this device's pool by
        // `allocate_command_buffer` and is not recording yet, so it can be begun, and the begin
        // info is a value that outlives the call.
        unsafe {
            self.raw().begin_command_buffer(
                command_buffer,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
        }
        .map_err(BackendError::from_vk)?;
        Ok(CommandBuffer {
            device: self,
            queue: self.queue(role),
            role,
            command_buffer,
            push_descriptors: self.push_descriptors(),
            mesh_shaders: self.mesh_shaders(),
            pools: self.pools.read(),
            recording: Mutex::new(None),
        })
    }

    /// The size of a Gpu Buffer in bytes.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `handle` is not live.
    pub fn buffer_size(&self, handle: BufferHandle) -> Result<u32, BackendError> {
        Ok(self
            .pools
            .read()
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
            .pools
            .read()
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
            .pools
            .read()
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .format)
    }
}
