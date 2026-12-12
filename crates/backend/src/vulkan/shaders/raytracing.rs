// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;

use crate::{
    BackendError,
    vulkan::{BufferDecl, GraphicsDevice, wrapper::RayTracingPipelineWrapper},
};

use super::{
    CompiledPipeline, RayTracingPipeline, RayTracingPipelineHandle, Shader, ShaderBindingTable,
    ShaderModule, shader_stage, take_set_layouts,
};

/// One group of shaders a ray tracing Pipeline traces through.
///
/// The Shader Binding Table packs the groups by kind, in the order each kind is declared, so a
/// group's record index inside its region is the number of earlier groups of the same kind.
/// [`RayTracingPipelineDecl::shader_binding_table_index`] returns it. A trace names the ray
/// generation group by that index, and an Instance names a hit group by it.
///
/// # Examples
///
/// ```no_run
/// use backend::{RayGenShader, RayTracingGroup};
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

/// What a ray tracing Pipeline may assume about its Shader Groups, so the Gpu drops work.
///
/// The null-shader flags are a promise: every group of that kind has the shader. A group that
/// breaks a promise the backend can see is refused when the Pipeline is created.
///
/// # Examples
///
/// ```no_run
/// use backend::RayTracingPipelineFlags;
///
/// let flags = RayTracingPipelineFlags::default()
///     .no_null_closest_hit()
///     .no_null_miss();
/// # let _ = flags;
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct RayTracingPipelineFlags(vk::PipelineCreateFlags);

impl RayTracingPipelineFlags {
    /// States that every hit group has a closest-hit shader.
    #[must_use]
    pub fn no_null_closest_hit(mut self) -> Self {
        self.0 |= vk::PipelineCreateFlags::RAY_TRACING_NO_NULL_CLOSEST_HIT_SHADERS_KHR;
        self
    }

    /// States that every hit group has an any-hit shader.
    #[must_use]
    pub fn no_null_any_hit(mut self) -> Self {
        self.0 |= vk::PipelineCreateFlags::RAY_TRACING_NO_NULL_ANY_HIT_SHADERS_KHR;
        self
    }

    /// States that every miss group has a miss shader.
    #[must_use]
    pub fn no_null_miss(mut self) -> Self {
        self.0 |= vk::PipelineCreateFlags::RAY_TRACING_NO_NULL_MISS_SHADERS_KHR;
        self
    }

    /// States that every hit group has an intersection shader.
    #[must_use]
    pub fn no_null_intersection(mut self) -> Self {
        self.0 |= vk::PipelineCreateFlags::RAY_TRACING_NO_NULL_INTERSECTION_SHADERS_KHR;
        self
    }

    /// Stops the Gpu from testing triangles and AABBs itself, so an intersection shader does all
    /// the work.
    #[must_use]
    pub fn skip_built_in_primitives(mut self) -> Self {
        self.0 |= vk::PipelineCreateFlags::RAY_TRACING_SKIP_TRIANGLES_KHR
            | vk::PipelineCreateFlags::RAY_TRACING_SKIP_AABBS_KHR;
        self
    }

    pub(crate) fn to_vk(self) -> vk::PipelineCreateFlags {
        self.0
    }
}

/// The shader groups a ray tracing Pipeline traces through.
///
/// # Examples
///
/// ```no_run
/// use backend::{RayGenShader, RayTracingGroup, RayTracingPipelineDecl};
///
/// let spirv = std::fs::read("shaders/trace.rgen.spv").unwrap();
/// let groups = [RayTracingGroup::RayGen(RayGenShader::new(&spirv))];
/// let decl = RayTracingPipelineDecl::new(&groups).max_recursion_depth(2).name("trace");
/// # let _ = decl;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RayTracingPipelineDecl<'a> {
    /// The shader groups, in the order a trace indexes them.
    pub groups: &'a [RayTracingGroup<'a>],
    /// The recursion depth a trace may nest to.
    pub max_recursion_depth: u32,
    /// What the Pipeline may assume about its Shader Groups.
    pub flags: RayTracingPipelineFlags,
    /// The name the Pipeline shows up under in debugging tools and captures.
    pub name: Option<&'a str>,
}

