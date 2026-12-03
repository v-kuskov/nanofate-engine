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
    error::VkResultExt,
    vulkan::{
        BufferDecl, BufferHandle, DeferredDestruction, GraphicsDevice,
        format::Format,
        wrapper::{
            ComputePipelineWrapper, DescriptorSetLayoutWrapper, PipelineLayoutWrapper,
            RasterPipelineWrapper, RayTracingPipelineWrapper,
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
    /// Names a raster Pipeline built from Mesh Shaders living on the Gpu.
    ///
    /// The handle names a slot, so it cannot dangle: a Pipeline destroyed through
    /// [`GraphicsDevice::destroy_mesh_pipeline`] is freed by Deferred Destruction, and the handle
    /// names nothing once the slot is reused.
    pub struct MeshPipelineHandle
);
decl_handle!(
    /// Names a compute Pipeline living on the Gpu.
    ///
    /// The handle names a slot, so it cannot dangle: a Pipeline destroyed through
    /// [`GraphicsDevice::destroy_compute_pipeline`] is freed by Deferred Destruction, and the handle names
    /// nothing once the slot is reused.
    pub struct ComputePipelineHandle
);

decl_handle!(
    /// Names a ray tracing Pipeline living on the Gpu.
    ///
    /// The handle names a slot, so it cannot dangle: a Pipeline destroyed through
    /// [`GraphicsDevice::destroy_ray_tracing_pipeline`] is freed by Deferred Destruction, and the
    /// handle names nothing once the slot is reused.
    pub struct RayTracingPipelineHandle
);

pub(crate) type GraphicsPipelinePool = SparsePool<GraphicsPipelineHandle, RasterPipeline>;
pub(crate) type MeshPipelinePool = SparsePool<MeshPipelineHandle, MeshPipeline>;
pub(crate) type ComputePipelinePool = SparsePool<ComputePipelineHandle, ComputePipeline>;
pub(crate) type RayTracingPipelinePool = SparsePool<RayTracingPipelineHandle, RayTracingPipeline>;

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

pub(crate) struct MeshPipeline {
    pub(crate) inner: CompiledPipeline,
}

pub(crate) struct ComputePipeline {
    pub(crate) inner: CompiledPipeline,
    workgroup_size: [u32; 3],
}

pub(crate) struct RayTracingPipeline {
    pub(crate) inner: CompiledPipeline,
    pub(crate) shader_binding_table: ShaderBindingTable,
}

pub(crate) struct ShaderBindingTable {
    pub(crate) buffer: BufferHandle,
    pub(crate) raygen: vk::StridedDeviceAddressRegionKHR,
    pub(crate) miss: vk::StridedDeviceAddressRegionKHR,
    pub(crate) hit: vk::StridedDeviceAddressRegionKHR,
    pub(crate) callable: vk::StridedDeviceAddressRegionKHR,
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

impl Deref for MeshPipeline {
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

impl Deref for RayTracingPipeline {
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
/// use backend::vulkan::{AttachmentFormatsDecl, Format};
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
/// use backend::vulkan::{AttachmentFormatsDecl, Format, RasterPipelineDecl};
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

/// One group of shaders a ray tracing Pipeline traces through.
///
/// The groups are indexed in the order they are declared: a trace names the group of the ray
/// generation shader it starts from, and a hit group is picked by the geometry a ray hits.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::{RayGenShader, RayTracingGroup};
///
/// let spirv = std::fs::read("shaders/trace.rgen.spv").unwrap();
/// let group = RayTracingGroup::RayGen(RayGenShader::new(&spirv));
/// # let _ = group;
/// ```
#[derive(Debug, Clone, Copy)]
pub enum RayTracingGroup<'a> {
    /// A ray generation group: the entry point of a trace.
    RayGen(RayGenShader<'a>),
    /// A miss group: run when a ray hits nothing.
    Miss(RayMissShader<'a>),
    /// A hit group: run when a ray hits a primitive.
    Hit {
        /// The shader that shades the hit.
        closest_hit: RayClosestHitShader<'a>,
        /// The shader that can accept or reject the hit before it is shaded.
        any_hit: Option<RayAnyHitShader<'a>>,
        /// The shader that reports intersections of procedural geometry.
        intersection: Option<RayIntersectionShader<'a>>,
    },
    /// A callable group: run from another shader.
    Callable(RayCallableShader<'a>),
}

/// The shader groups a ray tracing Pipeline traces through.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::{RayGenShader, RayTracingGroup, RayTracingPipelineDecl};
///
/// let spirv = std::fs::read("shaders/trace.rgen.spv").unwrap();
/// let groups = [RayTracingGroup::RayGen(RayGenShader::new(&spirv))];
/// let decl = RayTracingPipelineDecl::new(&groups, 2).name("trace");
/// # let _ = decl;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RayTracingPipelineDecl<'a> {
    /// The shader groups, in the order a trace indexes them.
    pub groups: &'a [RayTracingGroup<'a>],
    /// How many traces a shader may start from inside a trace, at least one.
    pub max_recursion_depth: u32,
    /// The name the Pipeline shows up under in debugging tools and captures.
    pub name: Option<&'a str>,
}

impl<'a> RayTracingPipelineDecl<'a> {
    /// Declares a ray tracing Pipeline over `groups`, with the default state.
    #[must_use]
    pub fn new(groups: &'a [RayTracingGroup<'a>], max_recursion_depth: u32) -> Self {
        Self {
            groups,
            max_recursion_depth,
            name: None,
        }
    }

    /// Names the Pipeline, so debugging tools and captures show it by name.
    #[must_use]
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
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

/// SPIR-V code for the task stage of a raster Pipeline built from Mesh Shaders.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::TaskShader;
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
/// use backend::vulkan::MeshShader;
///
/// let spirv = std::fs::read("shaders/terrain.mesh.spv").unwrap();
/// let shader = MeshShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct MeshShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for the ray generation stage of a ray tracing Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::RayGenShader;
///
/// let spirv = std::fs::read("shaders/trace.rgen.spv").unwrap();
/// let shader = RayGenShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RayGenShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for the miss stage of a ray tracing Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::RayMissShader;
///
/// let spirv = std::fs::read("shaders/sky.rmiss.spv").unwrap();
/// let shader = RayMissShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RayMissShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for the closest hit stage of a ray tracing Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::RayClosestHitShader;
///
/// let spirv = std::fs::read("shaders/lit.rchit.spv").unwrap();
/// let shader = RayClosestHitShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RayClosestHitShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for the any hit stage of a ray tracing Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::RayAnyHitShader;
///
/// let spirv = std::fs::read("shaders/alpha.rahit.spv").unwrap();
/// let shader = RayAnyHitShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RayAnyHitShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for the intersection stage of a ray tracing Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::RayIntersectionShader;
///
/// let spirv = std::fs::read("shaders/sphere.rint.spv").unwrap();
/// let shader = RayIntersectionShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RayIntersectionShader<'a> {
    inner: Shader<'a>,
}

/// SPIR-V code for a callable stage of a ray tracing Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::RayCallableShader;
///
/// let spirv = std::fs::read("shaders/probe.rcall.spv").unwrap();
/// let shader = RayCallableShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RayCallableShader<'a> {
    inner: Shader<'a>,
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

impl<'a> RayGenShader<'a> {
    /// Wraps SPIR-V code for the ray generation stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::RAYGEN_KHR,
            },
        }
    }
}

