// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;

use crate::{
    BackendError,
    vulkan::{GraphicsDevice, wrapper::RasterPipelineWrapper},
};

use super::{
    CompiledPipeline, GraphicsPipelineHandle, MeshPipeline, MeshPipelineHandle, RasterPipeline,
    Shader, ShaderModule, shader_stage, take_set_layouts,
};

/// The Attachment Formats a raster Pipeline is compiled to render into.
///
/// The formats have to agree with the Attachments of the Render Pass the Pipeline is used in, and
/// an empty declaration is rejected unless it names a depth format.
///
/// # Examples
///
/// ```no_run
/// use backend::{AttachmentFormatsDecl, vk};
///
/// let formats = AttachmentFormatsDecl {
///     color: &[vk::Format::R8G8B8A8_SRGB],
///     depth: Some(vk::Format::D32_SFLOAT),
/// };
/// # let _ = formats;
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AttachmentFormatsDecl<'a> {
    /// The color formats, in attachment index order.
    pub color: &'a [vk::Format],
    /// The depth format, when the Pipeline renders depth.
    pub depth: Option<vk::Format>,
}

/// How a drawn fragment combines with the Attachment: the source and destination factors and the
/// operation that joins them.
///
/// One of these is used for color and one for alpha, see [`RasterPipelineDecl::blend`].
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct PipelineBlendDecl {
    /// The factor the drawn fragment's value is multiplied by.
    pub src: vk::BlendFactor,
    /// The factor the Attachment's value is multiplied by.
    pub dst: vk::BlendFactor,
    /// The operation that combines the two weighted values.
    pub op: vk::BlendOp,
}

impl PipelineBlendDecl {
    /// Declares a blend multiplying by `src` and `dst` and combining the results with `op`.
    #[must_use]
    pub fn new(src: vk::BlendFactor, dst: vk::BlendFactor, op: vk::BlendOp) -> Self {
        Self { src, dst, op }
    }

    /// Declares source-alpha blending: the fragment is mixed over the Attachment by its alpha.
    #[must_use]
    pub fn blend() -> Self {
        Self::new(
            vk::BlendFactor::SRC_ALPHA,
            vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            vk::BlendOp::ADD,
        )
    }

    /// Declares additive blending: the fragment is added to the Attachment.
    #[must_use]
    pub fn additive() -> Self {
        Self::new(vk::BlendFactor::ONE, vk::BlendFactor::ONE, vk::BlendOp::ADD)
    }

    /// Declares premultiplied-alpha blending: the fragment is added over the Attachment as color
    /// that already carries its alpha.
    #[must_use]
    pub fn premultiplied() -> Self {
        Self::new(
            vk::BlendFactor::ONE,
            vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            vk::BlendOp::ADD,
        )
    }
}

/// The fixed-function state a raster Pipeline is compiled with.
///
/// The defaults are triangle list topology, front-face culling, and depth test with write using
/// `LESS_OR_EQUAL`; the Attachment Formats have to agree with the Render Pass the Pipeline is used
/// in. Viewport and scissor stay dynamic, so the same Pipeline draws at any size.
///
/// # Examples
///
/// ```no_run
/// use backend::{AttachmentFormatsDecl, RasterPipelineDecl, vk};
///
/// let decl = RasterPipelineDecl::new(AttachmentFormatsDecl {
///     color: &[vk::Format::R8G8B8A8_SRGB],
///     depth: Some(vk::Format::D32_SFLOAT),
/// })
/// .alpha_blend()
/// .cull_back()
/// .name("forward");
/// # let _ = decl;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RasterPipelineDecl<'a> {
    /// How the vertices of a Draw Call are assembled into primitives.
    pub topology: vk::PrimitiveTopology,
    /// The Attachment Formats the Pipeline is compiled to render into.
    pub formats: AttachmentFormatsDecl<'a>,
    /// The color and alpha blending, when fragments blend with the Attachment instead of
    /// replacing it.
    pub blend: Option<(PipelineBlendDecl, PipelineBlendDecl)>,
    /// Which faces are culled.
    pub cull: vk::CullModeFlags,
    /// The depth comparison, or `None` to disable the depth test.
    pub depth_test: Option<vk::CompareOp>,
    /// Whether the Pipeline writes the depth of a fragment that passes the depth test.
    pub depth_write: bool,
    /// The name the Pipeline shows up under in debugging tools and captures.
    pub name: Option<&'a str>,
}

