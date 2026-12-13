// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;
use parking_lot::RwLockReadGuard;

use crate::{
    AccelerationStructureHandle, BackendError, BufferHandle, ComputePipelineHandle, DeviceAddress,
    Format, GraphicsPipelineHandle, ImageHandle, ImageSize, MeshPipelineHandle,
    RayTracingPipelineHandle, ResourcePools, ShaderBindingTable, vulkan::image::ImageViewDecl,
};

pub struct Resolver<'a> {
    pub(crate) device: &'a ash::Device,
    pub(crate) pools: RwLockReadGuard<'a, ResourcePools>,
    pub(crate) resource_table: vk::DescriptorSet,
}

impl<'a> Resolver<'a> {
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
