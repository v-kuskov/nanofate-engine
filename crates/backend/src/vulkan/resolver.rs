// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    ffi::CString,
    fmt,
    sync::atomic::{AtomicU32, AtomicU64, Ordering},
};

use arrayvec::ArrayVec;
use ash::vk;
use parking_lot::{Mutex, RwLock, RwLockReadGuard};

use crate::{
    AccelerationStructureBuild, AccelerationStructureDecl, AccelerationStructureHandle,
    BackendError, BufferHandle, CompactionQueryHandle, ComputePipelineHandle, GraphicsDevice,
    GraphicsLimits, GraphicsPipelineHandle, ImageHandle, ImageSize, MeshPipelineHandle,
    RayTracingPipelineHandle, ResourcePools, ShaderBindingTable,
    vulkan::{
        CompactionQueryPool,
        acceleration_structure::{MAX_GEOMETRIES, aligned_address},
        image::ImageViewDecl,
        profiler::{Label, Profiler, ZoneHandle, ZoneScope},
        tracy,
    },
};

/// The one thing that turns backend handles into Vulkan objects, for the duration of one
/// recording.
///
/// [`GraphicsDevice::frame`](crate::GraphicsDevice::frame) hands a Resolver to the callback
/// that records the work. The callback names a handle, gets the Vulkan object the handle
/// stands for, and records raw Vulkan into the Command Buffer it also receives.
///
/// A Resolver holds the resource lock: it reads the Resource Pools behind one read lock, kept
/// for as long as it lives. A recording therefore cannot name a resource that is not there,
/// and no creation and no destruction slips between two lookups of the same recording.
pub struct Resolver<'a> {
    pub(crate) device: &'a ash::Device,
    pub(crate) pools: RwLockReadGuard<'a, ResourcePools>,
    pub(crate) limits: &'a GraphicsLimits,
    pub(crate) compaction_queries: &'a RwLock<CompactionQueryPool>,
    pub(crate) resource_table: vk::DescriptorSet,
    command_buffer: vk::CommandBuffer,
    debug_utils: Option<&'a ash::ext::debug_utils::Device>,
    ray_tracing_pipeline: &'a ash::khr::ray_tracing_pipeline::Device,
    acceleration_structure: &'a ash::khr::acceleration_structure::Device,
    push_descriptor: &'a ash::khr::push_descriptor::Device,
    mesh_shader: &'a ash::ext::mesh_shader::Device,
    epoch: AtomicU64,
    sessions: Mutex<Vec<(Profiler, usize)>>,
    open: Mutex<Vec<(vk::QueryPool, u32, tracy::Span)>>,
    labels: AtomicU32,
}

impl fmt::Debug for Resolver<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resolver")
            .field("resource_table", &self.resource_table)
            .finish_non_exhaustive()
    }
}

impl<'a> Resolver<'a> {
    /// Builds the Resolver of one recording of `command_buffer` on `device`.
    ///
    /// The Resolver holds the read lock on the Resource Pools that `pools` is, so the recording
    /// it belongs to names only resources that exist while it runs.
    pub(crate) fn new(
        device: &'a GraphicsDevice,
        command_buffer: vk::CommandBuffer,
        pools: RwLockReadGuard<'a, ResourcePools>,
        limits: &'a GraphicsLimits,
        compaction_queries: &'a RwLock<CompactionQueryPool>,
        resource_table: vk::DescriptorSet,
    ) -> Self {
        Self {
            device: device.raw(),
            pools,
            limits,
            compaction_queries,
            resource_table,
            command_buffer,
            debug_utils: device.debug_utils(),
            ray_tracing_pipeline: &device.ray_tracing_pipeline,
            acceleration_structure: &device.acceleration_structure,
            push_descriptor: &device.push_descriptor,
            mesh_shader: &device.mesh_shader,
            epoch: AtomicU64::new(0),
            sessions: Mutex::new(Vec::new()),
            open: Mutex::new(Vec::new()),
            labels: AtomicU32::new(0),
        }
    }