impl<'a> RayTracingPipelineDecl<'a> {
    /// Declares a ray tracing Pipeline over `groups` that nests no trace inside a trace.
    #[must_use]
    pub fn new(groups: &'a [RayTracingGroup<'a>]) -> Self {
        Self {
            groups,
            max_recursion_depth: 1,
            flags: RayTracingPipelineFlags::default(),
            name: None,
        }
    }

    /// Sets what the Pipeline may assume about its Shader Groups.
    #[must_use]
    pub fn flags(mut self, flags: RayTracingPipelineFlags) -> Self {
        self.flags = flags;
        self
    }

    /// The Shader Binding Table index of the group at `group`.
    ///
    /// The index counts the groups of the same kind that come before it, which is the record a
    /// shader or an Instance names inside that kind's region.
    ///
    /// # Panics
    ///
    /// When `group` names no group of the declaration.
    #[must_use]
    pub fn shader_binding_table_index(&self, group: usize) -> u32 {
        let kind = self.groups[group].kind();
        self.groups[..group]
            .iter()
            .filter(|group| group.kind() == kind)
            .count() as u32
    }

    /// Sets the recursion depth a trace may nest to.
    ///
    /// Depth one, the default, lets a shader the trace starts trace no further. Depth two lets it
    /// start one trace, and so on. The Gpu caps the value at
    /// [`GraphicsLimits::max_ray_recursion_depth`](crate::GraphicsLimits::max_ray_recursion_depth).
    #[must_use]
    pub fn max_recursion_depth(mut self, max_recursion_depth: u32) -> Self {
        self.max_recursion_depth = max_recursion_depth;
        self
    }

    /// Names the Pipeline, so debugging tools and captures show it by name.
    #[must_use]
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }
}

/// SPIR-V code for the ray generation stage of a ray tracing Pipeline.
///
/// The code has to define the `main` entry point.
///
/// # Examples
///
/// ```no_run
/// use backend::RayGenShader;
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
/// use backend::RayMissShader;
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
/// use backend::RayClosestHitShader;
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
/// use backend::RayAnyHitShader;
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
/// use backend::RayIntersectionShader;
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
/// use backend::RayCallableShader;
///
/// let spirv = std::fs::read("shaders/probe.rcall.spv").unwrap();
/// let shader = RayCallableShader::new(&spirv);
/// # let _ = shader;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct RayCallableShader<'a> {
    inner: Shader<'a>,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupKind {
    RayGen,
    Miss,
    Hit,
    Callable,
}

impl GroupKind {
    const COUNT: usize = 4;

    fn index(self) -> usize {
        match self {
            Self::RayGen => 0,
            Self::Miss => 1,
            Self::Hit => 2,
            Self::Callable => 3,
        }
    }
}

impl RayTracingGroup<'_> {
    fn kind(&self) -> GroupKind {
        match self {
            Self::RayGen(_) => GroupKind::RayGen,
            Self::Miss(_) => GroupKind::Miss,
            Self::Hit { .. } => GroupKind::Hit,
            Self::Callable(_) => GroupKind::Callable,
        }
    }
}

fn hit_group_type(has_intersection: bool) -> vk::RayTracingShaderGroupTypeKHR {
    if has_intersection {
        vk::RayTracingShaderGroupTypeKHR::PROCEDURAL_HIT_GROUP
    } else {
        vk::RayTracingShaderGroupTypeKHR::TRIANGLES_HIT_GROUP
    }
}

#[derive(Debug)]
struct SbtLayout {
    stride: u64,
    counts: [u32; GroupKind::COUNT],
    offsets: [u64; GroupKind::COUNT],
    sizes: [u64; GroupKind::COUNT],
    records: Vec<u64>,
}

impl SbtLayout {
    fn count(&self, kind: GroupKind) -> u32 {
        self.counts[kind.index()]
    }

    fn offset(&self, kind: GroupKind) -> u64 {
        self.offsets[kind.index()]
    }

    fn size(&self, kind: GroupKind) -> u64 {
        self.sizes[kind.index()]
    }

    fn total(&self) -> u64 {
        self.sizes.iter().sum()
    }
}

