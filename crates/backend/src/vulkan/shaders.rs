use std::{
    collections::{HashMap, hash_map::Entry},
    ops::Deref,
};

use arrayvec::ArrayVec;
use ash::vk;
use byte_slice_cast::AsSliceOf;
use containers::{SparsePool, decl_handle};
use itertools::Itertools;

use crate::{
    BackendError,
    vulkan::{
        DeferredDestruction, GraphicsDevice,
        wrapper::{
            ComputePipelineWrapper, DescriptorSetLayoutWrapper, PipelineLayoutWrapper,
            RasterPipelineWrapper,
        },
    },
};

decl_handle!(
    /// Names a raster Pipeline living on the Gpu.
    ///
    /// The handle names a slot, so it cannot dangle: a Pipeline destroyed through
    /// [`GraphicsDevice::destroy_graphics_pipeline`] is freed by Deferred Destruction, and the handle names
    /// nothing once the slot is reused.
    pub struct GraphicsPipelineHandle
);
decl_handle!(
    /// Names a compute Pipeline living on the Gpu.
    ///
    /// The handle names a slot, so it cannot dangle: a Pipeline destroyed through
    /// [`GraphicsDevice::destroy_compute_pipeline`] is freed by Deferred Destruction, and the handle names
    /// nothing once the slot is reused.
    pub struct ComputePipelineHandle
);

pub(crate) type GraphicsPipelinePool = SparsePool<GraphicsPipelineHandle, RasterPipeline>;
pub(crate) type ComputePipelinePool = SparsePool<ComputePipelineHandle, ComputePipeline>;

const MAX_DESCRIPTOR_LAYOUTS: usize = 4;

pub(crate) struct CompiledPipeline {
    pub pipeline: vk::Pipeline,
    pub layout: vk::PipelineLayout,
    set_layouts: Vec<vk::DescriptorSetLayout>,
}

impl CompiledPipeline {
    pub(crate) fn dispose(self, deferred: &mut DeferredDestruction) {
        deferred.add_pipeline(self.pipeline, self.layout);
        for &set_layout in &self.set_layouts {
            deferred.add_set_layout(set_layout);
        }
    }
}

pub(crate) struct RasterPipeline {
    pub(crate) inner: CompiledPipeline,
}

pub(crate) struct ComputePipeline {
    pub(crate) inner: CompiledPipeline,
    workgroup_size: [u32; 3],
}

#[derive(Debug, Clone, Copy)]
struct Shader<'a> {
    code: &'a [u8],
    stage: vk::ShaderStageFlags,
}

impl Deref for RasterPipeline {
    type Target = CompiledPipeline;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl Deref for ComputePipeline {
    type Target = CompiledPipeline;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl ComputePipeline {
    pub(crate) fn workgroup_size(&self) -> [u32; 3] {
        self.workgroup_size
    }
}

#[derive(Debug, Clone, Copy)]
enum DescriptorCount {
    Count(usize),
    Unbounded,
}

impl From<rspirv_reflect::BindingCount> for DescriptorCount {
    fn from(value: rspirv_reflect::BindingCount) -> Self {
        match value {
            rspirv_reflect::BindingCount::One => Self::Count(1),
            rspirv_reflect::BindingCount::StaticSized(count) => Self::Count(count),
            rspirv_reflect::BindingCount::Unbounded => Self::Unbounded,
        }
    }
}

type ReflectedDescriptorSet = HashMap<usize, (vk::DescriptorType, DescriptorCount)>;

struct ReflectedShader {
    descriptor_sets: HashMap<usize, ReflectedDescriptorSet>,
    workgroup_size: Option<[usize; 3]>,
    stages: vk::ShaderStageFlags,
}

/// The Attachment Formats a raster Pipeline is compiled to render into.
///
/// The formats have to agree with the Attachments of the Render Pass the Pipeline is used in, and
/// an empty declaration is rejected unless it names a depth format.
///
/// # Examples
///
/// ```no_run
/// use backend::{vk, vulkan::AttachmentFormatsDecl};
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
/// use backend::{vk, vulkan::{AttachmentFormatsDecl, RasterPipelineDecl}};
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
    /// How the vertices of a DrawCall Call are assembled into primitives.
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

impl CompiledPipeline {
    fn reflect<'a>(shaders: &[Shader<'a>]) -> Result<ReflectedShader, BackendError> {
        let reflected: Vec<ReflectedShader> =
            shaders.iter().map(Self::reflect_shader).try_collect()?;
        Ok(Self::merge_reflected_shaders(reflected))
    }

