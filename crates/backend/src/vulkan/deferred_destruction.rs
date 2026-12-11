// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;

use crate::vulkan::{GpuAllocator, GpuMemoryBlock};

#[derive(Debug, Default)]
pub(crate) struct DeferredDestruction {
    acceleration_structures: Vec<vk::AccelerationStructureKHR>,
    buffers: Vec<vk::Buffer>,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    pipelines: Vec<(vk::Pipeline, vk::PipelineLayout)>,
    set_layouts: Vec<vk::DescriptorSetLayout>,
    semaphores: Vec<vk::Semaphore>,
    query_pools: Vec<vk::QueryPool>,
    memory: Vec<GpuMemoryBlock>,
}

impl DeferredDestruction {
    pub(crate) fn add_acceleration_structure(&mut self, structure: vk::AccelerationStructureKHR) {
        self.acceleration_structures.push(structure);
    }

    pub(crate) fn add_buffer(&mut self, buffer: vk::Buffer) {
        self.buffers.push(buffer);
    }

    pub(crate) fn add_image(&mut self, image: vk::Image) {
        self.images.push(image);
    }

    pub(crate) fn add_view(&mut self, view: vk::ImageView) {
        self.views.push(view);
    }

    pub(crate) fn add_pipeline(&mut self, pipeline: vk::Pipeline, layout: vk::PipelineLayout) {
        self.pipelines.push((pipeline, layout));
    }

    pub(crate) fn add_set_layout(&mut self, set_layout: vk::DescriptorSetLayout) {
        self.set_layouts.push(set_layout);
    }

    pub(crate) fn add_semaphore(&mut self, semaphore: vk::Semaphore) {
        self.semaphores.push(semaphore);
    }

    pub(crate) fn add_query_pool(&mut self, query_pool: vk::QueryPool) {
        self.query_pools.push(query_pool);
    }

    pub(crate) fn add_memory(&mut self, memory: GpuMemoryBlock) {
        self.memory.push(memory);
    }

    pub(crate) fn merge(&mut self, mut other: Self) {
        self.acceleration_structures
            .append(&mut other.acceleration_structures);
        self.buffers.append(&mut other.buffers);
        self.images.append(&mut other.images);
        self.views.append(&mut other.views);
        self.pipelines.append(&mut other.pipelines);
        self.set_layouts.append(&mut other.set_layouts);
        self.semaphores.append(&mut other.semaphores);
        self.query_pools.append(&mut other.query_pools);
        self.memory.append(&mut other.memory);
    }

    pub(crate) fn clear(
        &mut self,
        device: &ash::Device,
        acceleration_structure: &ash::khr::acceleration_structure::Device,
        allocator: &mut GpuAllocator,
    ) {
        // SAFETY: every handle in the lists below was created on `device` and with default
        // allocation callbacks, which the `None` passed here matches. `clear` runs from
        // `FrameState::wait_and_reset` after the Frame waited on the semaphores of the work that
        // could use these resources, so no pending command buffer references a handle, and
        // `drain` takes each handle once, so none is freed twice.
        unsafe {
            for structure in self.acceleration_structures.drain(..) {
                acceleration_structure.destroy_acceleration_structure(structure, None);
            }
            for (pipeline, layout) in self.pipelines.drain(..) {
                device.destroy_pipeline(pipeline, None);
                device.destroy_pipeline_layout(layout, None);
            }
            for set_layout in self.set_layouts.drain(..) {
                device.destroy_descriptor_set_layout(set_layout, None);
            }
            for view in self.views.drain(..) {
                device.destroy_image_view(view, None);
            }
            for image in self.images.drain(..) {
                device.destroy_image(image, None);
            }
            for buffer in self.buffers.drain(..) {
                device.destroy_buffer(buffer, None);
            }
            for semaphore in self.semaphores.drain(..) {
                device.destroy_semaphore(semaphore, None);
            }
            for query_pool in self.query_pools.drain(..) {
                device.destroy_query_pool(query_pool, None);
            }
            for block in self.memory.drain(..) {
                allocator.dealloc(gpu_alloc_ash::AshMemoryDevice::wrap(device), block);
            }
        }
    }
}