impl<'a> RasterPipelineDecl<'a> {
    /// Declares a raster Pipeline rendering into `formats`, with the default state.
    #[must_use]
    pub fn new(formats: AttachmentFormatsDecl<'a>) -> Self {
        Self {
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            formats,
            blend: None,
            cull: vk::CullModeFlags::FRONT,
            depth_test: Some(vk::CompareOp::LESS_OR_EQUAL),
            depth_write: true,
            name: None,
        }
    }

    /// Sets how vertices are assembled into primitives.
    #[must_use]
    pub fn topology(mut self, topology: vk::PrimitiveTopology) -> Self {
        self.topology = topology;
        self
    }

    /// Sets which faces are culled.
    #[must_use]
    pub fn cull(mut self, cull: vk::CullModeFlags) -> Self {
        self.cull = cull;
        self
    }

    /// Sets the depth comparison, or `None` to disable the depth test.
    #[must_use]
    pub fn depth_test(mut self, compare: Option<vk::CompareOp>) -> Self {
        self.depth_test = compare;
        self
    }

    /// Sets whether fragments that pass the depth test write their depth.
    #[must_use]
    pub fn depth_write(mut self, write: bool) -> Self {
        self.depth_write = write;
        self
    }

    /// Names the Pipeline, so debugging tools and captures show it by name.
    #[must_use]
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    /// Sets color and alpha blending, each with its own factors and operation.
    #[must_use]
    pub fn blend(mut self, color: PipelineBlendDecl, alpha: PipelineBlendDecl) -> Self {
        self.blend = Some((color, alpha));
        self
    }

    /// Sets source-alpha blending for color and premultiplied blending for alpha.
    #[must_use]
    pub fn alpha_blend(mut self) -> Self {
        let alpha = PipelineBlendDecl::new(
            vk::BlendFactor::ONE,
            vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            vk::BlendOp::ADD,
        );
        self.blend = Some((PipelineBlendDecl::blend(), alpha));
        self
    }

    /// Sets additive blending for color and alpha.
    #[must_use]
    pub fn additive_blend(mut self) -> Self {
        self.blend = Some((PipelineBlendDecl::additive(), PipelineBlendDecl::additive()));
        self
    }

    /// Sets premultiplied-alpha blending for color and alpha.
    #[must_use]
    pub fn premultiplied_blend(mut self) -> Self {
        self.blend = Some((
            PipelineBlendDecl::premultiplied(),
            PipelineBlendDecl::premultiplied(),
        ));
        self
    }

    /// Culls no faces.
    #[must_use]
    pub fn cull_none(self) -> Self {
        self.cull(vk::CullModeFlags::NONE)
    }

    /// Culls back faces.
    #[must_use]
    pub fn cull_back(self) -> Self {
        self.cull(vk::CullModeFlags::BACK)
    }
}

/// SPIR-V code for the vertex stage of a raster Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::VertexShader;
///
/// let spirv = std::fs::read("shaders/forward.vert.spv").unwrap();
/// let shader = VertexShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct VertexShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for the fragment stage of a raster Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::FragmentShader;
///
/// let spirv = std::fs::read("shaders/forward.frag.spv").unwrap();
/// let shader = FragmentShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct FragmentShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for the task stage of a raster Pipeline built from Mesh Shaders.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::TaskShader;
///
/// let spirv = std::fs::read("shaders/cull.task.spv").unwrap();
/// let shader = TaskShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct TaskShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for the mesh stage of a raster Pipeline built from Mesh Shaders.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::MeshShader;
///
/// let spirv = std::fs::read("shaders/terrain.mesh.spv").unwrap();
/// let shader = MeshShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct MeshShader<'a> {
    inner: Shader<'a>,
}

impl<'a> VertexShader<'a> {
    /// Wraps SPIR-V code for the vertex stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::VERTEX,
            },
        }
    }
}

impl<'a> FragmentShader<'a> {
    /// Wraps SPIR-V code for the fragment stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::FRAGMENT,
            },
        }
    }
}

impl<'a> TaskShader<'a> {
    /// Wraps SPIR-V code for the task stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::TASK_EXT,
            },
        }
    }
}

impl<'a> MeshShader<'a> {
    /// Wraps SPIR-V code for the mesh stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::MESH_EXT,
            },
        }
    }
}