    fn create_pipeline_layout(
        device: &ash::Device,
        shader: ReflectedShader,
    ) -> Result<(PipelineLayoutWrapper<'_>, Vec<vk::DescriptorSetLayout>), BackendError> {
        let layout_bindings = Self::descriptor_set_layouts(&shader);
        let mut layouts = ArrayVec::<DescriptorSetLayoutWrapper<'_>, MAX_DESCRIPTOR_LAYOUTS>::new();
        for (set_index, (bindings, binding_flags)) in layout_bindings.iter().enumerate() {
            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default()
                .binding_flags(binding_flags);
            let flags = if set_index == 0 {
                vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL
            } else {
                vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR
            };
            let create_info = vk::DescriptorSetLayoutCreateInfo::default()
                .flags(flags)
                .bindings(bindings)
                .push_next(&mut flags_info);
            layouts.push(DescriptorSetLayoutWrapper::new(device, &create_info)?);
        }
        let set_layouts: Vec<_> = layouts
            .into_iter()
            .map(DescriptorSetLayoutWrapper::take)
            .collect();
        let pipeline_layout = PipelineLayoutWrapper::new(
            device,
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&set_layouts),
        )?;
        Ok((pipeline_layout, set_layouts))
    }

    fn descriptor_set_layouts(
        shader: &ReflectedShader,
    ) -> ArrayVec<
        (
            Vec<vk::DescriptorSetLayoutBinding<'_>>,
            Vec<vk::DescriptorBindingFlags>,
        ),
        MAX_DESCRIPTOR_LAYOUTS,
    > {
        let Some(max_set) = shader.descriptor_sets.keys().copied().max() else {
            return ArrayVec::new();
        };
        assert!(
            max_set < MAX_DESCRIPTOR_LAYOUTS,
            "Descriptor set {max_set} exceeds the supported {MAX_DESCRIPTOR_LAYOUTS} sets"
        );
        (0..=max_set)
            .map(|set_index| {
                let mut entries = shader
                    .descriptor_sets
                    .get(&set_index)
                    .map(|set| set.iter().collect::<Vec<_>>())
                    .unwrap_or_default();
                entries.sort_unstable_by_key(|(binding, _)| *binding);
                let unbounded = entries
                    .iter()
                    .filter_map(|&(&binding, &(_, count))| {
                        matches!(count, DescriptorCount::Unbounded).then_some(binding)
                    })
                    .collect::<Vec<_>>();
                if set_index == 0 {
                    assert!(
                        unbounded.len() <= 1,
                        "Set 0 must have at most one unbounded binding"
                    );
                    if let Some(&binding) = unbounded.last() {
                        assert_eq!(
                            Some(binding),
                            entries.last().map(|(binding, _)| **binding),
                            "Unbounded binding must be the highest binding in set 0"
                        );
                    }
                } else {
                    assert!(
                        unbounded.is_empty(),
                        "Unbounded bindings are only allowed in set 0, found at set {set_index}"
                    );
                }
                let bindings = entries
                    .iter()
                    .map(|&(&binding, &(descriptor_type, count))| {
                        vk::DescriptorSetLayoutBinding::default()
                            .binding(u32::try_from(binding).expect("Binding index fits u32"))
                            .descriptor_type(descriptor_type)
                            .descriptor_count(match count {
                                DescriptorCount::Count(count) => {
                                    u32::try_from(count).expect("Descriptor count fits u32")
                                }
                                DescriptorCount::Unbounded => u32::MAX,
                            })
                            .stage_flags(shader.stages)
                    })
                    .collect();
                let binding_flags = entries
                    .iter()
                    .map(|&(_, &(descriptor_type, count))| {
                        if set_index != 0 {
                            return vk::DescriptorBindingFlags::empty();
                        }
                        let mut flags = vk::DescriptorBindingFlags::PARTIALLY_BOUND;
                        if matches!(
                            descriptor_type,
                            vk::DescriptorType::SAMPLED_IMAGE
                                | vk::DescriptorType::COMBINED_IMAGE_SAMPLER
                                | vk::DescriptorType::STORAGE_IMAGE
                        ) {
                            flags |= vk::DescriptorBindingFlags::UPDATE_AFTER_BIND;
                        }
                        if matches!(count, DescriptorCount::Unbounded) {
                            flags |= vk::DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT;
                        }
                        flags
                    })
                    .collect();
                (bindings, binding_flags)
            })
            .collect()
    }

    fn merge_reflected_shaders(
        reflected: impl IntoIterator<Item = ReflectedShader>,
    ) -> ReflectedShader {
        let mut descriptor_sets: HashMap<usize, ReflectedDescriptorSet> = HashMap::new();
        let mut workgroup_size = None;
        let mut stages = vk::ShaderStageFlags::empty();
        for shader in reflected {
            stages |= shader.stages;
            workgroup_size = workgroup_size.or(shader.workgroup_size);
            for (set_index, set) in shader.descriptor_sets {
                let merged = descriptor_sets.entry(set_index).or_default();
                for (binding, (ty, count)) in set {
                    match merged.entry(binding) {
                        Entry::Vacant(entry) => {
                            entry.insert((ty, count));
                        }
                        Entry::Occupied(mut entry) => {
                            let (merged_ty, merged_count) = *entry.get();
                            assert_eq!(
                                merged_ty, ty,
                                "Descriptor type mismatch at set {set_index}, binding {binding}"
                            );
                            let merged_count = match (merged_count, count) {
                                (DescriptorCount::Unbounded, _)
                                | (_, DescriptorCount::Unbounded) => DescriptorCount::Unbounded,
                                (DescriptorCount::Count(a), DescriptorCount::Count(b)) => {
                                    DescriptorCount::Count(a.max(b))
                                }
                            };
                            entry.insert((ty, merged_count));
                        }
                    }
                }
            }
        }
        ReflectedShader {
            descriptor_sets,
            workgroup_size,
            stages,
        }
    }

    fn reflect_shader<'a>(shader: &Shader<'a>) -> Result<ReflectedShader, BackendError> {
        let reflection = rspirv_reflect::Reflection::new_from_spirv(shader.code)?;
        assert!(
            reflection.get_push_constant_range()?.is_none(),
            "Push constants aren't supported"
        );
        let descriptor_sets = reflection
            .get_descriptor_sets()?
            .into_iter()
            .map(|(index, set)| {
                let reflected_descriptors = set
                    .into_iter()
                    .map(|(index, descriptor)| {
                        let ty = match descriptor.ty {
                            rspirv_reflect::DescriptorType::SAMPLER => vk::DescriptorType::SAMPLER,
                            rspirv_reflect::DescriptorType::COMBINED_IMAGE_SAMPLER => {
                                vk::DescriptorType::COMBINED_IMAGE_SAMPLER
                            }
                            rspirv_reflect::DescriptorType::SAMPLED_IMAGE => {
                                vk::DescriptorType::SAMPLED_IMAGE
                            }
                            rspirv_reflect::DescriptorType::STORAGE_IMAGE => {
                                vk::DescriptorType::STORAGE_IMAGE
                            }
                            rspirv_reflect::DescriptorType::UNIFORM_BUFFER => {
                                vk::DescriptorType::UNIFORM_BUFFER
                            }
                            rspirv_reflect::DescriptorType::STORAGE_BUFFER => {
                                vk::DescriptorType::STORAGE_BUFFER
                            }
                            _ => panic!(
                                "Descriptor set type {:?} ({})  at {} isn't supported",
                                descriptor.ty, descriptor.name, index
                            ),
                        };
                        (index as usize, (ty, descriptor.binding_count.into()))
                    })
                    .collect::<HashMap<_, _>>();
                (index as usize, reflected_descriptors)
            })
            .collect::<HashMap<_, _>>();
        let workgroup_size = reflection
            .get_compute_group_size()
            .map(|(a, b, c)| [a as usize, b as usize, c as usize]);
        Ok(ReflectedShader {
            descriptor_sets,
            workgroup_size,
            stages: shader.stage,
        })
    }
}