impl<'a> RayMissShader<'a> {
    /// Wraps SPIR-V code for the miss stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::MISS_KHR,
            },
        }
    }
}

impl<'a> RayClosestHitShader<'a> {
    /// Wraps SPIR-V code for the closest hit stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::CLOSEST_HIT_KHR,
            },
        }
    }
}

impl<'a> RayAnyHitShader<'a> {
    /// Wraps SPIR-V code for the any hit stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::ANY_HIT_KHR,
            },
        }
    }
}

impl<'a> RayIntersectionShader<'a> {
    /// Wraps SPIR-V code for the intersection stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::INTERSECTION_KHR,
            },
        }
    }
}

impl<'a> RayCallableShader<'a> {
    /// Wraps SPIR-V code for a callable stage.
    pub fn new(code: &'a [u8]) -> Self {
        Self {
            inner: Shader {
                code,
                stage: vk::ShaderStageFlags::CALLABLE_KHR,
            },
        }
    }
}

fn align_up(value: u64, alignment: u64) -> u64 {
    (value + alignment - 1) & !(alignment - 1)
}

fn group_kind(group: &RayTracingGroup) -> usize {
    match group {
        RayTracingGroup::RayGen(_) => 0,
        RayTracingGroup::Miss(_) => 1,
        RayTracingGroup::Hit { .. } => 2,
        RayTracingGroup::Callable(_) => 3,
    }
}