    /// Measures a Zone of the recording this Resolver belongs to.
    ///
    /// The Profiler opens a Session in this recording when this call first names it, and every
    /// later call of the same Profiler shares that Session. The returned [`ZoneScope`] measures
    /// the work recorded between this call and its drop, and the recording closes it when it ends.
    /// When the Profiler cannot open a Session or a Zone, the returned scope is inactive, so it
    /// does nothing.
    pub fn profile(&self, profiler: &Profiler, zone: ZoneHandle) -> ZoneScope<'_> {
        let Some(session) = self.session(profiler) else {
            return ZoneScope::inactive(self);
        };
        let Some(start) = profiler.begin_zone(session, zone) else {
            return ZoneScope::inactive(self);
        };
        // SAFETY: `start.pool` is a query pool of the device that owns the command buffer, and
        // `start.begin` is the begin query `begin_zone` reserved for this Zone, which it keeps
        // inside the pool's capacity. The command buffer is still recording, because a Resolver
        // lives inside the recording it names.
        unsafe {
            self.device.cmd_write_timestamp2(
                self.command_buffer,
                vk::PipelineStageFlags2::ALL_COMMANDS,
                start.pool,
                start.begin,
            );
        }
        let end_query = start.begin + 1;
        self.open_zone(start.pool, end_query, start.tracy.clone());
        ZoneScope::new(self, start.pool, end_query, start.tracy)
    }

    /// Groups the work recorded after this call under `name` in a graphics debugger.
    ///
    /// The returned [`Label`] ends the group when it drops. The Label does nothing unless the
    /// Vulkan Instance was opened with debug reporting.
    ///
    /// # Panics
    ///
    /// Panics when `name` holds a nul byte.
    pub fn label(&self, name: &str) -> Label<'_> {
        if self.debug_utils.is_none() {
            return Label::inactive();
        }
        Label::new(self, name)
    }

    /// Ends every Zone and Label that the recording still holds open, and closes the recording.
    ///
    /// `frame` and `submit` call it after the callback and before they end the Command Buffer, so
    /// a scope that outlives the callback still measures its Zone, and the end of that Zone is a
    /// command the Command Buffer still takes.
    pub(crate) fn close(&self) {
        for (pool, end_query, tracy) in self.open.lock().drain(..) {
            // SAFETY: `self.command_buffer` was allocated from `self.device` and is in the
            // recording state, because `close` runs before the recording is submitted. `pool` is
            // a query pool of the device, and `end_query` is the end query of the Zone that
            // opened it, which `ProfilerInner::begin_zone` keeps inside the pool's capacity.
            unsafe {
                self.device.cmd_write_timestamp2(
                    self.command_buffer,
                    vk::PipelineStageFlags2::ALL_COMMANDS,
                    pool,
                    end_query,
                )
            };
            tracy.end();
        }
        if let Some(debug_utils) = self.debug_utils {
            for _ in 0..self.labels.swap(0, Ordering::Relaxed) {
                // SAFETY: `debug_utils` is the device-level debug loader of the device the
                // command buffer came from, and the command buffer is still recording. The count
                // was raised once per `cmd_begin_debug_utils_label` recorded into this buffer, so
                // this closes exactly the labels that are open, in the reverse order they were
                // opened.
                unsafe { debug_utils.cmd_end_debug_utils_label(self.command_buffer) };
            }
        }
        self.epoch.fetch_add(1, Ordering::Relaxed);
    }

    /// The value the recording reached each time it closed a Zone or a Label.
    ///
    /// A scope takes the value when it opens and compares it when it drops, so a scope that drops
    /// after the recording closed records nothing.
    pub(crate) fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::Relaxed)
    }

    /// Writes the end timestamp of a Zone, and forgets the Zone it measured.
    pub(crate) fn end_zone(&self, pool: vk::QueryPool, end_query: u32) {
        // SAFETY: the caller passes the query pool and the end query of the Zone it measures, both
        // kept inside the pool's capacity by `ProfilerInner::begin_zone`, and the command buffer
        // belongs to `self.device`. The caller checked the epoch, so the recording is still open.
        unsafe {
            self.device.cmd_write_timestamp2(
                self.command_buffer,
                vk::PipelineStageFlags2::ALL_COMMANDS,
                pool,
                end_query,
            )
        };
        self.open
            .lock()
            .retain(|(candidate, query, _)| *candidate != pool || *query != end_query);
    }

    /// Ends the Label that the caller opened on this recording.
    pub(crate) fn end_label(&self) {
        if let Some(debug_utils) = self.debug_utils {
            // SAFETY: `debug_utils` is the debug loader of the device the command buffer came
            // from, and the caller checked the epoch, so the command buffer is still recording.
            // Every `Label` closes one label that `Resolver::label` opened on this recording.
            unsafe { debug_utils.cmd_end_debug_utils_label(self.command_buffer) };
            self.labels.fetch_sub(1, Ordering::Relaxed);
        }
    }

    /// The Sessions this recording holds, each with the Profiler that owns it.
    pub(crate) fn sessions(&self) -> Vec<(Profiler, usize)> {
        self.sessions.lock().clone()
    }

    /// The Session this recording holds for `profiler`, opened when it holds none yet.
    fn session(&self, profiler: &Profiler) -> Option<usize> {
        if let Some(session) = self.session_for(profiler) {
            return Some(session);
        }
        let session = profiler.begin_session()?;
        self.sessions.lock().push((profiler.clone(), session));
        Some(session)
    }

    /// The Session this recording holds for `profiler`, if it holds one.
    fn session_for(&self, profiler: &Profiler) -> Option<usize> {
        self.sessions
            .lock()
            .iter()
            .find(|(candidate, _)| candidate.same(profiler))
            .map(|(_, session)| *session)
    }

    /// Remembers that the Zone of `pool` and `end_query` is open.
    fn open_zone(&self, pool: vk::QueryPool, end_query: u32, tracy: tracy::Span) {
        self.open.lock().push((pool, end_query, tracy));
    }

    /// Opens the Label `name` on this recording.
    pub(crate) fn open_label(&self, name: &str) {
        let Some(debug_utils) = self.debug_utils else {
            return;
        };
        let name = CString::new(name).expect("a Label name has no nul byte");
        let label = vk::DebugUtilsLabelEXT::default().label_name(&name);
        // SAFETY: `debug_utils` is the device-level debug loader of the device the command buffer
        // came from, and the command buffer is still recording, because a Label lives inside the
        // recording it opened. `label` borrows `name`, a local of this function, so the string it
        // points at outlives the call.
        unsafe {
            debug_utils.cmd_begin_debug_utils_label(self.command_buffer, &label);
        }
        self.labels.fetch_add(1, Ordering::Relaxed);
    }

    /// The Vulkan device the objects this Resolver hands out belong to.
    ///
    /// A caller passes it to every `vkCmd*` call it records, because each object it looked up
    /// was created on this device.
    pub fn device(&self) -> &ash::Device {
        self.device
    }

    /// The command loader of the ray tracing pipeline extension of this Gpu.
    ///
    /// It carries `vkCmdTraceRaysKHR`.
    pub fn ray_tracing_pipeline_loader(&self) -> &ash::khr::ray_tracing_pipeline::Device {
        self.ray_tracing_pipeline
    }

    /// The command loader of the acceleration structure extension of this Gpu.
    ///
    /// It carries `vkCmdBuildAccelerationStructuresKHR`.
    pub fn acceleration_structure_loader(&self) -> &ash::khr::acceleration_structure::Device {
        self.acceleration_structure
    }

    /// The command loader of the push descriptor extension of this Gpu.
    ///
    /// It carries `vkCmdPushDescriptorSetKHR`.
    pub fn push_descriptor_loader(&self) -> &ash::khr::push_descriptor::Device {
        self.push_descriptor
    }

    /// The command loader of the mesh shader extension of this Gpu.
    ///
    /// It carries `vkCmdDrawMeshTasksEXT`.
    pub fn mesh_shader_loader(&self) -> &ash::ext::mesh_shader::Device {
        self.mesh_shader
    }

    /// The Set 0 Resource Table of this Gpu.
    ///
    /// Bind it with `vkCmdBindDescriptorSets` before the recording reads an Image the table
    /// holds.
    pub fn resource_table(&self) -> vk::DescriptorSet {
        self.resource_table
    }

    /// The Vulkan buffer that `handle` names.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when `handle` names no live Buffer.
    pub fn buffer(&self, handle: BufferHandle) -> Result<vk::Buffer, BackendError> {
        self.pools
            .buffers
            .get(handle)
            .copied()
            .ok_or(BackendError::InvalidBufferHandle(handle))
    }

    /// The size of the Buffer that `handle` names, in bytes.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when `handle` names no live Buffer.
    pub fn buffer_size(&self, handle: BufferHandle) -> Result<u32, BackendError> {
        Ok(self
            .pools
            .buffer_data
            .get(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?
            .size)
    }

    /// The Device Address of the Buffer that `handle` names.
    ///
    /// The address is `None` when the Buffer was declared without
    /// [`BufferDecl::address`](crate::BufferDecl::address), so no shader reaches it.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when `handle` names no live Buffer.
    pub fn buffer_address(
        &self,
        handle: BufferHandle,
    ) -> Result<Option<vk::DeviceAddress>, BackendError> {
        Ok(self
            .pools
            .buffer_data
            .get(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?
            .address)
    }

    /// The Image View of the Image that `handle` names, at the view `decl` describes.
    ///
    /// The Image creates the view on first use and keeps it, so a second call with the same
    /// `decl` returns the same view.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidImageHandle`] when `handle` names no live Image, and any Vulkan
    /// error raised while the view is created.
    pub fn image_view(
        &self,
        handle: ImageHandle,
        decl: ImageViewDecl,
    ) -> Result<vk::ImageView, BackendError> {
        self.pools
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .get_or_create_view(self.device, decl)
    }

    /// The Vulkan image that `handle` names.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidImageHandle`] when `handle` names no live Image.
    pub fn image(&self, handle: ImageHandle) -> Result<vk::Image, BackendError> {
        Ok(self
            .pools
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .image)
    }

    /// The Format of the Image that `handle` names.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidImageHandle`] when `handle` names no live Image.
    pub fn image_format(&self, handle: ImageHandle) -> Result<vk::Format, BackendError> {
        Ok(self
            .pools
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .format)
    }

    /// The extent of the Image that `handle` names.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidImageHandle`] when `handle` names no live Image.
    pub fn image_size(&self, handle: ImageHandle) -> Result<ImageSize, BackendError> {
        Ok(self
            .pools
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .size)
    }

    /// The Vulkan pipeline and Pipeline Layout of the raster Pipeline that `handle` names.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidGraphicsPipelineHandle`] when `handle` names no live Pipeline.
    pub fn graphics_pipeline(
        &self,
        handle: GraphicsPipelineHandle,
    ) -> Result<(vk::Pipeline, vk::PipelineLayout), BackendError> {
        let pipeline = self
            .pools
            .graphics_pipelines
            .get(handle)
            .ok_or(BackendError::InvalidGraphicsPipelineHandle(handle))?;
        Ok((pipeline.pipeline, pipeline.layout))
    }

    /// The Vulkan pipeline and Pipeline Layout of the Mesh Pipeline that `handle` names.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidMeshPipelineHandle`] when `handle` names no live Pipeline.
    pub fn mesh_pipeline(
        &self,
        handle: MeshPipelineHandle,
    ) -> Result<(vk::Pipeline, vk::PipelineLayout), BackendError> {
        let pipeline = self
            .pools
            .mesh_pipelines
            .get(handle)
            .ok_or(BackendError::InvalidMeshPipelineHandle(handle))?;
        Ok((pipeline.pipeline, pipeline.layout))
    }

    /// The Vulkan Acceleration Structure that `handle` names.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidAccelerationStructureHandle`] when `handle` names no live
    /// Acceleration Structure.
    pub fn acceleration_structure(
        &self,
        handle: AccelerationStructureHandle,
    ) -> Result<vk::AccelerationStructureKHR, BackendError> {
        Ok(self
            .pools
            .acceleration_structures
            .get(handle)
            .ok_or(BackendError::InvalidAccelerationStructureHandle(handle))?
            .structure)
    }

    /// The Geometry of a declaration, as a Build hands it to the Gpu.
    ///
    /// The returned geometries are the `p_geometries` entries of
    /// [`vk::AccelerationStructureBuildGeometryInfoKHR`], which
    /// `vkCmdBuildAccelerationStructuresKHR` reads. Pass them with the ranges of
    /// [`acceleration_structure_ranges`](Resolver::acceleration_structure_ranges) in the same
    /// order, so the n-th range describes the n-th Geometry.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when a Buffer the declaration names is not live.
    ///
    /// # Panics
    ///
    /// When a Buffer the declaration names has no Device Address, when its address is not aligned
    /// for the data the Gpu reads, and when the declaration holds more Geometry than one
    /// Acceleration Structure takes.
    pub fn acceleration_structure_geometries(
        &self,
        decl: &AccelerationStructureDecl<'_>,
    ) -> Result<ArrayVec<vk::AccelerationStructureGeometryKHR<'static>, MAX_GEOMETRIES>, BackendError>
    {
        let mut geometries = ArrayVec::new();
        decl.geometry()
            .infos(&self.pools.buffer_data, &mut geometries)?;
        Ok(geometries)
    }

    /// The ranges of a declaration, as a Build hands them to the Gpu.
    ///
    /// The returned ranges are the `p_range_infos` argument of
    /// `vkCmdBuildAccelerationStructuresKHR`. There is one range per Geometry of
    /// [`acceleration_structure_geometries`](Resolver::acceleration_structure_geometries), in the
    /// same order, and each range holds the primitive count of its Geometry.
    pub fn acceleration_structure_ranges(
        &self,
        decl: &AccelerationStructureDecl<'_>,
    ) -> ArrayVec<vk::AccelerationStructureBuildRangeInfoKHR, MAX_GEOMETRIES> {
        let mut ranges = ArrayVec::new();
        decl.geometry().ranges(&mut ranges);
        ranges
    }

    /// The Device Address of the Scratch a Build reads.
    ///
    /// The address is the `scratch_data` of [`vk::AccelerationStructureBuildGeometryInfoKHR`],
    /// which `vkCmdBuildAccelerationStructuresKHR` reads. It is aligned to
    /// [`GraphicsLimits::scratch_alignment`], so a caller passes a Scratch Slice of a Buffer
    /// declared with [`BufferDecl::address`](crate::BufferDecl::address) directly.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidBufferHandle`] when the Scratch Buffer of the Build is not live.
    ///
    /// # Panics
    ///
    /// When the Scratch Buffer has no Device Address, and when the address of the Scratch Slice is
    /// not aligned to [`GraphicsLimits::scratch_alignment`].
    pub fn acceleration_structure_scratch_address(
        &self,
        build: &AccelerationStructureBuild<'_>,
    ) -> Result<vk::DeviceAddress, BackendError> {
        let alignment = self.limits.scratch_alignment;
        aligned_address(&self.pools.buffer_data, build.scratch, alignment, "scratch")
    }

    /// The query pool of a compaction query.
    ///
    /// The pool is the `queryPool` argument of `vkCmdWriteAccelerationStructuresPropertiesKHR`,
    /// which writes the compacted size of each Acceleration Structure into it. Reset the pool with
    /// `vkCmdResetQueryPool` before the write, and read the sizes with
    /// [`GraphicsDevice::compaction_sizes`](crate::GraphicsDevice::compaction_sizes) once the
    /// submission that recorded the write finished.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidCompactionQueryHandle`] when `handle` names no live query.
    pub fn compaction_query(
        &self,
        handle: CompactionQueryHandle,
    ) -> Result<vk::QueryPool, BackendError> {
        self.compaction_queries
            .read()
            .get(handle)
            .map(|query| query.pool)
            .ok_or(BackendError::InvalidCompactionQueryHandle(handle))
    }

    /// The Vulkan pipeline and Pipeline Layout of the compute Pipeline that `handle` names.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidComputePipelineHandle`] when `handle` names no live Pipeline.
    pub fn compute_pipeline(
        &self,
        handle: ComputePipelineHandle,
    ) -> Result<(vk::Pipeline, vk::PipelineLayout), BackendError> {
        let pipeline = self
            .pools
            .compute_pipelines
            .get(handle)
            .ok_or(BackendError::InvalidComputePipelineHandle(handle))?;
        Ok((pipeline.pipeline, pipeline.layout))
    }

    /// The Vulkan pipeline and Pipeline Layout of the Ray Tracing Pipeline that `handle`
    /// names.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidRayTracingPipelineHandle`] when `handle` names no live Pipeline.
    pub fn raytracing_pipeline(
        &self,
        handle: RayTracingPipelineHandle,
    ) -> Result<(vk::Pipeline, vk::PipelineLayout), BackendError> {
        let pipeline = self
            .pools
            .ray_tracing_pipelines
            .get(handle)
            .ok_or(BackendError::InvalidRayTracingPipelineHandle(handle))?;
        Ok((pipeline.pipeline, pipeline.layout))
    }

    /// The Shader Binding Table of a Ray Tracing Pipeline.
    ///
    /// The table holds the Shader Group of every ray, and its regions are the arguments a Trace
    /// passes to `vkCmdTraceRaysKHR`.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidRayTracingPipelineHandle`] when `handle` names no live Ray Tracing
    /// Pipeline.
    pub fn shader_binding_table(
        &self,
        handle: RayTracingPipelineHandle,
    ) -> Result<ShaderBindingTable, BackendError> {
        Ok(self
            .pools
            .ray_tracing_pipelines
            .get(handle)
            .ok_or(BackendError::InvalidRayTracingPipelineHandle(handle))?
            .shader_binding_table)
    }
}