/// SPIR-V code for the vertex stage of a raster Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::VertexShader;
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
/// use backend::vulkan::FragmentShader;
///
/// let spirv = std::fs::read("shaders/forward.frag.spv").unwrap();
/// let shader = FragmentShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct FragmentShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for a compute Pipeline.
///
/// The code has to define the `main` entry point and its Workgroup Size; a shader without a
/// declared Workgroup Size is rejected when the Pipeline is created.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::ComputeShader;
///
/// let spirv = std::fs::read("shaders/cull.comp.spv").unwrap();
/// let shader = ComputeShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ComputeShader<'a> {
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

struct ShaderModule<'a> {
    device: &'a ash::Device,
    handle: vk::ShaderModule,
}

impl<'a> ShaderModule<'a> {
    fn new(device: &'a ash::Device, code: &[u8]) -> Result<Self, BackendError> {
        let info = vk::ShaderModuleCreateInfo::default().code(code.as_slice_of::<u32>().unwrap());
        let handle = unsafe { device.create_shader_module(&info, None) }?;
        Ok(Self { device, handle })
    }
}

impl Drop for ShaderModule<'_> {
    fn drop(&mut self) {
        unsafe { self.device.destroy_shader_module(self.handle, None) };
    }
}

impl Deref for ShaderModule<'_> {
    type Target = vk::ShaderModule;

    fn deref(&self) -> &Self::Target {
        &self.handle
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
        let reflected = CompiledPipeline::reflect(&[vertex, fragment])?;
        let (layout, set_layouts) =
            CompiledPipeline::create_pipeline_layout(self.raw(), reflected)?;
        let vertex_module = ShaderModule::new(self.raw(), vertex.code)?;
        let fragment_module = ShaderModule::new(self.raw(), fragment.code)?;

        let entry = c"main";
        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(*vertex_module)
                .name(entry),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(*fragment_module)
                .name(entry),
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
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

        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(decl.formats.color)
            .depth_attachment_format(decl.formats.depth.unwrap_or(vk::Format::UNDEFINED));

        let create_info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&input_assembly)
            .viewport_state(&viewport)
            .rasterization_state(&rasterization)
            .multisample_state(&multisample)
            .depth_stencil_state(&depth_stencil)
            .color_blend_state(&color_blend)
            .dynamic_state(&dynamic)
            .layout(*layout)
            .render_pass(vk::RenderPass::null())
            .push_next(&mut rendering);

        let pipeline = RasterPipelineWrapper::new(self.raw(), create_info)?;
        if let Some(name) = decl.name {
            self.set_name(*pipeline, name);
        }
        Ok(self.graphics_pipelines.write().insert(RasterPipeline {
            inner: CompiledPipeline {
                pipeline: pipeline.take(),
                layout: layout.take(),
                set_layouts,
            },
        }))
    }

    /// Destroys a raster Pipeline through Deferred Destruction.
    ///
    /// The Pipeline, its Pipeline Layout, and its Descriptor set layouts are freed once the Gpu has
    /// finished the work that could use them. An invalid handle is ignored.
    pub fn destroy_graphics_pipeline(&self, handle: GraphicsPipelineHandle) {
        self.graphics_pipelines_to_destroy.lock().insert(handle);
    }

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
        let (layout, set_layouts) =
            CompiledPipeline::create_pipeline_layout(self.raw(), reflected)?;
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
        Ok(self.compute_pipelines.write().insert(ComputePipeline {
            inner: CompiledPipeline {
                pipeline: pipeline.take(),
                layout: layout.take(),
                set_layouts,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor_set(
        bindings: &[(usize, vk::DescriptorType, DescriptorCount)],
    ) -> ReflectedDescriptorSet {
        bindings
            .iter()
            .map(|&(binding, ty, count)| (binding, (ty, count)))
            .collect()
    }

    fn shader(
        descriptor_sets: &[(usize, ReflectedDescriptorSet)],
        workgroup_size: Option<[usize; 3]>,
        stages: vk::ShaderStageFlags,
    ) -> ReflectedShader {
        ReflectedShader {
            descriptor_sets: descriptor_sets
                .iter()
                .map(|(index, set)| (*index, set.clone()))
                .collect(),
            workgroup_size,
            stages,
        }
    }

    #[test]
    fn merge_single_shader_is_identity() {
        let shader = shader(
            &[(
                0,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    DescriptorCount::Unbounded,
                )]),
            )],
            Some([8, 4, 1]),
            vk::ShaderStageFlags::COMPUTE,
        );

        let merged = CompiledPipeline::merge_reflected_shaders([shader]);

        assert_eq!(merged.stages, vk::ShaderStageFlags::COMPUTE);
        assert_eq!(merged.workgroup_size, Some([8, 4, 1]));
        assert_eq!(merged.descriptor_sets.len(), 1);
        assert_eq!(
            merged.descriptor_sets[&0][&0].0,
            vk::DescriptorType::SAMPLED_IMAGE
        );
        assert!(matches!(
            merged.descriptor_sets[&0][&0].1,
            DescriptorCount::Unbounded
        ));
    }

    #[test]
    fn merge_unions_descriptor_sets_of_all_shaders() {
        let vertex = shader(
            &[
                (
                    0,
                    descriptor_set(&[(
                        0,
                        vk::DescriptorType::SAMPLED_IMAGE,
                        DescriptorCount::Unbounded,
                    )]),
                ),
                (
                    1,
                    descriptor_set(&[(
                        0,
                        vk::DescriptorType::UNIFORM_BUFFER,
                        DescriptorCount::Count(1),
                    )]),
                ),
            ],
            None,
            vk::ShaderStageFlags::VERTEX,
        );
        let fragment = shader(
            &[
                (
                    0,
                    descriptor_set(&[(
                        0,
                        vk::DescriptorType::SAMPLED_IMAGE,
                        DescriptorCount::Unbounded,
                    )]),
                ),
                (
                    2,
                    descriptor_set(&[(
                        3,
                        vk::DescriptorType::SAMPLED_IMAGE,
                        DescriptorCount::Count(4),
                    )]),
                ),
            ],
            None,
            vk::ShaderStageFlags::FRAGMENT,
        );

        let merged = CompiledPipeline::merge_reflected_shaders([vertex, fragment]);

        assert_eq!(
            merged.stages,
            vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT
        );
        assert_eq!(merged.descriptor_sets.len(), 3);
        assert!(matches!(
            merged.descriptor_sets[&0][&0].1,
            DescriptorCount::Unbounded
        ));
        assert_eq!(
            merged.descriptor_sets[&1][&0].0,
            vk::DescriptorType::UNIFORM_BUFFER
        );
        assert!(matches!(
            merged.descriptor_sets[&2][&3].1,
            DescriptorCount::Count(4)
        ));
    }

    #[test]
    fn merge_unions_bindings_of_shared_set() {
        let vertex = shader(
            &[(
                1,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::UNIFORM_BUFFER,
                    DescriptorCount::Count(1),
                )]),
            )],
            None,
            vk::ShaderStageFlags::VERTEX,
        );
        let fragment = shader(
            &[(
                1,
                descriptor_set(&[(
                    5,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    DescriptorCount::Count(2),
                )]),
            )],
            None,
            vk::ShaderStageFlags::FRAGMENT,
        );

        let merged = CompiledPipeline::merge_reflected_shaders([vertex, fragment]);

        let set = &merged.descriptor_sets[&1];
        assert_eq!(set.len(), 2);
        assert_eq!(set[&0].0, vk::DescriptorType::UNIFORM_BUFFER);
        assert_eq!(set[&5].0, vk::DescriptorType::SAMPLED_IMAGE);
    }

    #[test]
    fn merge_takes_larger_count_for_shared_binding() {
        let vertex = shader(
            &[(
                1,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    DescriptorCount::Count(2),
                )]),
            )],
            None,
            vk::ShaderStageFlags::VERTEX,
        );
        let fragment = shader(
            &[(
                1,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    DescriptorCount::Count(4),
                )]),
            )],
            None,
            vk::ShaderStageFlags::FRAGMENT,
        );

        let merged = CompiledPipeline::merge_reflected_shaders([vertex, fragment]);

        assert!(matches!(
            merged.descriptor_sets[&1][&0].1,
            DescriptorCount::Count(4)
        ));
    }

    #[test]
    fn merge_prefers_unbounded_count_for_shared_binding() {
        let vertex = shader(
            &[(
                1,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    DescriptorCount::Count(3),
                )]),
            )],
            None,
            vk::ShaderStageFlags::VERTEX,
        );
        let fragment = shader(
            &[(
                1,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    DescriptorCount::Unbounded,
                )]),
            )],
            None,
            vk::ShaderStageFlags::FRAGMENT,
        );

        let merged = CompiledPipeline::merge_reflected_shaders([vertex, fragment]);

        assert!(matches!(
            merged.descriptor_sets[&1][&0].1,
            DescriptorCount::Unbounded
        ));
    }

    #[test]
    fn merge_keeps_workgroup_size() {
        let raster = shader(&[], None, vk::ShaderStageFlags::FRAGMENT);
        let compute = shader(&[], Some([8, 4, 1]), vk::ShaderStageFlags::COMPUTE);

        let merged = CompiledPipeline::merge_reflected_shaders([raster, compute]);

        assert_eq!(merged.workgroup_size, Some([8, 4, 1]));
    }

    #[test]
    #[should_panic(expected = "Descriptor type mismatch at set 1, binding 0")]
    fn merge_refuses_conflicting_descriptor_types() {
        let vertex = shader(
            &[(
                1,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::UNIFORM_BUFFER,
                    DescriptorCount::Count(1),
                )]),
            )],
            None,
            vk::ShaderStageFlags::VERTEX,
        );
        let fragment = shader(
            &[(
                1,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::STORAGE_BUFFER,
                    DescriptorCount::Count(1),
                )]),
            )],
            None,
            vk::ShaderStageFlags::FRAGMENT,
        );

        let _ = CompiledPipeline::merge_reflected_shaders([vertex, fragment]);
    }

    #[test]
    fn set_layouts_fill_missing_sets_with_empty_layouts() {
        let shader = shader(
            &[
                (
                    0,
                    descriptor_set(&[(
                        0,
                        vk::DescriptorType::SAMPLED_IMAGE,
                        DescriptorCount::Count(2),
                    )]),
                ),
                (
                    2,
                    descriptor_set(&[(
                        1,
                        vk::DescriptorType::UNIFORM_BUFFER,
                        DescriptorCount::Count(1),
                    )]),
                ),
            ],
            None,
            vk::ShaderStageFlags::VERTEX,
        );

        let set_layouts = CompiledPipeline::descriptor_set_layouts(&shader);

        assert_eq!(set_layouts.len(), 3);
        assert!(set_layouts[1].0.is_empty());
        assert!(set_layouts[1].1.is_empty());
        assert_eq!(set_layouts[2].0[0].binding, 1);
    }

    #[test]
    fn set_layouts_bind_all_stages_and_sort_bindings() {
        let shader = shader(
            &[(
                0,
                descriptor_set(&[
                    (
                        7,
                        vk::DescriptorType::SAMPLED_IMAGE,
                        DescriptorCount::Count(3),
                    ),
                    (
                        2,
                        vk::DescriptorType::STORAGE_IMAGE,
                        DescriptorCount::Count(1),
                    ),
                ]),
            )],
            None,
            vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
        );

        let set_layouts = CompiledPipeline::descriptor_set_layouts(&shader);

        let bindings = &set_layouts[0].0;
        assert_eq!(
            bindings
                .iter()
                .map(|binding| binding.binding)
                .collect::<Vec<_>>(),
            vec![2, 7]
        );
        assert!(bindings.iter().all(|binding| binding.stage_flags
            == vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT));
    }

    #[test]
    fn set_layouts_give_set_zero_bindings_bindless_flags() {
        let shader = shader(
            &[(
                0,
                descriptor_set(&[
                    (0, vk::DescriptorType::SAMPLER, DescriptorCount::Count(1)),
                    (
                        1,
                        vk::DescriptorType::SAMPLED_IMAGE,
                        DescriptorCount::Count(4),
                    ),
                    (
                        2,
                        vk::DescriptorType::SAMPLED_IMAGE,
                        DescriptorCount::Unbounded,
                    ),
                ]),
            )],
            None,
            vk::ShaderStageFlags::FRAGMENT,
        );

        let set_layouts = CompiledPipeline::descriptor_set_layouts(&shader);

        let (bindings, flags) = &set_layouts[0];
        assert_eq!(bindings[0].descriptor_count, 1);
        assert_eq!(flags[0], vk::DescriptorBindingFlags::PARTIALLY_BOUND);
        assert_eq!(bindings[1].descriptor_count, 4);
        assert_eq!(
            flags[1],
            vk::DescriptorBindingFlags::PARTIALLY_BOUND
                | vk::DescriptorBindingFlags::UPDATE_AFTER_BIND
        );
        assert_eq!(bindings[2].descriptor_count, u32::MAX);
        assert_eq!(
            flags[2],
            vk::DescriptorBindingFlags::PARTIALLY_BOUND
                | vk::DescriptorBindingFlags::UPDATE_AFTER_BIND
                | vk::DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT
        );
    }

    #[test]
    fn set_layouts_leave_push_set_bindings_unflagged() {
        let shader = shader(
            &[(
                1,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    DescriptorCount::Count(2),
                )]),
            )],
            None,
            vk::ShaderStageFlags::FRAGMENT,
        );

        let set_layouts = CompiledPipeline::descriptor_set_layouts(&shader);

        let (bindings, flags) = &set_layouts[1];
        assert_eq!(bindings[0].descriptor_count, 2);
        assert_eq!(flags[0], vk::DescriptorBindingFlags::empty());
    }

    #[test]
    #[should_panic(expected = "Unbounded bindings are only allowed in set 0")]
    fn set_layouts_refuse_unbounded_push_set() {
        let shader = shader(
            &[(
                1,
                descriptor_set(&[(
                    0,
                    vk::DescriptorType::SAMPLED_IMAGE,
                    DescriptorCount::Unbounded,
                )]),
            )],
            None,
            vk::ShaderStageFlags::FRAGMENT,
        );

        let _ = CompiledPipeline::descriptor_set_layouts(&shader);
    }

    #[test]
    #[should_panic(expected = "Unbounded binding must be the highest binding in set 0")]
    fn set_layouts_refuse_unbounded_before_other_bindings() {
        let shader = shader(
            &[(
                0,
                descriptor_set(&[
                    (
                        0,
                        vk::DescriptorType::SAMPLED_IMAGE,
                        DescriptorCount::Unbounded,
                    ),
                    (1, vk::DescriptorType::SAMPLER, DescriptorCount::Count(1)),
                ]),
            )],
            None,
            vk::ShaderStageFlags::FRAGMENT,
        );

        let _ = CompiledPipeline::descriptor_set_layouts(&shader);
    }

    #[test]
    #[should_panic(expected = "at most one unbounded binding")]
    fn set_layouts_refuse_multiple_unbounded_bindings() {
        let shader = shader(
            &[(
                0,
                descriptor_set(&[
                    (
                        0,
                        vk::DescriptorType::SAMPLED_IMAGE,
                        DescriptorCount::Unbounded,
                    ),
                    (
                        1,
                        vk::DescriptorType::STORAGE_IMAGE,
                        DescriptorCount::Unbounded,
                    ),
                ]),
            )],
            None,
            vk::ShaderStageFlags::COMPUTE,
        );

        let _ = CompiledPipeline::descriptor_set_layouts(&shader);
    }

    const VERTEX_GLSL: &str = r#"
