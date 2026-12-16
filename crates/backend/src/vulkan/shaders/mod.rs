// SPDX-License-Identifier: GPL-3.0-or-later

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
        BufferHandle, DeferredDestruction, GraphicsDevice,
        wrapper::{DescriptorSetLayoutWrapper, PipelineLayoutWrapper},
    },
};

mod compute;
mod graphics;
mod raytracing;

pub use compute::ComputeShader;
pub use graphics::{
    AttachmentFormatsDecl, FragmentShader, MeshShader, PipelineBlendDecl, RasterPipelineDecl,
    TaskShader, VertexShader,
};
pub use raytracing::{
    RayAnyHitShader, RayCallableShader, RayClosestHitShader, RayGenShader, RayIntersectionShader,
    RayMissShader, RayTracingGroup, RayTracingPipelineDecl,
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

    /// Frees a Pipeline that never entered a pool. Nothing can reference it yet, so it is freed at
    /// once instead of through Deferred Destruction.
    pub(crate) fn dispose_refused(self, device: &GraphicsDevice) {
        // SAFETY: every handle was created on this device with default allocation callbacks,
        // which `None` matches, and none of them entered a pool, so nothing else frees one. The
        // Pipeline goes before the Pipeline Layout and the Descriptor set layouts it uses, and
        // each handle is destroyed exactly once.
        unsafe {
            device.raw().destroy_pipeline(self.pipeline, None);
            device.raw().destroy_pipeline_layout(self.layout, None);
            for set_layout in self.set_layouts {
                device.raw().destroy_descriptor_set_layout(set_layout, None);
            }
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
}

pub(crate) struct RayTracingPipeline {
    pub(crate) inner: CompiledPipeline,
    pub(crate) shader_binding_table: ShaderBindingTable,
}

impl RayTracingPipeline {
    /// Frees a Ray Tracing Pipeline that never entered a pool. The Shader Binding Table Buffer is
    /// queued for Deferred Destruction, and the Pipeline and its layouts are freed at once.
    pub(crate) fn dispose_refused(self, device: &GraphicsDevice) {
        device.destroy_buffer(self.shader_binding_table.buffer);
        self.inner.dispose_refused(device);
    }
}

/// The buffer a Trace reads to find the Shader Group that runs for each ray.
///
/// A Ray Tracing Pipeline builds the table when the Gpu creates it, so the caller never
/// declares one. The regions of the table are the arguments a Trace passes to
/// `vkCmdTraceRaysKHR`, and each region names the Shader Groups of one kind.
#[derive(Debug, Clone, Copy)]
pub struct ShaderBindingTable {
    pub(crate) buffer: BufferHandle,
    pub(crate) raygen_count: u32,
    pub(crate) raygen: vk::StridedDeviceAddressRegionKHR,
    pub(crate) miss: vk::StridedDeviceAddressRegionKHR,
    pub(crate) hit: vk::StridedDeviceAddressRegionKHR,
    pub(crate) callable: vk::StridedDeviceAddressRegionKHR,
}

impl ShaderBindingTable {
    /// The region of the ray generation Shader Group that a Trace starts from.
    ///
    /// A Pipeline holds one ray generation group per Trace entry point. `index` names one of
    /// them, and the region holds only that group, so the ray generation shader is the one the
    /// index names. Pass it to `vkCmdTraceRaysKHR` as the ray generation region.
    ///
    /// # Panics
    ///
    /// Panics when `index` names no ray generation Shader Group of the Pipeline.
    pub fn raygen(&self, index: u32) -> vk::StridedDeviceAddressRegionKHR {
        assert!(
            index < self.raygen_count,
            "the Pipeline holds {} ray generation shader groups",
            self.raygen_count
        );
        let offset = self.raygen.stride * u64::from(index);
        vk::StridedDeviceAddressRegionKHR::default()
            .device_address(self.raygen.device_address + offset)
            .stride(self.raygen.stride)
            .size(self.raygen.stride)
    }

    /// The region of the miss Shader Groups, in the order the Pipeline declared them.
    ///
    /// A ray that hits nothing runs the miss shader its instance names. Pass it to
    /// `vkCmdTraceRaysKHR` as the miss region.
    pub fn miss(&self) -> vk::StridedDeviceAddressRegionKHR {
        self.miss
    }

    /// The region of the hit Shader Groups, in the order the Pipeline declared them.
    ///
    /// An Instance names one of them, and the shaders of that group run for a ray that hits the
    /// Instance. Pass it to `vkCmdTraceRaysKHR` as the hit region.
    pub fn hit(&self) -> vk::StridedDeviceAddressRegionKHR {
        self.hit
    }

    /// The region of the callable Shader Groups, in the order the Pipeline declared them.
    ///
    /// A hit or miss shader runs one of them with `traceRayEXT`. Pass it to `vkCmdTraceRaysKHR`
    /// as the callable region.
    pub fn callable(&self) -> vk::StridedDeviceAddressRegionKHR {
        self.callable
    }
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

impl CompiledPipeline {
    fn reflect<'a>(shaders: &[Shader<'a>]) -> Result<ReflectedShader, BackendError> {
        let reflected: Vec<ReflectedShader> =
            shaders.iter().map(Self::reflect_shader).try_collect()?;
        Ok(Self::merge_reflected_shaders(reflected))
    }

    fn create_pipeline_layout(
        device: &ash::Device,
        resource_table: vk::DescriptorSetLayout,
        shader: ReflectedShader,
    ) -> Result<
        (
            PipelineLayoutWrapper<'_>,
            ArrayVec<DescriptorSetLayoutWrapper<'_>, MAX_DESCRIPTOR_LAYOUTS>,
        ),
        BackendError,
    > {
        let layout_bindings = Self::descriptor_set_layouts(&shader);
        let mut layouts = ArrayVec::<DescriptorSetLayoutWrapper<'_>, MAX_DESCRIPTOR_LAYOUTS>::new();
        let mut handles = Vec::with_capacity(layout_bindings.len());
        for (set_index, (bindings, binding_flags)) in layout_bindings.iter().enumerate() {
            if set_index == 0 {
                handles.push(resource_table);
                continue;
            }
            let mut flags_info = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default()
                .binding_flags(binding_flags);
            let create_info = vk::DescriptorSetLayoutCreateInfo::default()
                .flags(vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR)
                .bindings(bindings)
                .push_next(&mut flags_info);
            layouts.push(DescriptorSetLayoutWrapper::new(device, &create_info)?);
            handles.push(**layouts.last().expect("the layout was just pushed"));
        }
        let pipeline_layout = PipelineLayoutWrapper::new(
            device,
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&handles),
        )?;
        Ok((pipeline_layout, layouts))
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
                            rspirv_reflect::DescriptorType::ACCELERATION_STRUCTURE_KHR => {
                                vk::DescriptorType::ACCELERATION_STRUCTURE_KHR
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

fn take_set_layouts(
    layouts: ArrayVec<DescriptorSetLayoutWrapper<'_>, MAX_DESCRIPTOR_LAYOUTS>,
) -> Vec<vk::DescriptorSetLayout> {
    layouts
        .into_iter()
        .map(DescriptorSetLayoutWrapper::take)
        .collect()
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

struct ShaderModule<'a> {
    device: &'a ash::Device,
    handle: vk::ShaderModule,
}

impl<'a> ShaderModule<'a> {
    fn new(device: &'a ash::Device, code: &[u8]) -> Result<Self, BackendError> {
        let words = code
            .as_slice_of::<u32>()
            .expect("SPIR-V code is a whole number of aligned 32-bit words");
        let info = vk::ShaderModuleCreateInfo::default().code(words);
        // SAFETY: `info` borrows `words`, which borrows `code` and outlives the call, and
        // `device` is the device the wrapper stores as the owner of the handle. `None` matches
        // the default allocation callbacks.
        let handle = unsafe { device.create_shader_module(&info, None) }?;
        Ok(Self { device, handle })
    }
}

impl Drop for ShaderModule<'_> {
    fn drop(&mut self) {
        // SAFETY: `self.handle` is the module `new` created on `self.device` with default
        // allocation callbacks, which `None` matches, and `Drop` runs once, so the module is
        // destroyed exactly once.
        unsafe { self.device.destroy_shader_module(self.handle, None) };
    }
}

impl Deref for ShaderModule<'_> {
    type Target = vk::ShaderModule;

    fn deref(&self) -> &Self::Target {
        &self.handle
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::Write as _,
        process::{Command, Stdio},
    };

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

    const VERTEX_SLANG: &str = r#"
struct Camera {
    float4x4 view_proj;
};

[[vk::binding(0, 0)]] Texture2D<float4> textures[64];
[[vk::binding(0, 1)]] ConstantBuffer<Camera> camera;

float4 main(float3 position : POSITION) : SV_Position {
    uint width;
    uint height;
    textures[0].GetDimensions(width, height);
    return mul(camera.view_proj, float4(position * float(width), 1.0));
}
"#;

    const FRAGMENT_SLANG: &str = r#"
[[vk::binding(0, 0)]] Texture2D<float4> textures[64];
[[vk::binding(0, 2)]] SamplerState nearest_sampler;

float4 main() : SV_Target {
    return textures[0].Sample(nearest_sampler, float2(0.5, 0.5));
}
"#;

    const COMPUTE_SLANG: &str = r#"
[[vk::binding(0, 0)]] Texture2D<float4> textures[64];
[[vk::binding(0, 3)]] RWStructuredBuffer<uint> storage;

[numthreads(8, 4, 1)]
void main() {
    uint width;
    uint height;
    textures[0].GetDimensions(width, height);
    storage[0] = width;
}
"#;

    fn compile(source: &str, stage: &str) -> Vec<u8> {
        let mut child = Command::new("slangc")
            .args([
                "-target",
                "spirv",
                "-profile",
                "spirv_1_5",
                "-lang",
                "slang",
            ])
            .args(["-stage", stage])
            .args(["-entry", "main", "-O0", "-o", "-", "--", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the shader compiler runs");
        let mut stdin = child
            .stdin
            .take()
            .expect("the shader compiler reads its source");
        stdin
            .write_all(source.as_bytes())
            .expect("the shader source is written");
        drop(stdin);
        let output = child
            .wait_with_output()
            .expect("the shader compiler finishes");
        assert!(
            output.status.success(),
            "the shader compiles: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    #[test]
    fn separate_shader_layouts_generate_pipeline_layout() {
        let vertex = compile(VERTEX_SLANG, "vertex");
        let fragment = compile(FRAGMENT_SLANG, "fragment");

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
        let vertex = compile(VERTEX_SLANG, "vertex");
        let fragment = compile(FRAGMENT_SLANG, "fragment");
        let compute = compile(COMPUTE_SLANG, "compute");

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
