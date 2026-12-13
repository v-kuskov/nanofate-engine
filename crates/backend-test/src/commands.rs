// SPDX-License-Identifier: GPL-3.0-or-later

//! The device commands a recording needs that no Vulkan core version carries.
//!
//! The backend opens the Gpu with the extensions these commands belong to, so every one of them
//! is there. A command loader comes from the raw Instance and the raw Gpu handle, because ash
//! hands a loader only to a caller that holds both. [`Commands`] holds one loader per extension,
//! and a recording clones the loaders it needs.

use std::mem::size_of;

use backend::{GraphicsDevice, Resolver, ShaderBindingTable, VulkanInstance, vk};

/// The command loaders of the extensions the backend enables on every Gpu.
#[derive(Clone)]
pub struct Commands {
    push_descriptor: ash::khr::push_descriptor::Device,
    mesh_shader: ash::ext::mesh_shader::Device,
    acceleration_structure: ash::khr::acceleration_structure::Device,
    ray_tracing_pipeline: ash::khr::ray_tracing_pipeline::Device,
}

impl Commands {
    /// Loads the commands of every extension that the Gpu `device` enables.
    ///
    /// The backend enables these extensions when it creates the Gpu, so each loader holds the
    /// commands of this Gpu.
    #[must_use]
    pub fn new(instance: &VulkanInstance, device: &GraphicsDevice) -> Self {
        let raw_instance = instance.raw();
        let raw_device = device.raw();
        Self {
            push_descriptor: ash::khr::push_descriptor::Device::new(raw_instance, raw_device),
            mesh_shader: ash::ext::mesh_shader::Device::new(raw_instance, raw_device),
            acceleration_structure: ash::khr::acceleration_structure::Device::new(
                raw_instance,
                raw_device,
            ),
            ray_tracing_pipeline: ash::khr::ray_tracing_pipeline::Device::new(
                raw_instance,
                raw_device,
            ),
        }
    }
}

/// Binds `layout` at set zero with the Resource Table.
pub fn bind_table(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    bind_point: vk::PipelineBindPoint,
    layout: vk::PipelineLayout,
) {
    let table = [resolver.resource_table()];
    // SAFETY: `command_buffer` is recording on the Gpu that owns `layout`, the Resource Table was
    // allocated with the set zero layout of every Pipeline Layout this Gpu compiles, and `table`
    // outlives the call.
    unsafe {
        resolver.device().cmd_bind_descriptor_sets(
            command_buffer,
            bind_point,
            layout,
            0,
            &table,
            &[],
        );
    }
}