#version 450
#extension GL_EXT_samplerless_texture_functions : require
layout(set = 0, binding = 0) uniform texture2D textures[64];
layout(set = 1, binding = 0) uniform Camera { mat4 view_proj; } camera;
layout(location = 0) in vec3 position;
void main() {
    gl_Position = camera.view_proj * vec4(position * float(textureSize(textures[0], 0).x), 1.0);
}
"#;

    const FRAGMENT_GLSL: &str = r#"
#version 450
layout(set = 0, binding = 0) uniform texture2D textures[64];
layout(set = 2, binding = 0) uniform sampler nearest_sampler;
layout(location = 0) out vec4 out_color;
void main() {
    out_color = texture(sampler2D(textures[0], nearest_sampler), vec2(0.5));
}
"#;

    const COMPUTE_GLSL: &str = r#"
#version 450
#extension GL_EXT_samplerless_texture_functions : require
layout(set = 0, binding = 0) uniform texture2D textures[64];
layout(set = 3, binding = 0) buffer Storage { uint value; } storage;
layout(local_size_x = 8, local_size_y = 4, local_size_z = 1) in;
void main() {
    storage.value = uint(textureSize(textures[0], 0).x);
}
"#;

    fn compile(source: &str, kind: shaderc::ShaderKind) -> Vec<u8> {
        let compiler = shaderc::Compiler::new().expect("shaderc compiler is available");
        compiler
            .compile_into_spirv(source, kind, "test.glsl", "main", None)
            .expect("shader compiles to SPIR-V")
            .as_binary_u8()
            .to_vec()
    }

    #[test]
    fn separate_shader_layouts_generate_pipeline_layout() {
        let vertex = compile(VERTEX_GLSL, shaderc::ShaderKind::Vertex);
        let fragment = compile(FRAGMENT_GLSL, shaderc::ShaderKind::Fragment);

        let merged = CompiledPipeline::reflect(&[
            Shader {
                code: &vertex,
                stage: vk::ShaderStageFlags::VERTEX,
            },
            Shader {
                code: &fragment,
                stage: vk::ShaderStageFlags::FRAGMENT,
            },
        ])
        .unwrap();

        assert_eq!(
            merged.stages,
            vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT
        );
        assert_eq!(merged.descriptor_sets.len(), 3);
        assert_eq!(
            merged.descriptor_sets[&0][&0].0,
            vk::DescriptorType::SAMPLED_IMAGE
        );
        assert!(matches!(
            merged.descriptor_sets[&0][&0].1,
            DescriptorCount::Count(64)
        ));
        assert_eq!(
            merged.descriptor_sets[&1][&0].0,
            vk::DescriptorType::UNIFORM_BUFFER
        );
        assert_eq!(
            merged.descriptor_sets[&2][&0].0,
            vk::DescriptorType::SAMPLER
        );

        let set_layouts = CompiledPipeline::descriptor_set_layouts(&merged);
        assert_eq!(set_layouts.len(), 3);
        assert_eq!(set_layouts[0].0[0].descriptor_count, 64);
        assert_eq!(
            set_layouts[0].1[0],
            vk::DescriptorBindingFlags::PARTIALLY_BOUND
                | vk::DescriptorBindingFlags::UPDATE_AFTER_BIND
        );
        assert_eq!(set_layouts[1].1[0], vk::DescriptorBindingFlags::empty());
        assert_eq!(
            set_layouts[2].0[0].descriptor_type,
            vk::DescriptorType::SAMPLER
        );
    }

    #[test]
    fn compute_and_raster_shaders_generate_pipeline_layout() {
        let vertex = compile(VERTEX_GLSL, shaderc::ShaderKind::Vertex);
        let fragment = compile(FRAGMENT_GLSL, shaderc::ShaderKind::Fragment);
        let compute = compile(COMPUTE_GLSL, shaderc::ShaderKind::Compute);

        let merged = CompiledPipeline::reflect(&[
            Shader {
                code: &vertex,
                stage: vk::ShaderStageFlags::VERTEX,
            },
            Shader {
                code: &fragment,
                stage: vk::ShaderStageFlags::FRAGMENT,
            },
            Shader {
                code: &compute,
                stage: vk::ShaderStageFlags::COMPUTE,
            },
        ])
        .unwrap();

        assert_eq!(merged.workgroup_size, Some([8, 4, 1]));
        assert_eq!(merged.descriptor_sets.len(), 4);

        let set_layouts = CompiledPipeline::descriptor_set_layouts(&merged);
        assert_eq!(set_layouts.len(), 4);
        assert_eq!(
            set_layouts[3].0[0].descriptor_type,
            vk::DescriptorType::STORAGE_BUFFER
        );
    }
}
