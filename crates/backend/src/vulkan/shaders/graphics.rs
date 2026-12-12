// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;

use crate::{
    BackendError,
    vulkan::{GraphicsDevice, format::Format, wrapper::RasterPipelineWrapper},
};

use super::{
    CompiledPipeline, GraphicsPipelineHandle, MeshPipeline, MeshPipelineHandle, RasterPipeline,
    Shader, ShaderModule, shader_stage, take_set_layouts,
};

/// How the vertices of a Draw Call are assembled into primitives.
///
/// The set covers the assemblies the raster Pipeline can consume; the adjacency and patch
/// assemblies need a geometry or tessellation stage, which the renderer does not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Topology {
    /// One point per vertex.
    PointList,
    /// One line per pair of vertices.
    LineList,
    /// A line joining every vertex to the next one.
    LineStrip,
    /// One triangle per triple of vertices.
    TriangleList,
    /// A triangle joining every vertex to the two before it.
    TriangleStrip,
    /// A triangle joining every vertex to the first one and the one before it.
    TriangleFan,
}

impl Topology {
    pub(crate) fn to_vk(self) -> vk::PrimitiveTopology {
        match self {
            Self::PointList => vk::PrimitiveTopology::POINT_LIST,
            Self::LineList => vk::PrimitiveTopology::LINE_LIST,
            Self::LineStrip => vk::PrimitiveTopology::LINE_STRIP,
            Self::TriangleList => vk::PrimitiveTopology::TRIANGLE_LIST,
            Self::TriangleStrip => vk::PrimitiveTopology::TRIANGLE_STRIP,
            Self::TriangleFan => vk::PrimitiveTopology::TRIANGLE_FAN,
        }
    }
}

/// Which faces of a primitive are culled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CullMode {
    /// No faces are culled.
    None,
    /// Front faces are culled.
    Front,
    /// Back faces are culled.
    Back,
}

impl CullMode {
    pub(crate) fn to_vk(self) -> vk::CullModeFlags {
        match self {
            Self::None => vk::CullModeFlags::NONE,
            Self::Front => vk::CullModeFlags::FRONT,
            Self::Back => vk::CullModeFlags::BACK,
        }
    }
}

/// How the depth of a fragment is compared with the depth Attachment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CompareOp {
    /// No fragment passes.
    Never,
    /// Passes when the fragment depth is less than the Attachment depth.
    Less,
    /// Passes when the fragment depth equals the Attachment depth.
    Equal,
    /// Passes when the fragment depth is less than or equal to the Attachment depth.
    LessOrEqual,
    /// Passes when the fragment depth is greater than the Attachment depth.
    Greater,
    /// Passes when the fragment depth differs from the Attachment depth.
    NotEqual,
    /// Passes when the fragment depth is greater than or equal to the Attachment depth.
    GreaterOrEqual,
    /// Every fragment passes.
    Always,
}

impl CompareOp {
    pub(crate) fn to_vk(self) -> vk::CompareOp {
        match self {
            Self::Never => vk::CompareOp::NEVER,
            Self::Less => vk::CompareOp::LESS,
            Self::Equal => vk::CompareOp::EQUAL,
            Self::LessOrEqual => vk::CompareOp::LESS_OR_EQUAL,
            Self::Greater => vk::CompareOp::GREATER,
            Self::NotEqual => vk::CompareOp::NOT_EQUAL,
            Self::GreaterOrEqual => vk::CompareOp::GREATER_OR_EQUAL,
            Self::Always => vk::CompareOp::ALWAYS,
        }
    }
}