fn sbt_layout(
    handle_size: u32,
    handle_alignment: u32,
    base_alignment: u32,
    kinds: &[GroupKind],
) -> SbtLayout {
    let handle_size = u64::from(handle_size);
    let base_alignment = u64::from(base_alignment);
    let stride = align_up(handle_size, u64::from(handle_alignment));
    let mut counts = [0u32; GroupKind::COUNT];
    for kind in kinds {
        counts[kind.index()] += 1;
    }
    assert!(
        counts[GroupKind::RayGen.index()] >= 1,
        "ray tracing pipeline requires at least one ray generation shader group"
    );
    let mut offsets = [0u64; GroupKind::COUNT];
    let mut sizes = [0u64; GroupKind::COUNT];
    let mut offset = 0;
    for kind in [
        GroupKind::RayGen,
        GroupKind::Miss,
        GroupKind::Hit,
        GroupKind::Callable,
    ] {
        let size = align_up(stride * u64::from(counts[kind.index()]), base_alignment);
        offsets[kind.index()] = offset;
        sizes[kind.index()] = size;
        offset += size;
    }
    let mut slots = [0u32; GroupKind::COUNT];
    let records = kinds
        .iter()
        .map(|kind| {
            let record = offsets[kind.index()] + stride * u64::from(slots[kind.index()]);
            slots[kind.index()] += 1;
            record
        })
        .collect();
    SbtLayout {
        stride,
        counts,
        offsets,
        sizes,
        records,
    }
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

impl GraphicsDevice {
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
    /// When `decl` names no shader group, when its recursion depth is zero or is over
    /// [`GraphicsLimits::max_ray_recursion_depth`](crate::GraphicsLimits::max_ray_recursion_depth),
    /// when one of its groups breaks a promise its flags state, and when a shader's code is not a
    /// whole number of SPIR-V words, declares push constants,
    /// uses more than four Descriptor sets, or declares a bindless binding that is not a single
    /// highest unbounded one.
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
        assert!(
            decl.max_recursion_depth <= self.limits.max_ray_recursion_depth,
            "the Gpu allows a recursion depth of at most {}",
            self.limits.max_ray_recursion_depth
        );
        assert!(
            decl.groups
                .iter()
                .any(|group| matches!(group, RayTracingGroup::RayGen(_))),
            "at least one ray generation shader group"
        );
        let promises = decl.flags.to_vk();
        for (index, group) in decl.groups.iter().enumerate() {
            let broken = match group {
                RayTracingGroup::Hit {
                    any_hit,
                    intersection,
                    ..
                } => {
                    let skips_built_in = promises.intersects(
                        vk::PipelineCreateFlags::RAY_TRACING_SKIP_TRIANGLES_KHR
                            | vk::PipelineCreateFlags::RAY_TRACING_SKIP_AABBS_KHR,
                    );
                    if any_hit.is_none()
                        && promises.contains(
                            vk::PipelineCreateFlags::RAY_TRACING_NO_NULL_ANY_HIT_SHADERS_KHR,
                        )
                    {
                        Some("every hit group holds an any-hit Shader")
                    } else if intersection.is_none()
                        && (skips_built_in
                            || promises.contains(
                                vk::PipelineCreateFlags::RAY_TRACING_NO_NULL_INTERSECTION_SHADERS_KHR,
                            ))
                    {
                        Some(if skips_built_in {
                            "no built-in triangle or box is tested, so every hit group holds an intersection Shader"
                        } else {
                            "every hit group holds an intersection Shader"
                        })
                    } else {
                        None
                    }
                }
                RayTracingGroup::RayGen(_)
                | RayTracingGroup::Miss(_)
                | RayTracingGroup::Callable(_) => None,
            };
            if let Some(promise) = broken {
                panic!("ray tracing pipeline group {index} breaks the promise that {promise}");
            }
        }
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
                    let ty = hit_group_type(intersection != vk::SHADER_UNUSED_KHR);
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
        let (layout, set_layouts) = CompiledPipeline::create_pipeline_layout(
            self.raw(),
            self.bindless_descriptor_set_layout,
            reflected,
        )?;
        let create_info = vk::RayTracingPipelineCreateInfoKHR::default()
            .flags(decl.flags.to_vk())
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
            .pools
            .write()
            .ray_tracing_pipelines
            .insert(RayTracingPipeline {
                inner: CompiledPipeline {
                    pipeline: pipeline.take(),
                    layout: layout.take(),
                    set_layouts: take_set_layouts(set_layouts),
                },
                shader_binding_table,
            }))
    }

    fn create_shader_binding_table(
        &self,
        pipeline: vk::Pipeline,
        groups: &[RayTracingGroup],
    ) -> Result<ShaderBindingTable, BackendError> {
        let limits = self.limits;
        let handle_size = u64::from(limits.shader_group_handle_size);
        let base_alignment = u64::from(limits.shader_group_base_alignment);
        let layout = sbt_layout(
            limits.shader_group_handle_size,
            limits.shader_group_handle_alignment,
            limits.shader_group_base_alignment,
            &groups.iter().map(|group| group.kind()).collect::<Vec<_>>(),
        );
        assert!(
            layout.stride <= u64::from(limits.max_shader_group_stride),
            "the Gpu allows a shader group stride of at most {} bytes",
            limits.max_shader_group_stride
        );
        let size = layout.total();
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
        let handles = match
            // SAFETY: `ray_tracing_pipeline` is the ray tracing loader of this device, and
            // `pipeline` is a ray tracing pipeline it created, so the two handles belong
            // together. One handle per group is asked for, and `groups` holds one entry per shader
            // group the pipeline declares.
            unsafe {
                self.ray_tracing_pipeline
                    .get_ray_tracing_shader_group_handles(
                        pipeline,
                        0,
                        groups.len() as u32,
                        groups.len() * handle_size as usize,
                    )
            }
            .map_err(BackendError::from_vk)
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
        for (index, record) in layout.records.iter().enumerate() {
            let offset = start + record;
            // SAFETY: the buffer holds `size + base_alignment` bytes, `start` is the padding
            // below `base_alignment`, and every record lies inside `size`, so each destination
            // range stays inside the mapping `mapped` was handed. `handles` holds one handle per
            // group and `layout` holds one record per group, so `index * handle_size` reads inside
            // `handles`, and the two ranges do not overlap because one is host mapping of the
            // buffer and the other a driver-owned list.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    handles.as_ptr().add(index * handle_size as usize),
                    mapped.as_ptr().add(offset as usize),
                    handle_size as usize,
                )
            };
        }
        self.unmap_buffer(buffer)?;
        let region = |kind: GroupKind| {
            if layout.count(kind) == 0 {
                vk::StridedDeviceAddressRegionKHR::default()
            } else {
                vk::StridedDeviceAddressRegionKHR::default()
                    .device_address(aligned + layout.offset(kind))
                    .stride(layout.stride)
                    .size(layout.stride * u64::from(layout.count(kind)))
            }
        };
        Ok(ShaderBindingTable {
            buffer,
            raygen_count: layout.count(GroupKind::RayGen),
            raygen: region(GroupKind::RayGen).size(layout.size(GroupKind::RayGen)),
            miss: region(GroupKind::Miss),
            hit: region(GroupKind::Hit),
            callable: region(GroupKind::Callable),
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
    use crate::BufferHandle;

    #[test]
    fn a_lone_raygen_region_holds_one_aligned_record() {
        let layout = sbt_layout(32, 32, 64, &[GroupKind::RayGen]);
        assert_eq!(layout.stride, 32);
        assert_eq!(layout.counts, [1, 0, 0, 0]);
        assert_eq!(layout.offsets, [0, 64, 64, 64]);
        assert_eq!(layout.sizes, [64, 0, 0, 0]);
        assert_eq!(layout.records, [0]);
        assert_eq!(layout.total(), 64);
    }

    #[test]
    fn interleaved_groups_pack_into_their_own_region() {
        let layout = sbt_layout(
            32,
            32,
            64,
            &[
                GroupKind::RayGen,
                GroupKind::Hit,
                GroupKind::Miss,
                GroupKind::Hit,
                GroupKind::Callable,
            ],
        );
        assert_eq!(layout.counts, [1, 1, 2, 1]);
        assert_eq!(layout.records, [0, 128, 64, 160, 192]);
    }

    #[test]
    fn every_region_starts_on_the_base_alignment() {
        let layout = sbt_layout(
            24,
            8,
            64,
            &[
                GroupKind::RayGen,
                GroupKind::Hit,
                GroupKind::Hit,
                GroupKind::Hit,
            ],
        );
        assert_eq!(layout.stride, 24);
        assert_eq!(layout.offsets, [0, 64, 64, 192]);
        assert_eq!(layout.sizes, [64, 0, 128, 0]);
        assert_eq!(layout.records, [0, 64, 88, 112]);
        for offset in layout.offsets {
            assert!(offset.is_multiple_of(64));
        }
        assert_eq!(layout.total(), 192);
    }

    #[test]
    #[should_panic(expected = "at least one ray generation shader group")]
    fn a_pipeline_without_a_raygen_is_rejected() {
        sbt_layout(32, 32, 64, &[GroupKind::Miss, GroupKind::Hit]);
    }

    #[test]
    fn two_raygens_share_the_raygen_region() {
        let layout = sbt_layout(32, 32, 64, &[GroupKind::RayGen, GroupKind::RayGen]);
        assert_eq!(layout.counts, [2, 0, 0, 0]);
        assert_eq!(layout.sizes, [64, 0, 0, 0]);
        assert_eq!(layout.records, [0, 32]);
    }

    #[test]
    fn a_raygen_index_selects_its_own_region() {
        let table = ShaderBindingTable {
            buffer: BufferHandle::default(),
            raygen_count: 3,
            raygen: vk::StridedDeviceAddressRegionKHR::default()
                .device_address(1000)
                .stride(32)
                .size(96),
            miss: vk::StridedDeviceAddressRegionKHR::default(),
            hit: vk::StridedDeviceAddressRegionKHR::default(),
            callable: vk::StridedDeviceAddressRegionKHR::default(),
        };
        let region = table.raygen_region(2);
        assert_eq!(region.device_address, 1064);
        assert_eq!(region.stride, 32);
        assert_eq!(region.size, 32);
    }

    #[test]
    #[should_panic(expected = "the Pipeline holds 1 ray generation shader groups")]
    fn a_raygen_index_beyond_the_pipeline_is_rejected() {
        let table = ShaderBindingTable {
            buffer: BufferHandle::default(),
            raygen_count: 1,
            raygen: vk::StridedDeviceAddressRegionKHR::default()
                .device_address(1000)
                .stride(32)
                .size(64),
            miss: vk::StridedDeviceAddressRegionKHR::default(),
            hit: vk::StridedDeviceAddressRegionKHR::default(),
            callable: vk::StridedDeviceAddressRegionKHR::default(),
        };
        let _ = table.raygen_region(1);
    }

    #[test]
    fn a_group_index_counts_the_earlier_groups_of_its_kind() {
        let ray_gen = RayGenShader::new(&[]);
        let miss = RayMissShader::new(&[]);
        let closest_hit = RayClosestHitShader::new(&[]);
        let callable = RayCallableShader::new(&[]);
        let hit = RayTracingGroup::Hit {
            closest_hit,
            any_hit: None,
            intersection: None,
        };
        let groups = [
            RayTracingGroup::RayGen(ray_gen),
            hit,
            RayTracingGroup::Miss(miss),
            hit,
            RayTracingGroup::Callable(callable),
        ];
        let decl = RayTracingPipelineDecl::new(&groups);
        assert_eq!(decl.shader_binding_table_index(0), 0);
        assert_eq!(decl.shader_binding_table_index(1), 0);
        assert_eq!(decl.shader_binding_table_index(2), 0);
        assert_eq!(decl.shader_binding_table_index(3), 1);
        assert_eq!(decl.shader_binding_table_index(4), 0);
    }

    #[test]
    fn pipeline_flags_reach_the_gpu_as_their_bits() {
        assert_eq!(
            RayTracingPipelineFlags::default().to_vk(),
            vk::PipelineCreateFlags::empty()
        );
        assert_eq!(
            RayTracingPipelineFlags::default()
                .no_null_any_hit()
                .no_null_miss()
                .skip_built_in_primitives()
                .to_vk(),
            vk::PipelineCreateFlags::RAY_TRACING_NO_NULL_ANY_HIT_SHADERS_KHR
                | vk::PipelineCreateFlags::RAY_TRACING_NO_NULL_MISS_SHADERS_KHR
                | vk::PipelineCreateFlags::RAY_TRACING_SKIP_TRIANGLES_KHR
                | vk::PipelineCreateFlags::RAY_TRACING_SKIP_AABBS_KHR
        );
    }

    #[test]
    fn a_hit_group_without_an_intersection_shader_tests_triangles() {
        assert_eq!(
            hit_group_type(false),
            vk::RayTracingShaderGroupTypeKHR::TRIANGLES_HIT_GROUP
        );
        assert_eq!(
            hit_group_type(true),
            vk::RayTracingShaderGroupTypeKHR::PROCEDURAL_HIT_GROUP
        );
    }

    #[test]
    fn a_pipeline_declares_a_recursion_depth_of_one() {
        let ray_gen = RayGenShader::new(&[]);
        let groups = [RayTracingGroup::RayGen(ray_gen)];
        let decl = RayTracingPipelineDecl::new(&groups);
        assert_eq!(decl.max_recursion_depth, 1);
        assert_eq!(decl.max_recursion_depth(3).max_recursion_depth, 3);
    }
}