fn shader_stage(
    module: vk::ShaderModule,
    shader: Shader,
) -> vk::PipelineShaderStageCreateInfo<'static> {
    vk::PipelineShaderStageCreateInfo::default()
        .stage(shader.stage)
        .module(module)
        .name(c"main")
}

fn push_ray_tracing_stage<'a>(
    device: &'a ash::Device,
    modules: &mut Vec<ShaderModule<'a>>,
    shaders: &mut Vec<Shader<'a>>,
    stages: &mut Vec<vk::PipelineShaderStageCreateInfo<'static>>,
    shader: Shader<'a>,
) -> Result<u32, BackendError> {
    let index = stages.len() as u32;
    let module = ShaderModule::new(device, shader.code)?;
    stages.push(shader_stage(*module, shader));
    modules.push(module);
    shaders.push(shader);
    Ok(index)
}

struct ShaderModule<'a> {
    device: &'a ash::Device,
    handle: vk::ShaderModule,
}

impl<'a> ShaderModule<'a> {
    fn new(device: &'a ash::Device, code: &[u8]) -> Result<Self, BackendError> {
        let info = vk::ShaderModuleCreateInfo::default().code(code.as_slice_of::<u32>().unwrap());
        let handle = unsafe { device.create_shader_module(&info, None) }.vk()?;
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
        let vertex_module = ShaderModule::new(self.raw(), vertex.code)?;
        let fragment_module = ShaderModule::new(self.raw(), fragment.code)?;
        let stages = [
            shader_stage(*vertex_module, vertex),
            shader_stage(*fragment_module, fragment),
        ];
        let inner = self.compile_raster_pipeline(&[vertex, fragment], &stages, decl, true)?;
        Ok(self
            .graphics_pipelines
            .write()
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
        Ok(self.mesh_pipelines.write().insert(MeshPipeline { inner }))
    }

    fn compile_raster_pipeline(
        &self,
        shaders: &[Shader],
        stages: &[vk::PipelineShaderStageCreateInfo],
        decl: RasterPipelineDecl,
        vertex_input: bool,
    ) -> Result<CompiledPipeline, BackendError> {
        let reflected = CompiledPipeline::reflect(shaders)?;
        let (layout, set_layouts) =
            CompiledPipeline::create_pipeline_layout(self.raw(), reflected)?;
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
            set_layouts,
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

    /// Compiles a ray tracing Pipeline from its shader groups.
    ///
    /// The Descriptor sets are reflected from the SPIR-V of every shader in the groups and merged
    /// into one Pipeline Layout the same way a raster Pipeline is: set 0 is the bindless Resource
    /// Table, later sets take push Descriptors.
    ///
    /// # Errors
    ///
    /// [`BackendError::ReflectionError`] when a shader cannot be reflected, and the errors of
    /// pipeline creation: [`BackendError::OutOfDeviceMemory`], [`BackendError::TooManyObjects`],
    /// [`BackendError::ValidationFailed`], [`BackendError::InitializationFailed`].
    ///
    /// # Panics
    ///
    /// When `decl` names no shader group, when its recursion depth is zero, and when a shader's code
    /// is not a whole number of SPIR-V words, declares push constants, uses more than four
    /// Descriptor sets, or declares a bindless binding that is not a single highest unbounded one.
    pub fn create_ray_tracing_pipeline(
        &self,
        decl: RayTracingPipelineDecl,
    ) -> Result<RayTracingPipelineHandle, BackendError> {
        assert!(
            !decl.groups.is_empty(),
            "ray tracing pipeline requires at least one shader group"
        );
        assert!(
            decl.max_recursion_depth >= 1,
            "ray tracing pipeline requires a recursion depth of at least one"
        );
        let mut modules = Vec::new();
        let mut shaders = Vec::new();
        let mut stages = Vec::new();
        let mut groups = Vec::new();
        for group in decl.groups {
            let info = match group {
                RayTracingGroup::RayGen(shader) => {
                    let general = push_ray_tracing_stage(
                        self.raw(),
                        &mut modules,
                        &mut shaders,
                        &mut stages,
                        shader.inner,
                    )?;
                    vk::RayTracingShaderGroupCreateInfoKHR::default()
                        .ty(vk::RayTracingShaderGroupTypeKHR::GENERAL)
                        .general_shader(general)
                        .closest_hit_shader(vk::SHADER_UNUSED_KHR)
                        .any_hit_shader(vk::SHADER_UNUSED_KHR)
                        .intersection_shader(vk::SHADER_UNUSED_KHR)
                }
                RayTracingGroup::Miss(shader) => {
                    let general = push_ray_tracing_stage(
                        self.raw(),
                        &mut modules,
                        &mut shaders,
                        &mut stages,
                        shader.inner,
                    )?;
                    vk::RayTracingShaderGroupCreateInfoKHR::default()
                        .ty(vk::RayTracingShaderGroupTypeKHR::GENERAL)
                        .general_shader(general)
                        .closest_hit_shader(vk::SHADER_UNUSED_KHR)
                        .any_hit_shader(vk::SHADER_UNUSED_KHR)
                        .intersection_shader(vk::SHADER_UNUSED_KHR)
                }
                RayTracingGroup::Callable(shader) => {
                    let general = push_ray_tracing_stage(
                        self.raw(),
                        &mut modules,
                        &mut shaders,
                        &mut stages,
                        shader.inner,
                    )?;
                    vk::RayTracingShaderGroupCreateInfoKHR::default()
                        .ty(vk::RayTracingShaderGroupTypeKHR::GENERAL)
                        .general_shader(general)
                        .closest_hit_shader(vk::SHADER_UNUSED_KHR)
                        .any_hit_shader(vk::SHADER_UNUSED_KHR)
                        .intersection_shader(vk::SHADER_UNUSED_KHR)
                }
                RayTracingGroup::Hit {
                    closest_hit,
                    any_hit,
                    intersection,
                } => {
                    let closest_hit = push_ray_tracing_stage(
                        self.raw(),
                        &mut modules,
                        &mut shaders,
                        &mut stages,
                        closest_hit.inner,
                    )?;
                    let any_hit = any_hit
                        .map(|shader| {
                            push_ray_tracing_stage(
                                self.raw(),
                                &mut modules,
                                &mut shaders,
                                &mut stages,
                                shader.inner,
                            )
                        })
                        .transpose()?
                        .unwrap_or(vk::SHADER_UNUSED_KHR);
                    let intersection = intersection
                        .map(|shader| {
                            push_ray_tracing_stage(
                                self.raw(),
                                &mut modules,
                                &mut shaders,
                                &mut stages,
                                shader.inner,
                            )
                        })
                        .transpose()?
                        .unwrap_or(vk::SHADER_UNUSED_KHR);
                    let ty = if intersection == vk::SHADER_UNUSED_KHR {
                        vk::RayTracingShaderGroupTypeKHR::TRIANGLES_HIT_GROUP
                    } else {
                        vk::RayTracingShaderGroupTypeKHR::PROCEDURAL_HIT_GROUP
                    };
                    vk::RayTracingShaderGroupCreateInfoKHR::default()
                        .ty(ty)
                        .general_shader(vk::SHADER_UNUSED_KHR)
                        .closest_hit_shader(closest_hit)
                        .any_hit_shader(any_hit)
                        .intersection_shader(intersection)
                }
            };
            groups.push(info);
        }

        let reflected = CompiledPipeline::reflect(&shaders)?;
        let (layout, set_layouts) =
            CompiledPipeline::create_pipeline_layout(self.raw(), reflected)?;
        let create_info = vk::RayTracingPipelineCreateInfoKHR::default()
            .stages(&stages)
            .groups(&groups)
            .max_pipeline_ray_recursion_depth(decl.max_recursion_depth)
            .layout(*layout);

        let pipeline =
            RayTracingPipelineWrapper::new(self.raw(), &self.ray_tracing_pipeline, create_info)?;
        if let Some(name) = decl.name {
            self.set_name(*pipeline, name);
        }
        let shader_binding_table = self.create_shader_binding_table(*pipeline, decl.groups)?;
        Ok(self
            .ray_tracing_pipelines
            .write()
            .insert(RayTracingPipeline {
                inner: CompiledPipeline {
                    pipeline: pipeline.take(),
                    layout: layout.take(),
                    set_layouts,
                },
                shader_binding_table,
            }))
    }

    fn create_shader_binding_table(
        &self,
        pipeline: vk::Pipeline,
        groups: &[RayTracingGroup],
    ) -> Result<ShaderBindingTable, BackendError> {
        let mut properties = vk::PhysicalDeviceRayTracingPipelinePropertiesKHR::default();
        let mut properties2 = vk::PhysicalDeviceProperties2::default().push_next(&mut properties);
        unsafe {
            self.instance()
                .raw()
                .get_physical_device_properties2(self.physical_device, &mut properties2)
        };
        let handle_size = properties.shader_group_handle_size as u64;
        let stride = align_up(handle_size, properties.shader_group_handle_alignment as u64);
        let base_alignment = properties.shader_group_base_alignment as u64;
        let mut counts = [0u32; 4];
        for group in groups {
            counts[group_kind(group)] += 1;
        }
        let [raygen_count, miss_count, hit_count, callable_count] = counts;
        assert!(
            raygen_count == 1,
            "ray tracing pipeline requires exactly one ray generation shader group"
        );
        let raygen_size = align_up(handle_size, base_alignment);
        let miss_size = align_up(stride * miss_count as u64, base_alignment);
        let hit_size = align_up(stride * hit_count as u64, base_alignment);
        let callable_size = align_up(stride * callable_count as u64, base_alignment);
        let size = raygen_size + miss_size + hit_size + callable_size;
        let buffer =
            self.create_buffer(
                BufferDecl::upload(u32::try_from(size + base_alignment).expect(
                    "shader binding table exceeds the largest Gpu Buffer the backend creates",
                ))
                .shader_binding_table(),
            )?;
        let address = match self.buffer_address(buffer) {
            Ok(address) => address.as_u64(),
            Err(error) => {
                self.destroy_buffer(buffer);
                return Err(error);
            }
        };
        let aligned = align_up(address, base_alignment);
        let start = aligned - address;
        let handles = match unsafe {
            self.ray_tracing_pipeline
                .get_ray_tracing_shader_group_handles(
                    pipeline,
                    0,
                    groups.len() as u32,
                    groups.len() * handle_size as usize,
                )
        }
        .vk()
        {
            Ok(handles) => handles,
            Err(error) => {
                self.destroy_buffer(buffer);
                return Err(error);
            }
        };
        let mapped = match self.map_buffer::<u8>(buffer) {
            Ok(mapped) => mapped,
            Err(error) => {
                self.destroy_buffer(buffer);
                return Err(error);
            }
        };
        let offsets = [
            0,
            raygen_size,
            raygen_size + miss_size,
            raygen_size + miss_size + hit_size,
        ];
        let mut slots = [0u32; 4];
        for (index, group) in groups.iter().enumerate() {
            let kind = group_kind(group);
            let offset = start + offsets[kind] + stride * slots[kind] as u64;
            unsafe {
                std::ptr::copy_nonoverlapping(
                    handles.as_ptr().add(index * handle_size as usize),
                    mapped.as_ptr().add(offset as usize),
                    handle_size as usize,
                )
            };
            slots[kind] += 1;
        }
        self.unmap_buffer(buffer)?;
        let region = |count: u32, offset: u64| {
            if count == 0 {
                vk::StridedDeviceAddressRegionKHR::default()
            } else {
                vk::StridedDeviceAddressRegionKHR::default()
                    .device_address(aligned + offset)
                    .stride(stride)
                    .size(stride * count as u64)
            }
        };
        Ok(ShaderBindingTable {
            buffer,
            raygen: region(raygen_count, 0).size(raygen_size),
            miss: region(miss_count, raygen_size),
            hit: region(hit_count, raygen_size + miss_size),
            callable: region(callable_count, raygen_size + miss_size + hit_size),
        })
    }

    /// Destroys a ray tracing Pipeline through Deferred Destruction.
    ///
    /// The Pipeline, its Pipeline Layout, and its Descriptor set layouts are freed once the Gpu has
    /// finished the work that could use them. An invalid handle is ignored.
    pub fn destroy_ray_tracing_pipeline(&self, handle: RayTracingPipelineHandle) {
        self.ray_tracing_pipelines_to_destroy.lock().insert(handle);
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