/// A factor a blend multiplies a drawn or an Attachment value by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BlendFactor {
    /// Multiplies by zero.
    Zero,
    /// Multiplies by one, keeping the value unchanged.
    One,
    /// Multiplies by the source alpha.
    SrcAlpha,
    /// Multiplies by one minus the source alpha.
    OneMinusSrcAlpha,
    /// Multiplies by the destination alpha.
    DstAlpha,
    /// Multiplies by one minus the destination alpha.
    OneMinusDstAlpha,
    /// Multiplies by the source color.
    SrcColor,
    /// Multiplies by one minus the source color.
    OneMinusSrcColor,
    /// Multiplies by the destination color.
    DstColor,
    /// Multiplies by one minus the destination color.
    OneMinusDstColor,
    /// Multiplies by the smaller of the source alpha and one minus the destination alpha.
    SrcAlphaSaturate,
}

impl BlendFactor {
    pub(crate) fn to_vk(self) -> vk::BlendFactor {
        match self {
            Self::Zero => vk::BlendFactor::ZERO,
            Self::One => vk::BlendFactor::ONE,
            Self::SrcAlpha => vk::BlendFactor::SRC_ALPHA,
            Self::OneMinusSrcAlpha => vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            Self::DstAlpha => vk::BlendFactor::DST_ALPHA,
            Self::OneMinusDstAlpha => vk::BlendFactor::ONE_MINUS_DST_ALPHA,
            Self::SrcColor => vk::BlendFactor::SRC_COLOR,
            Self::OneMinusSrcColor => vk::BlendFactor::ONE_MINUS_SRC_COLOR,
            Self::DstColor => vk::BlendFactor::DST_COLOR,
            Self::OneMinusDstColor => vk::BlendFactor::ONE_MINUS_DST_COLOR,
            Self::SrcAlphaSaturate => vk::BlendFactor::SRC_ALPHA_SATURATE,
        }
    }
}

/// How two weighted blend values are combined.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BlendOp {
    /// Adds them.
    Add,
    /// Subtracts the destination from the source.
    Subtract,
    /// Subtracts the source from the destination.
    ReverseSubtract,
    /// Keeps the smaller of the two.
    Min,
    /// Keeps the larger of the two.
    Max,
}

impl BlendOp {
    pub(crate) fn to_vk(self) -> vk::BlendOp {
        match self {
            Self::Add => vk::BlendOp::ADD,
            Self::Subtract => vk::BlendOp::SUBTRACT,
            Self::ReverseSubtract => vk::BlendOp::REVERSE_SUBTRACT,
            Self::Min => vk::BlendOp::MIN,
            Self::Max => vk::BlendOp::MAX,
        }
    }
}

/// The Attachment Formats a raster Pipeline is compiled to render into.
///
/// The formats have to agree with the Attachments of the Render Pass the Pipeline is used in, and
/// an empty declaration is rejected unless it names a depth format.
///
/// # Examples
///
/// ```no_run
/// use backend::{AttachmentFormatsDecl, Format};
///
/// let formats = AttachmentFormatsDecl {
///     color: &[Format::R8G8B8A8Srgb],
///     depth: Some(Format::Depth32Float),
/// };
/// # let _ = formats;
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AttachmentFormatsDecl<'a> {
    /// The color formats, in attachment index order.
    pub color: &'a [Format],
    /// The depth format, when the Pipeline renders depth.
    pub depth: Option<Format>,
}

/// How a drawn fragment combines with the Attachment: the source and destination factors and the
/// operation that joins them.
///
/// One of these is used for color and one for alpha, see [`RasterPipelineDecl::blend`].
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct PipelineBlendDecl {
    /// The factor the drawn fragment's value is multiplied by.
    pub src: BlendFactor,
    /// The factor the Attachment's value is multiplied by.
    pub dst: BlendFactor,
    /// The operation that combines the two weighted values.
    pub op: BlendOp,
}

impl PipelineBlendDecl {
    /// Declares a blend multiplying by `src` and `dst` and combining the results with `op`.
    #[must_use]
    pub fn new(src: BlendFactor, dst: BlendFactor, op: BlendOp) -> Self {
        Self { src, dst, op }
    }

    /// Declares source-alpha blending: the fragment is mixed over the Attachment by its alpha.
    #[must_use]
    pub fn blend() -> Self {
        Self::new(
            BlendFactor::SrcAlpha,
            BlendFactor::OneMinusSrcAlpha,
            BlendOp::Add,
        )
    }

