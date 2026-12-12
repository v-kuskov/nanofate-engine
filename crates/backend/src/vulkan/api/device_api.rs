// SPDX-License-Identifier: GPL-3.0-or-later

//! The recording surface of the Gpu, declared once for every recorder.

use super::{
    Attachment, Barrier, BufferCopy, CommandBuffer, Dispatches, ImageCopy, ImageRegion, RenderPass,
    Traces,
};
use crate::{
    BackendError,
    vulkan::{
        AccelerationStructureBuild, AccelerationStructureHandle, BufferHandle,
        CompactionQueryHandle, ComputePipelineHandle, Descriptor, ImageHandle, Label, Profiler,
        RayTracingPipelineHandle, ZoneHandle, ZoneScope,
    },
};

mod sealed {
    use super::CommandBuffer;

    /// The one way a recorder reaches the Command Buffer it records into.
    ///
    /// The module is private, so a caller outside this crate cannot name the trait, cannot
    /// implement it, and cannot reach the Command Buffer behind a recorder.
    pub trait Recording<'a> {
        /// The Command Buffer this recorder records into.
        fn recording(&self) -> &CommandBuffer<'a>;

        /// The Command Buffer this recorder records into, for the methods that open a pass.
        fn recording_mut(&mut self) -> &mut CommandBuffer<'a>;
    }
}

impl<'a> sealed::Recording<'a> for CommandBuffer<'a> {
    fn recording(&self) -> &CommandBuffer<'a> {
        self
    }

    fn recording_mut(&mut self) -> &mut CommandBuffer<'a> {
        self
    }
}

impl<'a> GraphicsDeviceApi<'a> for CommandBuffer<'a> {}

/// The recording surface of the Gpu.
///
/// It holds every way a caller records work: barriers, copies, Render Passes, ray tracing work,
/// Dispatches and Profiler Zones. Each method forwards to the Command Buffer the recorder holds, so
/// two recorders record the same way.
///
/// The trait is sealed. The accessor that returns the Command Buffer is private to the crate, so a
/// caller can call every recording method but cannot reach the Command Buffer behind a recorder.
pub trait GraphicsDeviceApi<'a>: sealed::Recording<'a> {
    /// Records the barriers of `barriers` as one pipeline barrier.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::barrier`] returns.
    fn barrier(&self, barriers: &[Barrier]) -> Result<(), BackendError> {
        self.recording().barrier(barriers)
    }

    /// Measures the Gpu time of `zone` from here until the returned scope drops.
    ///
    /// # Panics
    ///
    /// Panics when `zone` was declared by another Profiler.
    fn profile(&self, profiler: &Profiler, zone: ZoneHandle) -> ZoneScope<'a> {
        self.recording().profile(profiler, zone)
    }

    /// Marks the recorded Gpu work from here until the returned label drops.
    ///
    /// # Panics
    ///
    /// Panics when `name` holds a nul byte.
    fn label(&self, name: &str) -> Label<'a> {
        self.recording().label(name)
    }

    /// Copies the regions of `regions` from the buffer `src` into the buffer `dst`.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::copy_buffer_to_buffer`] returns.
    fn copy_buffer_to_buffer(
        &self,
        src: BufferHandle,
        dst: BufferHandle,
        regions: &[BufferCopy],
    ) -> Result<(), BackendError> {
        self.recording().copy_buffer_to_buffer(src, dst, regions)
    }

    /// Copies the regions of `regions` from the buffer `src` into the Image `dst`.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::copy_buffer_to_image`] returns.
    fn copy_buffer_to_image(
        &self,
        src: BufferHandle,
        dst: ImageHandle,
        regions: &[ImageCopy],
    ) -> Result<(), BackendError> {
        self.recording().copy_buffer_to_image(src, dst, regions)
    }

    /// Copies the regions of `regions` from the Image `src` into the buffer `dst`.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::copy_image_to_buffer`] returns.
    fn copy_image_to_buffer(
        &self,
        src: ImageHandle,
        dst: BufferHandle,
        regions: &[ImageCopy],
    ) -> Result<(), BackendError> {
        self.recording().copy_image_to_buffer(src, dst, regions)
    }

    /// Copies the regions of `regions` from the Image `src` into the Image `dst`.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::copy_image_to_image`] returns.
    fn copy_image_to_image(
        &self,
        src: ImageHandle,
        dst: ImageHandle,
        regions: &[ImageRegion],
    ) -> Result<(), BackendError> {
        self.recording().copy_image_to_image(src, dst, regions)
    }

    /// Binds a Compute Pipeline, its push Descriptors and the Resource Table for Dispatch.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::bind_compute`] returns.
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries.
    fn bind_compute(
        &mut self,
        pipeline: ComputePipelineHandle,
        descriptors: &[Descriptor],
    ) -> Result<Dispatches<'_, 'a>, BackendError> {
        self.recording_mut().bind_compute(pipeline, descriptors)
    }

    /// Binds a Ray Tracing Pipeline, its push Descriptors and the Resource Table for Trace.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::bind_ray_tracing`] returns.
    ///
    /// # Panics
    ///
    /// Panics if `descriptors` holds more than sixteen entries.
    fn bind_ray_tracing(
        &mut self,
        pipeline: RayTracingPipelineHandle,
        descriptors: &[Descriptor],
    ) -> Result<Traces<'_, 'a>, BackendError> {
        self.recording_mut().bind_ray_tracing(pipeline, descriptors)
    }

    /// Builds, or rebuilds, every Acceleration Structure of `builds`.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::build_acceleration_structures`] returns.
    fn build_acceleration_structures(
        &self,
        builds: &[AccelerationStructureBuild<'_>],
    ) -> Result<(), BackendError> {
        self.recording().build_acceleration_structures(builds)
    }

    /// Writes the compacted sizes of `sources` into the query `query`.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::write_compaction_sizes`] returns.
    fn write_compaction_sizes(
        &self,
        query: CompactionQueryHandle,
        sources: &[AccelerationStructureHandle],
    ) -> Result<(), BackendError> {
        self.recording().write_compaction_sizes(query, sources)
    }

    /// Copies each Acceleration Structure of `pairs` into its compacted form.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::compact_acceleration_structures`] returns.
    fn compact_acceleration_structures(
        &self,
        pairs: &[(AccelerationStructureHandle, AccelerationStructureHandle)],
    ) -> Result<(), BackendError> {
        self.recording().compact_acceleration_structures(pairs)
    }

    /// Begins a Render Pass over the given Attachments and borrows the recording.
    ///
    /// # Errors
    ///
    /// Returns what [`CommandBuffer::render`] returns.
    ///
    /// # Panics
    ///
    /// Panics if `color` and `depth` are both empty, if `color` holds more than sixteen
    /// attachments, and if the Attachments do not all have the extent of the first one.
    fn render(
        &mut self,
        color: &[Attachment],
        depth: Option<Attachment>,
    ) -> Result<RenderPass<'_, 'a>, BackendError> {
        self.recording_mut().render(color, depth)
    }
}
