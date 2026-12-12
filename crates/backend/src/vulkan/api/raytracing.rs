// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use arrayvec::ArrayVec;
use ash::vk;
use smallvec::SmallVec;

use super::barrier::Transition;
use super::{Barrier, BufferAccess, CommandBuffer, Descriptor, MAX_BUILDS};
use crate::{
    BackendError,
    vulkan::{
        AccelerationStructureBuild, AccelerationStructureHandle, BufferSlice, BuildMode,
        CompactionQueryHandle, MAX_GEOMETRIES, RayTracingPipelineHandle, ShaderBindingTable,
    },
};

/// Recording context bound to one Ray Tracing Pipeline.
///
/// It is handed out by [`CommandBuffer::bind_ray_tracing`], which binds the pipeline, its
/// push Descriptors and the Resource Table. It borrows the recording exclusively, so a Trace cannot
/// outlive the submission it belongs to and no other recording can happen while it is alive.
pub struct Traces<'s, 'a> {
    command_buffer: &'s mut CommandBuffer<'a>,
    table: ShaderBindingTable,
}
impl fmt::Debug for Traces<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Traces").finish_non_exhaustive()
    }
}
impl Traces<'_, '_> {
    /// Records `barriers` between the Traces recorded so far and those that follow.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::barrier`] returns.
    pub fn barrier(&self, barriers: &[Barrier]) -> Result<(), BackendError> {
        self.command_buffer.barrier(barriers)
    }

    /// Records one Trace over a grid of rays, one ray generation shader invocation per cell.
    ///
    /// `raygen` names the ray generation Shader Group the Trace starts from, by its
    /// [`shader_binding_table_index`](crate::RayTracingPipelineDecl::shader_binding_table_index).
    ///
    /// # Panics
    ///
    /// Panics when `raygen` names no group of the pipeline, when a dimension of `size` is over
    /// [`GraphicsLimits::max_compute_grid`](crate::GraphicsLimits::max_compute_grid), and
    /// when `size` starts more rays than
    /// [`GraphicsLimits::max_ray_count`](crate::GraphicsLimits::max_ray_count) allows.
    pub fn trace(&self, raygen: u32, size: [u32; 3]) {
        let limits = self.command_buffer.device.limits();
        for (size, limit) in size.iter().zip(limits.max_compute_grid) {
            assert!(
                *size <= limit,
                "one Trace starts at most {limit} rays per dimension"
            );
        }
        let rays = u64::from(size[0]) * u64::from(size[1]) * u64::from(size[2]);
        let limit = u64::from(limits.max_ray_count);
        assert!(rays <= limit, "one Trace starts at most {limit} rays");
        let table = self.table;
        let raygen = table.raygen_region(raygen);
        // SAFETY: `ray_tracing_pipeline` is the ray tracing loader of this device and the command
        // buffer is recording. `table` is a local copy of the Shader Binding Table the bound
        // pipeline was built with, so the four region pointers stay valid for the call, and
        // `raygen_region` returns the region of the group the pipeline declares.
        unsafe {
            self.command_buffer
                .device
                .ray_tracing_pipeline
                .cmd_trace_rays(
                    self.command_buffer.command_buffer,
                    &raygen,
                    &table.miss,
                    &table.hit,
                    &table.callable,
                    size[0],
                    size[1],
                    size[2],
                );
        }
    }

    /// Records one Trace whose grid the Gpu reads from a Buffer.
    ///
    /// `raygen` names the ray generation Shader Group the Trace starts from, by its
    /// [`shader_binding_table_index`](crate::RayTracingPipelineDecl::shader_binding_table_index).
    /// `arguments` holds three `u32` values, in order: width, height, depth. It needs
    /// [`BufferDecl::indirect`](crate::BufferDecl::indirect) and
    /// [`BufferDecl::address`](crate::BufferDecl::address), and the host writes it before
    /// the command runs.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `arguments` names no live Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `raygen` names no group of the pipeline, and when `arguments` names a Buffer
    /// without a Device Address. A grid the Gpu reads cannot be checked against
    /// [`GraphicsLimits::max_ray_count`](crate::GraphicsLimits::max_ray_count).
    pub fn trace_indirect(&self, raygen: u32, arguments: BufferSlice) -> Result<(), BackendError> {
        let address = self
            .command_buffer
            .pools
            .buffer_data
            .get(arguments.buffer)
            .ok_or(BackendError::InvalidBufferHandle(arguments.buffer))?
            .address
            .expect("trace arguments require BufferDecl::address")
            .as_u64()
            + u64::from(arguments.offset);
        let table = self.table;
        let raygen = table.raygen_region(raygen);
        // SAFETY: `ray_tracing_pipeline` is the ray tracing loader of this device and the command
        // buffer is recording. `table` is a local copy of the Shader Binding Table the bound
        // pipeline was built with, so the four region pointers stay valid for the call. The
        // `address` is the Device Address of a live buffer, which `BufferDecl::address` gave it,
        // plus the offset of the slice the caller named.
        unsafe {
            self.command_buffer
                .device
                .ray_tracing_pipeline
                .cmd_trace_rays_indirect(
                    self.command_buffer.command_buffer,
                    &raygen,
                    &table.miss,
                    &table.hit,
                    &table.callable,
                    address,
                );
        }
        Ok(())
    }
}

