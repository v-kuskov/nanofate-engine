// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use ash::vk;
use parking_lot::RwLockReadGuard;

use crate::{
    AccelerationStructureHandle, BackendError, BufferHandle, ComputePipelineHandle, DeviceAddress,
    Format, GraphicsPipelineHandle, ImageHandle, ImageSize, MeshPipelineHandle,
    RayTracingPipelineHandle, ResourcePools, ShaderBindingTable,
    vulkan::{
        image::ImageViewDecl,
        profiler::{Label, Profiler, Recording, ZoneHandle, ZoneScope},
    },
};

pub struct Resolver<'a> {
    pub(crate) device: &'a ash::Device,
    pub(crate) pools: RwLockReadGuard<'a, ResourcePools>,
    pub(crate) resource_table: vk::DescriptorSet,
    pub(crate) recording: Arc<Recording<'a>>,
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

    pub fn device(&self) -> &ash::Device {
        self.device
    }

    pub fn resource_table(&self) -> vk::DescriptorSet {
        self.resource_table
    }

    pub fn buffer(&self, handle: BufferHandle) -> Result<vk::Buffer, BackendError> {
        self.pools
            .buffers
            .get(handle)
            .copied()
            .ok_or(BackendError::InvalidBufferHandle(handle))
    }

    pub fn buffer_size(&self, handle: BufferHandle) -> Result<u32, BackendError> {
        Ok(self
            .pools
            .buffer_data
            .get(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?
            .size)
    }

    pub fn buffer_address(
        &self,
        handle: BufferHandle,
    ) -> Result<Option<DeviceAddress>, BackendError> {
        Ok(self
            .pools
            .buffer_data
            .get(handle)
            .ok_or(BackendError::InvalidBufferHandle(handle))?
            .address)
    }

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

    pub fn image(&self, handle: ImageHandle) -> Result<vk::Image, BackendError> {
        Ok(self
            .pools
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .image)
    }

    pub fn image_format(&self, handle: ImageHandle) -> Result<Format, BackendError> {
        Ok(self
            .pools
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .format)
    }

    pub fn image_size(&self, handle: ImageHandle) -> Result<ImageSize, BackendError> {
        Ok(self
            .pools
            .images
            .get(handle)
            .ok_or(BackendError::InvalidImageHandle(handle))?
            .size)
    }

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