impl GraphicsDevice {
    /// Compiles a raster Pipeline from a vertex and a fragment shader.
    ///
    /// The Descriptor sets are reflected from the SPIR-V of both stages and merged into one Pipeline
    /// Layout: set 0 is the bindless Resource Table, later sets take push Descriptors. Viewport and
    /// scissor are dynamic state, so the Pipeline draws into any extent.
    ///
    /// # Errors
    ///
    /// [`BackendError::ReflectionError`] when a shader cannot be reflected, and the errors of
    /// pipeline creation: [`BackendError::OutOfDeviceMemory`], [`BackendError::TooManyObjects`],
    /// [`BackendError::ValidationFailed`], [`BackendError::InitializationFailed`].
    ///
    /// # Panics
    ///
    /// When the Attachment Formats contradict the state: no color and no depth format, blending
    /// without a color format, or depth test or depth write without a depth format. Also when a
    /// shader's code is not a whole number of SPIR-V words, declares push constants, uses more than
    /// four Descriptor sets, or declares a bindless binding that is not a single highest unbounded
    /// one.
    pub fn create_graphics_pipeline(
        &self,
        vertex_shader: VertexShader,
        fragment_shader: FragmentShader,
        decl: RasterPipelineDecl,
    ) -> Result<GraphicsPipelineHandle, BackendError> {
        let vertex = vertex_shader.inner;
        let fragment = fragment_shader.inner;
        let vertex_module = ShaderModule::new(self.raw(), vertex.code)?;
        let fragment_module = ShaderModule::new(self.raw(), fragment.code)?;
        let stages = [
            shader_stage(*vertex_module, vertex),
            shader_stage(*fragment_module, fragment),
        ];
        let inner = self.compile_raster_pipeline(&[vertex, fragment], &stages, decl, true)?;
        self.pools
            .write()
            .graphics_pipelines
            .insert(RasterPipeline { inner })
            .map_err(|pipeline| {
                pipeline.inner.dispose_refused(self);
                BackendError::TooManyObjects
            })
    }

    /// Compiles a raster Pipeline from an optional task shader, a mesh shader and a fragment shader.
    ///
    /// Mesh shaders assemble their own primitives, so the Pipeline has no vertex input and
    /// [`RasterPipelineDecl::topology`] does not apply to it. The Descriptor sets, the Attachment
    /// Formats, the blend, cull and depth state, and the dynamic Viewport and scissor behave as for
    /// a vertex Pipeline. The handle names a mesh Pipeline, so a Draw Call that reads vertices
    /// cannot be recorded with it.
    ///
    /// # Errors
    ///
    /// [`BackendError::ReflectionError`] when a shader cannot be reflected, and the errors of
    /// pipeline creation: [`BackendError::OutOfDeviceMemory`], [`BackendError::TooManyObjects`],
    /// [`BackendError::ValidationFailed`], [`BackendError::InitializationFailed`].
    ///
    /// # Panics
    ///
    /// When the Attachment Formats contradict the state: no color and no depth format, blending
    /// without a color format, or depth test or depth write without a depth format. Also when a
    /// shader's code is not a whole number of SPIR-V words, declares push constants, uses more than
    /// four Descriptor sets, or declares a bindless binding that is not a single highest unbounded
    /// one.
    pub fn create_mesh_pipeline(
        &self,
        task_shader: Option<TaskShader>,
        mesh_shader: MeshShader,
        fragment_shader: FragmentShader,
        decl: RasterPipelineDecl,
    ) -> Result<MeshPipelineHandle, BackendError> {
        let task = task_shader.map(|shader| shader.inner);
        let mesh = mesh_shader.inner;
        let fragment = fragment_shader.inner;
        let mut modules = Vec::new();
        let mut shaders = Vec::new();
        if let Some(task) = task {
            modules.push(ShaderModule::new(self.raw(), task.code)?);
            shaders.push(task);
        }
        modules.push(ShaderModule::new(self.raw(), mesh.code)?);
        shaders.push(mesh);
        modules.push(ShaderModule::new(self.raw(), fragment.code)?);
        shaders.push(fragment);
        let stages = modules
            .iter()
            .zip(&shaders)
            .map(|(module, shader)| shader_stage(**module, *shader))
            .collect::<Vec<_>>();
        let inner = self.compile_raster_pipeline(&shaders, &stages, decl, false)?;
        self.pools
            .write()
            .mesh_pipelines
            .insert(MeshPipeline { inner })
            .map_err(|pipeline| {
                pipeline.inner.dispose_refused(self);
                BackendError::TooManyObjects
            })
    }