impl<'a> CommandBuffer<'a> {
    /// Binds a Ray Tracing Pipeline, its push Descriptors and the Resource Table for a Trace.
    ///
    /// An empty `descriptors` pushes nothing, so whatever the previous Bind pushed stays bound. It
    /// stays bound for this pipeline only if the two declare the same push Descriptors, which is
    /// what a caller rebinding the same layout relies on.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidRayTracingPipelineHandle`] when `pipeline` is not live,
    /// [`BackendError::InvalidAccelerationStructureHandle`] when a descriptor names an Acceleration
    /// Structure that is not live, and [`BackendError::InvalidImageHandle`] or
    /// [`BackendError::InvalidBufferHandle`] when a descriptor names a resource that is not live.
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries.
    pub fn bind_ray_tracing(
        &mut self,
        pipeline: RayTracingPipelineHandle,
        descriptors: &[Descriptor],
    ) -> Result<Traces<'_, 'a>, BackendError> {
        let pipeline = self
            .pools
            .ray_tracing_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidRayTracingPipelineHandle(pipeline))?;
        let table = pipeline.shader_binding_table;
        self.bind_descriptors(
            pipeline,
            vk::PipelineBindPoint::RAY_TRACING_KHR,
            descriptors,
        )?;
        self.bind_resource_table(pipeline, vk::PipelineBindPoint::RAY_TRACING_KHR);
        Ok(Traces {
            command_buffer: self,
            table,
        })
    }

    /// Records one build of every Acceleration Structure in `builds`.
    ///
    /// A build reads the geometry its entry's declaration names and writes the structure. The
    /// scratch is the caller's: size each structure's with
    /// [`GraphicsDevice::acceleration_structure_scratch_size`](crate::GraphicsDevice::acceleration_structure_scratch_size),
    /// declare the Buffers with
    /// [`BufferDecl::storage`](crate::BufferDecl::storage) and
    /// [`BufferDecl::address`](crate::BufferDecl::address), and keep them alive until the
    /// Gpu has run the builds. Slices of one scratch Buffer serve a whole batch, so a caller
    /// suballocates them at
    /// [`GraphicsLimits::scratch_alignment`](crate::GraphicsLimits::scratch_alignment)
    /// and passes one entry per structure.
    ///
    /// The call moves each structure's storage from
    /// [`BufferAccess::AccelerationStructureRead`] to [`BufferAccess::AccelerationStructureWrite`]
    /// and back, so the caller records no barrier around the structures. It moves nothing else: a
    /// Buffer a geometry reads, and an instance Buffer a top-level structure reads, have to reach
    /// [`BufferAccess::AccelerationStructureBuildRead`] before the call.
    ///
    /// The Gpu runs the builds of one call in any order, so a top-level structure cannot read a
    /// bottom-level structure that the same call builds; record those in two calls. A call of more
    /// than eight builds is recorded as batches of eight, and the Gpu runs those batches in the
    /// order they were recorded.
    ///
    /// Scratch is not synchronized by the call: the scratch slices of one call have to be disjoint,
    /// and scratch a later call reuses needs its own barrier.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidAccelerationStructureHandle`] when an entry names a structure
    /// that is not live, and [`BackendError::InvalidBufferHandle`] when an entry names scratch or a
    /// buffer a geometry names that is not live.
    ///
    /// # Panics
    ///
    /// When an entry's scratch is smaller than its build needs, when an entry's scratch address is
    /// not aligned to
    /// [`GraphicsLimits::scratch_alignment`](crate::GraphicsLimits::scratch_alignment),
    /// when an entry's declaration differs from the one its structure was created from, and when a
    /// buffer a structure's geometry names has no Device Address.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::{
    ///     AccelerationStructureBuild, AccelerationStructureDecl, AccelerationStructureHandle,
    ///     BufferSlice, CommandBuffer,
    /// };
    ///
    /// fn build(
    ///     command_buffer: &CommandBuffer,
    ///     scene: AccelerationStructureHandle,
    ///     scratch: BufferSlice,
    ///     decl: AccelerationStructureDecl,
    /// ) -> Result<(), backend::BackendError> {
    ///     command_buffer
    ///         .build_acceleration_structures(&[AccelerationStructureBuild::new(scene, scratch, decl)])
    /// }
    /// ```
    pub fn build_acceleration_structures(
        &self,
        builds: &[AccelerationStructureBuild<'_>],
    ) -> Result<(), BackendError> {
        let alignment = u64::from(self.device.limits().scratch_alignment);
        for batch in builds.chunks(MAX_BUILDS) {
            let mut entries = ArrayVec::<_, MAX_BUILDS>::new();
            for build in batch {
                let structure = self
                    .pools
                    .acceleration_structures
                    .get(build.structure)
                    .ok_or(BackendError::InvalidAccelerationStructureHandle(
                        build.structure,
                    ))?;
                let storage = BufferSlice {
                    buffer: structure.storage,
                    offset: 0,
                    size: self
                        .pools
                        .buffer_data
                        .get(structure.storage)
                        .ok_or(BackendError::InvalidBufferHandle(structure.storage))?
                        .size,
                };
                let scratch = self
                    .pools
                    .buffer_data
                    .get(build.scratch.buffer)
                    .ok_or(BackendError::InvalidBufferHandle(build.scratch.buffer))?;
                self.device.validate_geometry(build.decl.geometry());
                if let Some(what) = structure.shape.difference(&build.decl.shape()) {
                    panic!(
                        "a Build must name the declaration the structure was created from, and {:?} differs in {what}",
                        build.structure
                    );
                }
                let sizes = self.device.build_sizes(
                    build.decl.geometry(),
                    build.decl.flags(),
                    &self.pools.buffer_data,
                )?;
                let scratch_size = match build.mode {
                    BuildMode::Build => sizes.build_scratch_size,
                    BuildMode::Update => sizes.update_scratch_size,
                };
                assert!(
                    u64::from(build.scratch.size) >= scratch_size,
                    "acceleration structure build requires {scratch_size} bytes of scratch"
                );
                let address = scratch
                    .address
                    .expect("acceleration structure scratch requires BufferDecl::address")
                    .as_u64()
                    + u64::from(build.scratch.offset);
                assert!(
                    address.is_multiple_of(alignment),
                    "acceleration structure scratch requires an address aligned to {alignment} bytes"
                );
                entries.push((storage, structure.structure, address, build));
            }
            self.structure_barriers(&entries, BufferAccess::AccelerationStructureWrite)?;
            let mut geometries = ArrayVec::<_, { MAX_BUILDS * MAX_GEOMETRIES }>::new();
            let mut geometry_spans = ArrayVec::<_, MAX_BUILDS>::new();
            for (_, _, _, build) in &entries {
                let start = geometries.len();
                build
                    .decl
                    .geometry()
                    .infos(&self.pools.buffer_data, &mut geometries)?;
                geometry_spans.push((start, geometries.len() - start));
            }
            let mut ranges = ArrayVec::<_, { MAX_BUILDS * MAX_GEOMETRIES }>::new();
            let mut range_spans = ArrayVec::<_, MAX_BUILDS>::new();
            for (_, _, _, build) in &entries {
                let start = ranges.len();
                build.decl.geometry().ranges(&mut ranges);
                range_spans.push((start, ranges.len() - start));
            }
            let mut infos = ArrayVec::<_, MAX_BUILDS>::new();
            let mut range_slices = ArrayVec::<_, MAX_BUILDS>::new();
            for ((entry, geometry_span), range_span) in
                entries.iter().zip(&geometry_spans).zip(&range_spans)
            {
                let (_, structure, address, build) = entry;
                infos.push(
                    vk::AccelerationStructureBuildGeometryInfoKHR::default()
                        .ty(build.decl.geometry().ty())
                        .mode(build.mode.to_vk())
                        .flags(build.decl.flags().to_vk())
                        .src_acceleration_structure(match build.mode {
                            BuildMode::Build => vk::AccelerationStructureKHR::null(),
                            BuildMode::Update => *structure,
                        })
                        .dst_acceleration_structure(*structure)
                        .geometries(&geometries[geometry_span.0..geometry_span.0 + geometry_span.1])
                        .scratch_data(vk::DeviceOrHostAddressKHR {
                            device_address: *address,
                        }),
                );
                range_slices.push(&ranges[range_span.0..range_span.0 + range_span.1]);
            }
            // SAFETY: `acceleration_structure` is the acceleration structure loader of this
            // device and the command buffer is recording. `infos`, `range_slices`, `geometries`
            // and `ranges` are locals of this function, and every structure and address in the
            // infos was resolved from the live pools of this device above.
            unsafe {
                self.device
                    .acceleration_structure
                    .cmd_build_acceleration_structures(self.command_buffer, &infos, &range_slices)
            }
            self.structure_barriers(&entries, BufferAccess::AccelerationStructureRead)?;
        }
        Ok(())
    }

    /// Records the compacted size of each structure in `sources` into `query`.
    ///
    /// The results reach [`GraphicsDevice::compaction_sizes`] once the submission that recorded
    /// this finished.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidCompactionQueryHandle`] when `query` names no live query, and
    /// [`BackendError::InvalidAccelerationStructureHandle`] when a source is not live.
    ///
    /// # Panics
    ///
    /// When `sources` does not hold one entry per result the query was created with.
    pub fn write_compaction_sizes(
        &self,
        query: CompactionQueryHandle,
        sources: &[AccelerationStructureHandle],
    ) -> Result<(), BackendError> {
        let queries = self.device.compaction_queries.read();
        let query = queries
            .get(query)
            .ok_or(BackendError::InvalidCompactionQueryHandle(query))?;
        let count = u32::try_from(sources.len())
            .expect("a compaction query holds at most u32::MAX results");
        assert_eq!(count, query.count, "the query holds one result per source");
        let mut structures = SmallVec::<[vk::AccelerationStructureKHR; MAX_BUILDS]>::new();
        for &source in sources {
            structures.push(
                self.pools
                    .acceleration_structures
                    .get(source)
                    .ok_or(BackendError::InvalidAccelerationStructureHandle(source))?
                    .structure,
            );
        }
        // SAFETY: the command buffer is recording, `query.pool` is a compaction query pool this
        // device created, and `count` was asserted equal to the number of results the query holds,
        // so both the reset and the write cover the queries the pool has. `structures` holds the
        // live handles resolved from the pool above.
        unsafe {
            self.device
                .raw()
                .cmd_reset_query_pool(self.command_buffer, query.pool, 0, count);
            self.device
                .acceleration_structure
                .cmd_write_acceleration_structures_properties(
                    self.command_buffer,
                    &structures,
                    vk::QueryType::ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR,
                    query.pool,
                    0,
                );
        }
        Ok(())
    }

    /// Records the copy of each source Acceleration Structure into its target.
    ///
    /// A source compacts only when its build used
    /// [`BuildFlags::allow_compaction`](crate::BuildFlags::allow_compaction). The target
    /// takes the size [`GraphicsDevice::compaction_sizes`] reported and the type
    /// [`GraphicsDevice::create_compacted_acceleration_structure`] gives it.
    ///
    /// # Errors
    ///
    /// [`BackendError::InvalidAccelerationStructureHandle`] when a source or a target is not live.
    pub fn compact_acceleration_structures(
        &self,
        pairs: &[(AccelerationStructureHandle, AccelerationStructureHandle)],
    ) -> Result<(), BackendError> {
        for &(source, target) in pairs {
            let source = self
                .pools
                .acceleration_structures
                .get(source)
                .ok_or(BackendError::InvalidAccelerationStructureHandle(source))?
                .structure;
            let target = self
                .pools
                .acceleration_structures
                .get(target)
                .ok_or(BackendError::InvalidAccelerationStructureHandle(target))?
                .structure;
            // SAFETY: `acceleration_structure` is the loader of this device, the command buffer is
            // recording, and both structures were resolved from the live pool of this device, so
            // they are the handles of the copy. The info is a temporary that lives for the call.
            unsafe {
                self.device
                    .acceleration_structure
                    .cmd_copy_acceleration_structure(
                        self.command_buffer,
                        &vk::CopyAccelerationStructureInfoKHR::default()
                            .src(source)
                            .dst(target)
                            .mode(vk::CopyAccelerationStructureModeKHR::COMPACT),
                    );
            }
        }
        Ok(())
    }

    fn structure_barriers(
        &self,
        entries: &ArrayVec<
            (
                BufferSlice,
                vk::AccelerationStructureKHR,
                u64,
                &AccelerationStructureBuild<'_>,
            ),
            MAX_BUILDS,
        >,
        to: BufferAccess,
    ) -> Result<(), BackendError> {
        let from = if to == BufferAccess::AccelerationStructureWrite {
            BufferAccess::AccelerationStructureRead
        } else {
            BufferAccess::AccelerationStructureWrite
        };
        let mut barriers = ArrayVec::<vk::BufferMemoryBarrier2<'_>, MAX_BUILDS>::new();
        for (storage, _, _, _) in entries {
            if let Some(barrier) = BufferAccess::transit(from, to) {
                let buffer = self.buffer(storage.buffer)?;
                barriers.push(
                    barrier
                        .buffer(buffer)
                        .offset(storage.offset as _)
                        .size(storage.size as _),
                );
            }
        }
        if barriers.is_empty() {
            return Ok(());
        }
        // SAFETY: the command buffer is recording, every buffer in `barriers` was resolved from
        // the live pool of this device, and `barriers` plus the dependency info are locals of this
        // function, so the driver reads them for the call only.
        unsafe {
            self.device.raw().cmd_pipeline_barrier2(
                self.command_buffer,
                &vk::DependencyInfo::default().buffer_memory_barriers(&barriers),
            )
        }
        Ok(())
    }
}
