// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;

/// The limits a Physical Gpu puts on the work the backend records.
///
/// The backend checks the limits that decide whether work is legal, so read the others before the
/// work gets there: a Buffer Slice offset, a Descriptor offset, or a copy offset that the Gpu
/// rejects is a panic, and a size over a limit is a Buffer the Gpu refuses to create.
///
/// A Gpu without ray tracing reports zeros for the scratch alignment and the counts a Build and a
/// Trace stay inside.
///
/// # Examples
///
/// ```no_run
/// use backend::GraphicsDevice;
///
/// fn offsets(device: &GraphicsDevice) -> [u64; 2] {
///     let limits = device.limits();
///     [
///         limits.uniform_buffer_offset_alignment,
///         limits.buffer_copy_offset_alignment,
///     ]
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GraphicsLimits {
    /// The alignment a Buffer offset needs in a copy to or from an Image, in bytes.
    pub buffer_copy_offset_alignment: u64,
    /// The alignment a row pitch needs in a copy to or from an Image, in bytes.
    pub buffer_copy_row_pitch_alignment: u64,
    /// The alignment a host write or a flush of host memory needs, in bytes.
    pub host_write_alignment: u64,
    /// The alignment a uniform buffer Descriptor offset needs, in bytes.
    pub uniform_buffer_offset_alignment: u64,
    /// The alignment a storage buffer Descriptor offset needs, in bytes.
    pub storage_buffer_offset_alignment: u64,
    /// The alignment a texel buffer Descriptor offset needs, in bytes.
    pub texel_buffer_offset_alignment: u64,
    /// The largest Buffer the Gpu creates, in bytes.
    pub max_buffer_size: u64,
    /// The largest range one uniform buffer Descriptor covers, in bytes.
    pub max_uniform_buffer_range: u32,
    /// The largest range one storage buffer Descriptor covers, in bytes.
    pub max_storage_buffer_range: u32,
    /// The largest grid one Dispatch starts, in workgroups.
    pub max_compute_grid: [u32; 3],
    /// The largest Workgroup Size one compute shader declares, in invocations.
    pub max_workgroup_size: [u32; 3],
    /// The most invocations one workgroup holds.
    pub max_workgroup_invocations: u32,
    /// The most color Attachments one Render Pass takes.
    pub max_color_attachments: u32,
    /// The alignment every scratch address a Build uses must have, in bytes.
    pub scratch_alignment: u32,
    /// The most Geometry one Acceleration Structure holds.
    pub max_geometry_count: u64,
    /// The most Instances one top-level Acceleration Structure holds.
    pub max_instance_count: u64,
    /// The most primitives one Geometry holds.
    pub max_primitive_count: u64,
    /// The most rays one Trace starts.
    pub max_ray_count: u32,
    /// The deepest a Trace may nest, counted in traces.
    pub max_ray_recursion_depth: u32,
    /// The most bytes one Shader Binding Table record stride covers.
    pub max_shader_group_stride: u32,
    /// The bytes one Shader Group handle takes in a Shader Binding Table record.
    pub shader_group_handle_size: u32,
    /// The alignment one Shader Group handle needs in a Shader Binding Table record.
    pub shader_group_handle_alignment: u32,
    /// The alignment a Shader Binding Table region starts on.
    pub shader_group_base_alignment: u32,
    /// The most bytes one hit attribute holds.
    pub max_ray_hit_attribute_size: u32,
}

impl GraphicsLimits {
    pub(crate) fn new(
        properties: &vk::PhysicalDeviceProperties,
        maintenance4: &vk::PhysicalDeviceMaintenance4Properties<'_>,
        acceleration_structure: &vk::PhysicalDeviceAccelerationStructurePropertiesKHR<'_>,
        ray_tracing_pipeline: &vk::PhysicalDeviceRayTracingPipelinePropertiesKHR<'_>,
    ) -> Self {
        let limits = &properties.limits;
        Self {
            buffer_copy_offset_alignment: limits.optimal_buffer_copy_offset_alignment,
            buffer_copy_row_pitch_alignment: limits.optimal_buffer_copy_row_pitch_alignment,
            host_write_alignment: limits.non_coherent_atom_size,
            uniform_buffer_offset_alignment: limits.min_uniform_buffer_offset_alignment,
            storage_buffer_offset_alignment: limits.min_storage_buffer_offset_alignment,
            texel_buffer_offset_alignment: limits.min_texel_buffer_offset_alignment,
            max_buffer_size: maintenance4.max_buffer_size,
            max_uniform_buffer_range: limits.max_uniform_buffer_range,
            max_storage_buffer_range: limits.max_storage_buffer_range,
            max_compute_grid: limits.max_compute_work_group_count,
            max_workgroup_size: limits.max_compute_work_group_size,
            max_workgroup_invocations: limits.max_compute_work_group_invocations,
            max_color_attachments: limits.max_color_attachments,
            scratch_alignment: acceleration_structure
                .min_acceleration_structure_scratch_offset_alignment,
            max_geometry_count: acceleration_structure.max_geometry_count,
            max_instance_count: acceleration_structure.max_instance_count,
            max_primitive_count: acceleration_structure.max_primitive_count,
            max_ray_count: ray_tracing_pipeline.max_ray_dispatch_invocation_count,
            max_ray_recursion_depth: ray_tracing_pipeline.max_ray_recursion_depth,
            max_shader_group_stride: ray_tracing_pipeline.max_shader_group_stride,
            shader_group_handle_size: ray_tracing_pipeline.shader_group_handle_size,
            shader_group_handle_alignment: ray_tracing_pipeline.shader_group_handle_alignment,
            shader_group_base_alignment: ray_tracing_pipeline.shader_group_base_alignment,
            max_ray_hit_attribute_size: ray_tracing_pipeline.max_ray_hit_attribute_size,
        }
    }
}
