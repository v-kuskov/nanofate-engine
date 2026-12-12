// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;

use crate::{
    BackendError,
    vulkan::{GraphicsDevice, wrapper::ComputePipelineWrapper},
};

use super::{
    CompiledPipeline, ComputePipeline, ComputePipelineHandle, Shader, ShaderModule,
    take_set_layouts,
};

/// SPIR-V code for a compute Pipeline.
///
/// The code has to define the `main` entry point and its Workgroup Size; a shader without a
/// declared Workgroup Size is rejected when the Pipeline is created.
///
/// # Examples
///
/// ```no_run
/// use backend::ComputeShader;
///
/// let spirv = std::fs::read("shaders/cull.comp.spv").unwrap();
/// let shader = ComputeShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ComputeShader<'a> {
    inner: Shader<'a>,
}

impl<'a> ComputeShader<'a> {
    /// Wraps SPIR-V code for a compute Pipeline.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::COMPUTE,
            },
        }
    }
}

impl GraphicsDevice {
    /// Compiles a compute Pipeline from one shader.
    ///
    /// The Descriptor sets are reflected from the SPIR-V, and the Workgroup Size the shader declares
    /// is kept so a Dispatch can round its grid up to whole workgroups.
    ///
    /// # Errors
    ///
    /// [`BackendError::ReflectionError`] when the shader cannot be reflected, and the errors of
    /// pipeline creation: [`BackendError::OutOfDeviceMemory`], [`BackendError::TooManyObjects`],
    /// [`BackendError::ValidationFailed`], [`BackendError::InitializationFailed`].
    ///
    /// # Panics
    ///
    /// When the shader declares no Workgroup Size, when its code is not a whole number of SPIR-V
    /// words, or when reflection finds push constants, more than four Descriptor sets, or a bindless
    /// binding that is not a single highest unbounded one.
    pub fn create_compute_pipeline(
        &self,
        shader: ComputeShader,
    ) -> Result<ComputePipelineHandle, BackendError> {
        let compute = shader.inner;
        let reflected = CompiledPipeline::reflect(&[compute])?;
        let workgroup_size = reflected
            .workgroup_size
            .expect("compute shader does not declare a workgroup size");
        let (layout, set_layouts) = CompiledPipeline::create_pipeline_layout(
            self.raw(),
            self.bindless_descriptor_set_layout,
            reflected,
        )?;
        let module = ShaderModule::new(self.raw(), compute.code)?;

        let entry = c"main";
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(*module)
            .name(entry);
        let create_info = vk::ComputePipelineCreateInfo::default()
            .stage(stage)
            .layout(*layout);

        let pipeline = ComputePipelineWrapper::new(self.raw(), create_info)?;
        Ok(self
            .pools
            .write()
            .compute_pipelines
            .insert(ComputePipeline {
                inner: CompiledPipeline {
                    pipeline: pipeline.take(),
                    layout: layout.take(),
                    set_layouts: take_set_layouts(set_layouts),
                },
                workgroup_size: [
                    workgroup_size[0] as _,
                    workgroup_size[1] as _,
                    workgroup_size[2] as _,
                ],
            }))
    }

    /// Destroys a compute Pipeline through Deferred Destruction.
    ///
    /// The Pipeline, its Pipeline Layout, and its Descriptor set layouts are freed once the Gpu has
    /// finished the work that could use them. An invalid handle is ignored.
    pub fn destroy_compute_pipeline(&self, handle: ComputePipelineHandle) {
        self.compute_pipelines_to_destroy.lock().insert(handle);
    }
}
