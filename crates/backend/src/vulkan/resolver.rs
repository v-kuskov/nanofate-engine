// SPDX-License-Identifier: GPL-3.0-or-later

use std::{fmt, sync::Arc};

use arrayvec::ArrayVec;
use ash::vk;
use parking_lot::{RwLock, RwLockReadGuard};

use crate::{
    AccelerationStructureBuild, AccelerationStructureDecl, AccelerationStructureHandle,
    BackendError, BufferHandle, CompactionQueryHandle, ComputePipelineHandle, GraphicsLimits,
    GraphicsPipelineHandle, ImageHandle, ImageSize, MeshPipelineHandle, RayTracingPipelineHandle,
    ResourcePools, ShaderBindingTable,
    vulkan::{
        CompactionQueryPool,
        acceleration_structure::{MAX_GEOMETRIES, aligned_address},
        image::ImageViewDecl,
        profiler::{Label, Profiler, Recording, ZoneHandle, ZoneScope},
    },
};

/// The one thing that turns backend handles into Vulkan objects, for the duration of one
/// recording.
///
/// [`GraphicsDevice::frame`](crate::GraphicsDevice::frame) and
/// [`GraphicsDevice::submit`](crate::GraphicsDevice::submit) hand a Resolver to the callback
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
    pub(crate) recording: Arc<Recording<'a>>,
}

impl fmt::Debug for Resolver<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resolver")
            .field("resource_table", &self.resource_table)
            .finish_non_exhaustive()
    }
}

impl<'a> Resolver<'a> {
    /// Measures a Zone of the recording this Resolver belongs to.
    ///
    /// The Profiler opens a Session in this recording when this call first names it, and every
    /// later call of the same Profiler shares that Session. The returned [`ZoneScope`] measures
    /// the work recorded between this call and its drop, and the recording closes it when it ends.
    /// When the Profiler cannot open a Session or a Zone, the returned scope is inactive, so it
    /// does nothing.
    pub fn profile(&self, profiler: &Profiler, zone: ZoneHandle) -> ZoneScope<'a> {
        let Some(session) = self.session(profiler) else {
            return ZoneScope::inactive(self.recording.clone());
        };
        let Some(start) = profiler.begin_zone(session, zone) else {
            return ZoneScope::inactive(self.recording.clone());
        };
        // SAFETY: `start.pool` is a query pool of the device that owns the command buffer, and
        // `start.begin` is the begin query `begin_zone` reserved for this Zone, which it keeps
        // inside the pool's capacity. The command buffer is still recording, because a Resolver
        // lives inside the recording it names.
        unsafe {
            self.device.cmd_write_timestamp2(
                self.recording.command_buffer(),
                vk::PipelineStageFlags2::ALL_COMMANDS,
                start.pool,
                start.begin,
            );
        }
        let end_query = start.begin + 1;
        self.recording
            .open_zone(start.pool, end_query, start.tracy.clone());
        ZoneScope::new(self.recording.clone(), start.pool, end_query, start.tracy)
    }

    /// Groups the work recorded after this call under `name` in a graphics debugger.
    ///
    /// The returned [`Label`] ends the group when it drops. The Label does nothing unless the
    /// Vulkan Instance was opened with debug reporting.
    ///
    /// # Panics
    ///
    /// Panics when `name` holds a nul byte.
    pub fn label(&self, name: &str) -> Label<'a> {
        if self.recording.debug_utils().is_none() {
            return Label::inactive();
        }
        Label::new(self.recording.clone(), name)
    }

    /// The Session this recording holds for `profiler`, opened when it holds none yet.
    fn session(&self, profiler: &Profiler) -> Option<usize> {
        if let Some(session) = self.recording.session_for(profiler) {
            return Some(session);
        }
        let session = profiler.begin_session()?;
        self.recording.add_session(profiler, session);
        Some(session)
    }

    /// The Vulkan device the objects this Resolver hands out belong to.
    ///
    /// A caller passes it to every `vkCmd*` call it records, because each object it looked up
    /// was created on this device.
    pub fn device(&self) -> &ash::Device {
        self.device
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