/// Binds `layout` at set zero with the Resource Table, and pushes `writes` at set one.
pub fn bind_descriptors(
    commands: &Commands,
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    bind_point: vk::PipelineBindPoint,
    layout: vk::PipelineLayout,
    writes: &[vk::WriteDescriptorSet<'_>],
) {
    bind_table(resolver, command_buffer, bind_point, layout);
    if !writes.is_empty() {
        push_descriptors(commands, command_buffer, bind_point, layout, writes);
    }
}

/// Records the Set 1 Descriptors of `writes` into `command_buffer`.
///
/// Set 1 is a push Descriptor set, so its Descriptors live in the recording, and `layout` must be
/// the Pipeline Layout the bound Pipeline was compiled with.
fn push_descriptors(
    commands: &Commands,
    command_buffer: vk::CommandBuffer,
    bind_point: vk::PipelineBindPoint,
    layout: vk::PipelineLayout,
    writes: &[vk::WriteDescriptorSet<'_>],
) {
    // SAFETY: `command_buffer` is recording on the Gpu that owns `layout`, and `writes` and the
    // Descriptors it points at outlive the call.
    unsafe {
        commands.push_descriptor.cmd_push_descriptor_set(
            command_buffer,
            bind_point,
            layout,
            1,
            writes,
        );
    }
}

/// Records a Draw Call of `groups` mesh shader workgroups.
pub fn draw_mesh_tasks(commands: &Commands, command_buffer: vk::CommandBuffer, groups: [u32; 3]) {
    // SAFETY: `command_buffer` is recording inside a Render Pass that a mesh Pipeline is bound to.
    unsafe {
        commands
            .mesh_shader
            .cmd_draw_mesh_tasks(command_buffer, groups[0], groups[1], groups[2]);
    }
}

/// Records `count` Draw Calls that read their workgroups from `buffer`.
pub fn draw_mesh_tasks_indirect(
    commands: &Commands,
    command_buffer: vk::CommandBuffer,
    buffer: vk::Buffer,
    count: u32,
) {
    let stride = u32::try_from(size_of::<vk::DrawMeshTasksIndirectCommandEXT>())
        .expect("a mesh draw command fits a stride");
    // SAFETY: `command_buffer` is recording inside a Render Pass that a mesh Pipeline is bound to,
    // and `buffer` holds `count` mesh draw commands of `stride` bytes from offset zero.
    unsafe {
        commands
            .mesh_shader
            .cmd_draw_mesh_tasks_indirect(command_buffer, buffer, 0, count, stride);
    }
}

/// Records the Build of one Acceleration Structure.
pub fn build_acceleration_structure(
    commands: &Commands,
    command_buffer: vk::CommandBuffer,
    info: &vk::AccelerationStructureBuildGeometryInfoKHR<'_>,
    ranges: &[vk::AccelerationStructureBuildRangeInfoKHR],
) {
    let infos = [*info];
    // SAFETY: `command_buffer` is recording on the Gpu that owns the structure `info` names,
    // `infos` and `ranges` outlive the call, and `ranges` holds one range list for the single
    // Geometry of `info`.
    unsafe {
        commands
            .acceleration_structure
            .cmd_build_acceleration_structures(command_buffer, &infos, &[ranges]);
    }
}

/// Records the write of the compacted size of each of `structures` into `pool`.
pub fn write_compaction_sizes(
    commands: &Commands,
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    pool: vk::QueryPool,
    structures: &[vk::AccelerationStructureKHR],
) {
    let count = u32::try_from(structures.len()).expect("the query holds every structure");
    // SAFETY: `command_buffer` is recording on the Gpu that owns `pool` and every structure of
    // `structures`, and the pool holds at least `count` queries from index zero.
    unsafe {
        resolver
            .device()
            .cmd_reset_query_pool(command_buffer, pool, 0, count);
    }
    // SAFETY: `command_buffer` is recording, `structures` outlives the call, and the pool was
    // just reset for exactly these queries.
    unsafe {
        commands
            .acceleration_structure
            .cmd_write_acceleration_structures_properties(
                command_buffer,
                structures,
                vk::QueryType::ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR,
                pool,
                0,
            );
    }
}

/// Records the copy of `source` into the compacted structure `target`.
pub fn copy_acceleration_structure(
    commands: &Commands,
    command_buffer: vk::CommandBuffer,
    source: vk::AccelerationStructureKHR,
    target: vk::AccelerationStructureKHR,
) {
    let info = vk::CopyAccelerationStructureInfoKHR::default()
        .src(source)
        .dst(target)
        .mode(vk::CopyAccelerationStructureModeKHR::CLONE);
    // SAFETY: `command_buffer` is recording on the Gpu that owns both structures, and `info`
    // outlives the call.
    unsafe {
        commands
            .acceleration_structure
            .cmd_copy_acceleration_structure(command_buffer, &info);
    }
}

/// Records a Trace of `extent` rays through the Shader Binding Table `table`.
pub fn trace_rays(
    commands: &Commands,
    command_buffer: vk::CommandBuffer,
    table: ShaderBindingTable,
    extent: vk::Extent3D,
) {
    let raygen = table.raygen(0);
    let miss = table.miss();
    let hit = table.hit();
    let callable = table.callable();
    // SAFETY: `command_buffer` is recording with the Ray Tracing Pipeline that owns `table`
    // bound, and every region above outlives the call.
    unsafe {
        commands.ray_tracing_pipeline.cmd_trace_rays(
            command_buffer,
            &raygen,
            &miss,
            &hit,
            &callable,
            extent.width,
            extent.height,
            extent.depth,
        );
    }
}