    fn compile_raster_pipeline(
        &self,
        shaders: &[Shader],
        stages: &[vk::PipelineShaderStageCreateInfo],
        decl: RasterPipelineDecl,
        vertex_input: bool,
    ) -> Result<CompiledPipeline, BackendError> {
        let reflected = CompiledPipeline::reflect(shaders)?;
        let (layout, set_layouts) = CompiledPipeline::create_pipeline_layout(
            self.raw(),
            self.bindless_descriptor_set_layout,
            reflected,
        )?;
        let vertex_input_state = vk::PipelineVertexInputStateCreateInfo::default();
        let input_assembly =
            vk::PipelineInputAssemblyStateCreateInfo::default().topology(decl.topology);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let rasterization = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(decl.cull)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);

        assert!(
            !decl.formats.color.is_empty() || decl.formats.depth.is_some(),
            "pipeline requires at least one color or depth attachment format"
        );
        assert!(
            decl.blend.is_none() || !decl.formats.color.is_empty(),
            "blend state requires a color attachment format"
        );
        let has_depth = decl.formats.depth.is_some();
        assert!(
            has_depth || decl.depth_test.is_none(),
            "depth test requires a depth attachment format"
        );
        assert!(
            has_depth || !decl.depth_write,
            "depth write requires a depth attachment format"
        );
        let depth_stencil = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(decl.depth_test.is_some())
            .depth_write_enable(decl.depth_write)
            .depth_compare_op(decl.depth_test.unwrap_or(vk::CompareOp::ALWAYS));

        let blend_attachments = decl
            .formats
            .color
            .iter()
            .map(|_| {
                let mut attachment = vk::PipelineColorBlendAttachmentState::default()
                    .color_write_mask(vk::ColorComponentFlags::RGBA);
                if let Some((color, alpha)) = decl.blend {
                    attachment = attachment
                        .blend_enable(true)
                        .src_color_blend_factor(color.src)
                        .dst_color_blend_factor(color.dst)
                        .color_blend_op(color.op)
                        .src_alpha_blend_factor(alpha.src)
                        .dst_alpha_blend_factor(alpha.dst)
                        .alpha_blend_op(alpha.op);
                }
                attachment
            })
            .collect::<Vec<_>>();
        let color_blend =
            vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachments);

        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);

        let color_formats = decl.formats.color;
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(color_formats)
            .depth_attachment_format(decl.formats.depth.unwrap_or(vk::Format::UNDEFINED));

        let mut create_info = vk::GraphicsPipelineCreateInfo::default()
            .stages(stages)
            .viewport_state(&viewport)
            .rasterization_state(&rasterization)
            .multisample_state(&multisample)
            .depth_stencil_state(&depth_stencil)
            .color_blend_state(&color_blend)
            .dynamic_state(&dynamic)
            .layout(*layout)
            .render_pass(vk::RenderPass::null())
            .push_next(&mut rendering);
        if vertex_input {
            create_info = create_info
                .vertex_input_state(&vertex_input_state)
                .input_assembly_state(&input_assembly);
        }

        let pipeline = RasterPipelineWrapper::new(self.raw(), create_info)?;
        if let Some(name) = decl.name {
            self.set_name(*pipeline, name);
        }
        Ok(CompiledPipeline {
            pipeline: pipeline.take(),
            layout: layout.take(),
            set_layouts: take_set_layouts(set_layouts),
        })
    }

    /// Destroys a raster Pipeline through Deferred Destruction.
    ///
    /// The Pipeline, its Pipeline Layout, and its Descriptor set layouts are freed once the Gpu has
    /// finished the work that could use them. An invalid handle is ignored.
    pub fn destroy_graphics_pipeline(&self, handle: GraphicsPipelineHandle) {
        self.graphics_pipelines_to_destroy.lock().insert(handle);
    }

    /// Destroys a mesh Pipeline through Deferred Destruction.
    ///
    /// The Pipeline, its Pipeline Layout, and its Descriptor set layouts are freed once the Gpu has
    /// finished the work that could use them. An invalid handle is ignored.
    pub fn destroy_mesh_pipeline(&self, handle: MeshPipelineHandle) {
        self.mesh_pipelines_to_destroy.lock().insert(handle);
    }
}
