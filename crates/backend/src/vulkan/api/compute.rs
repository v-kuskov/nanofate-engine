// SPDX-License-Identifier: GPL-3.0-or-later

use std::{fmt, mem};

use ash::vk;

use super::{Barrier, CommandBuffer, Descriptor};
use crate::{
    BackendError,
    vulkan::{BufferSlice, ComputePipelineHandle, Label, Profiler, ZoneHandle, ZoneScope},
};

/// Recording context bound to one Compute Pipeline.
///
/// It is handed out by [`CommandBuffer::bind_compute`], which binds the pipeline, its
/// push Descriptors and the Resource Table. It borrows the recording exclusively, so a Dispatch
/// cannot outlive the submission it belongs to, no other recording can happen while it is alive,
/// and a Dispatch cannot be recorded without that binding.
pub struct Dispatches<'s, 'a> {
    command_buffer: &'s mut CommandBuffer<'a>,
    workgroup_size: [u32; 3],
}
impl fmt::Debug for Dispatches<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dispatches")
            .field("workgroup_size", &self.workgroup_size)
            .finish_non_exhaustive()
    }
}
impl<'s, 'a> Dispatches<'s, 'a> {
    /// Measures the Gpu time of `zone` from here until the returned scope drops.
    ///
    /// # Panics
    ///
    /// Panics when `zone` was declared by another Profiler.
    pub fn profile(&self, profiler: &Profiler, zone: ZoneHandle) -> ZoneScope<'a> {
        self.command_buffer.profile(profiler, zone)
    }

    /// Marks the recorded Gpu work from here until the returned label drops.
    ///
    /// # Panics
    ///
    /// Panics when `name` holds a nul byte.
    pub fn label(&self, name: &str) -> Label<'a> {
        self.command_buffer.label(name)
    }

    /// Records `barriers` between the Dispatches recorded so far and those that follow.
    ///
    /// The binding stays live across the barrier, so a chain that writes one Image and reads the
    /// other binds once, as long as both Dispatches take the same Descriptor variants.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::barrier`] returns.
    pub fn barrier(&self, barriers: &[Barrier]) -> Result<(), BackendError> {
        self.command_buffer.barrier(barriers)
    }

    /// Records one Dispatch over `invocations`, rounded up to whole Workgroups.
    ///
    /// # Panics
    ///
    /// Panics when a dimension of `invocations` starts more workgroups than
    /// [`GraphicsLimits::max_compute_grid`](crate::GraphicsLimits::max_compute_grid) allows.
    pub fn dispatch(&self, invocations: [u32; 3]) {
        let limits = self.command_buffer.device.limits();
        let mut workgroups = [0; 3];
        for axis in 0..3 {
            workgroups[axis] = invocations[axis].div_ceil(self.workgroup_size[axis]);
            assert!(
                workgroups[axis] <= limits.max_compute_grid[axis],
                "one Dispatch starts at most {} workgroups per dimension",
                limits.max_compute_grid[axis]
            );
        }
        // SAFETY: `self.command_buffer` belongs to this device and is in the recording state,
        // because a `Dispatches` is only handed out to record into, and the workgroup counts were
        // checked against the device limits above.
        unsafe {
            self.command_buffer.device.raw().cmd_dispatch(
                self.command_buffer.command_buffer,
                workgroups[0],
                workgroups[1],
                workgroups[2],
            )
        }
    }

    /// Records one Dispatch whose grid the Gpu reads from a Buffer.
    ///
    /// `arguments` names the entry to read, which holds three `u32` values, in order: the workgroup
    /// counts of the three dimensions. A Dispatch reads one grid per call, where a Draw Call runs
    /// once per entry of its slice, so `arguments` holds exactly one entry. It needs
    /// [`BufferDecl::indirect`](crate::BufferDecl::indirect), and the host writes it before
    /// the command runs. A grid the Gpu reads cannot be checked against
    /// [`GraphicsLimits::max_compute_grid`](crate::GraphicsLimits::max_compute_grid).
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidBufferHandle`] when `arguments` names no live Buffer.
    ///
    /// # Panics
    ///
    /// Panics when `arguments` does not hold exactly one `vk::DispatchIndirectCommand`, so a
    /// Buffer of several grids is sliced once per Dispatch.
    pub fn dispatch_indirect(&self, arguments: BufferSlice) -> Result<(), BackendError> {
        let size = mem::size_of::<vk::DispatchIndirectCommand>() as u32;
        assert_eq!(
            arguments.size, size,
            "one indirect Dispatch reads one grid, so `arguments` holds one entry"
        );
        let buffer = self.command_buffer.buffer(arguments.buffer)?;
        // SAFETY: `self.command_buffer` belongs to this device and is in the recording state. The
        // `buffer` handle was resolved from the live pool for this device, and the slice covers
        // one `vk::DispatchIndirectCommand` as asserted above, which is the region a
        // `BufferSlice` promises lies inside its buffer.
        unsafe {
            self.command_buffer.device.raw().cmd_dispatch_indirect(
                self.command_buffer.command_buffer,
                buffer,
                arguments.offset as _,
            )
        }
        Ok(())
    }
}

impl<'a> CommandBuffer<'a> {
    /// Binds a Compute Pipeline, its push Descriptors and the Resource Table for Dispatch.
    ///
    /// An empty `descriptors` pushes nothing, so whatever the previous Bind pushed stays bound. It
    /// stays bound for this pipeline only if the two declare the same push Descriptors, which is
    /// what a caller rebinding the same layout relies on.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError::InvalidComputePipelineHandle`] when `pipeline` is not live, and
    /// [`BackendError::InvalidImageHandle`] or [`BackendError::InvalidBufferHandle`] when a
    /// descriptor names a resource that is not live. Returns any Vulkan error raised while
    /// creating an image view for a descriptor.
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use backend::{CommandBuffer, ComputePipelineHandle};
    ///
    /// fn dispatch(
    ///     command_buffer: &mut CommandBuffer,
    ///     pipeline: ComputePipelineHandle,
    /// ) -> Result<(), backend::BackendError> {
    ///     command_buffer
    ///         .bind_compute(pipeline, &[])?
    ///         .dispatch([1920, 1080, 1]);
    ///     Ok(())
    /// }
    /// ```
    pub fn bind_compute(
        &mut self,
        pipeline: ComputePipelineHandle,
        descriptors: &[Descriptor],
    ) -> Result<Dispatches<'_, 'a>, BackendError> {
        let pipeline = self
            .pools
            .compute_pipelines
            .get(pipeline)
            .ok_or(BackendError::InvalidComputePipelineHandle(pipeline))?;
        let workgroup_size = pipeline.workgroup_size();
        self.bind_descriptors(pipeline, vk::PipelineBindPoint::COMPUTE, descriptors)?;
        self.bind_resource_table(pipeline, vk::PipelineBindPoint::COMPUTE);
        Ok(Dispatches {
            command_buffer: self,
            workgroup_size,
        })
    }
}