    /// Declares additive blending: the fragment is added to the Attachment.
    #[must_use]
    pub fn additive() -> Self {
        Self::new(BlendFactor::One, BlendFactor::One, BlendOp::Add)
    }

    /// Declares premultiplied-alpha blending: the fragment is added over the Attachment as color
    /// that already carries its alpha.
    #[must_use]
    pub fn premultiplied() -> Self {
        Self::new(
            BlendFactor::One,
            BlendFactor::OneMinusSrcAlpha,
            BlendOp::Add,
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
/// use backend::{AttachmentFormatsDecl, Format, RasterPipelineDecl};
///
/// let decl = RasterPipelineDecl::new(AttachmentFormatsDecl {
///     color: &[Format::R8G8B8A8Srgb],
///     depth: Some(Format::Depth32Float),
/// })
/// .alpha_blend()
/// .cull_back()
/// .name("forward");
/// # let _ = decl;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RasterPipelineDecl<'a> {
    /// How the vertices of a Draw Call are assembled into primitives.
    pub topology: Topology,
    /// The Attachment Formats the Pipeline is compiled to render into.
    pub formats: AttachmentFormatsDecl<'a>,
    /// The color and alpha blending, when fragments blend with the Attachment instead of
    /// replacing it.
    pub blend: Option<(PipelineBlendDecl, PipelineBlendDecl)>,
    /// Which faces are culled.
    pub cull: CullMode,
    /// The depth comparison, or `None` to disable the depth test.
    pub depth_test: Option<CompareOp>,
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
            topology: Topology::TriangleList,
            formats,
            blend: None,
            cull: CullMode::Front,
            depth_test: Some(CompareOp::LessOrEqual),
            depth_write: true,
            name: None,
        }
    }

    /// Sets how vertices are assembled into primitives.
    #[must_use]
    pub fn topology(mut self, topology: Topology) -> Self {
        self.topology = topology;
        self
    }

    /// Sets which faces are culled.
    #[must_use]
    pub fn cull(mut self, cull: CullMode) -> Self {
        self.cull = cull;
        self
    }

    /// Sets the depth comparison, or `None` to disable the depth test.
    #[must_use]
    pub fn depth_test(mut self, compare: Option<CompareOp>) -> Self {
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
            BlendFactor::One,
            BlendFactor::OneMinusSrcAlpha,
            BlendOp::Add,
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
        self.cull(CullMode::None)
    }

    /// Culls back faces.
    #[must_use]
    pub fn cull_back(self) -> Self {
        self.cull(CullMode::Back)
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
        Ok(self
            .pools
            .write()
            .graphics_pipelines
            .insert(RasterPipeline { inner }))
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
        Ok(self
            .pools
            .write()
            .mesh_pipelines
            .insert(MeshPipeline { inner }))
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
            vk::PipelineInputAssemblyStateCreateInfo::default().topology(decl.topology.to_vk());
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let rasterization = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(decl.cull.to_vk())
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
            .depth_compare_op(
                decl.depth_test
                    .map_or(vk::CompareOp::ALWAYS, CompareOp::to_vk),
            );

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
                        .src_color_blend_factor(color.src.to_vk())
                        .dst_color_blend_factor(color.dst.to_vk())
                        .color_blend_op(color.op.to_vk())
                        .src_alpha_blend_factor(alpha.src.to_vk())
                        .dst_alpha_blend_factor(alpha.dst.to_vk())
                        .alpha_blend_op(alpha.op.to_vk());
                }
                attachment
            })
            .collect::<Vec<_>>();
        let color_blend =
            vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachments);

        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);

        let color_formats = decl
            .formats
            .color
            .iter()
            .map(|format| format.to_vk())
            .collect::<Vec<_>>();
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&color_formats)
            .depth_attachment_format(
                decl.formats
                    .depth
                    .map_or(vk::Format::UNDEFINED, Format::to_vk),
            );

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
