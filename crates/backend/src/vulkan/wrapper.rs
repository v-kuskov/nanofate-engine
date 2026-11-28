use std::ops::Deref;

use ash::vk;

use crate::{
    BackendError,
    vulkan::{Device, GpuMemoryBlock},
};

#[must_use]
pub struct BufferWrapper<'a> {
    device: &'a ash::Device,
    buffer: vk::Buffer,
}

impl<'a> BufferWrapper<'a> {
    pub fn new(
        device: &'a ash::Device,
        info: &vk::BufferCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let buffer = unsafe { device.create_buffer(info, None) }?;
        Ok(Self { device, buffer })
    }

    pub fn take(self) -> vk::Buffer {
        let buffer = self.buffer;
        std::mem::forget(self);
        buffer
    }
}

impl Drop for BufferWrapper<'_> {
    fn drop(&mut self) {
        unsafe { self.device.destroy_buffer(self.buffer, None) };
    }
}

impl Deref for BufferWrapper<'_> {
    type Target = vk::Buffer;

    fn deref(&self) -> &Self::Target {
        &self.buffer
    }
}

#[must_use]
pub struct ImageWrapper<'a> {
    device: &'a ash::Device,
    image: vk::Image,
}

impl<'a> ImageWrapper<'a> {
    pub fn new(
        device: &'a ash::Device,
        info: &vk::ImageCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let image = unsafe { device.create_image(info, None) }?;
        Ok(Self { device, image })
    }

    pub fn take(self) -> vk::Image {
        let image = self.image;
        std::mem::forget(self);
        image
    }
}

impl Drop for ImageWrapper<'_> {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image(self.image, None) };
    }
}

impl Deref for ImageWrapper<'_> {
    type Target = vk::Image;

    fn deref(&self) -> &Self::Target {
        &self.image
    }
}

#[must_use]
pub struct SemaphoreWrapper<'a> {
    device: &'a ash::Device,
    semaphore: vk::Semaphore,
}

impl<'a> SemaphoreWrapper<'a> {
    pub fn new(
        device: &'a ash::Device,
        info: &vk::SemaphoreCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let semaphore = unsafe { device.create_semaphore(info, None) }?;
        Ok(Self { device, semaphore })
    }

    pub fn take(self) -> vk::Semaphore {
        let semaphore = self.semaphore;
        std::mem::forget(self);
        semaphore
    }
}

impl Drop for SemaphoreWrapper<'_> {
    fn drop(&mut self) {
        unsafe { self.device.destroy_semaphore(self.semaphore, None) };
    }
}

impl Deref for SemaphoreWrapper<'_> {
    type Target = vk::Semaphore;

    fn deref(&self) -> &Self::Target {
        &self.semaphore
    }
}

#[must_use]
pub struct SwapchainWrapper {
    loader: ash::khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
}

impl SwapchainWrapper {
    pub fn new(
        loader: ash::khr::swapchain::Device,
        info: &vk::SwapchainCreateInfoKHR<'_>,
    ) -> Result<Self, BackendError> {
        let swapchain = unsafe { loader.create_swapchain(info, None) }?;
        Ok(Self { loader, swapchain })
    }

    pub fn take(self) -> vk::SwapchainKHR {
        let swapchain = self.swapchain;
        std::mem::forget(self);
        swapchain
    }
}

impl Drop for SwapchainWrapper {
    fn drop(&mut self) {
        unsafe { self.loader.destroy_swapchain(self.swapchain, None) };
    }
}

impl Deref for SwapchainWrapper {
    type Target = vk::SwapchainKHR;

    fn deref(&self) -> &Self::Target {
        &self.swapchain
    }
}

#[must_use]
pub struct ViewWrapper<'a> {
    device: &'a ash::Device,
    view: vk::ImageView,
}

impl<'a> ViewWrapper<'a> {
    pub fn new(
        device: &'a ash::Device,
        info: &vk::ImageViewCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let view = unsafe { device.create_image_view(info, None) }?;
        Ok(Self { device, view })
    }

    pub fn take(self) -> vk::ImageView {
        let view = self.view;
        std::mem::forget(self);
        view
    }
}

impl Drop for ViewWrapper<'_> {
    fn drop(&mut self) {
        unsafe { self.device.destroy_image_view(self.view, None) };
    }
}

impl Deref for ViewWrapper<'_> {
    type Target = vk::ImageView;

    fn deref(&self) -> &Self::Target {
        &self.view
    }
}

#[must_use]
pub struct DescriptorSetLayoutWrapper<'a> {
    device: &'a ash::Device,
    layout: vk::DescriptorSetLayout,
}

impl<'a> DescriptorSetLayoutWrapper<'a> {
    pub fn new(
        device: &'a ash::Device,
        info: &vk::DescriptorSetLayoutCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let layout = unsafe { device.create_descriptor_set_layout(info, None) }?;
        Ok(Self { device, layout })
    }

    pub fn take(self) -> vk::DescriptorSetLayout {
        let layout = self.layout;
        std::mem::forget(self);
        layout
    }
}

impl Drop for DescriptorSetLayoutWrapper<'_> {
    fn drop(&mut self) {
        unsafe { self.device.destroy_descriptor_set_layout(self.layout, None) };
    }
}

impl Deref for DescriptorSetLayoutWrapper<'_> {
    type Target = vk::DescriptorSetLayout;

    fn deref(&self) -> &Self::Target {
        &self.layout
    }
}

#[must_use]
pub struct PipelineLayoutWrapper<'a> {
    device: &'a ash::Device,
    layout: vk::PipelineLayout,
}

impl<'a> PipelineLayoutWrapper<'a> {
    pub fn new(
        device: &'a ash::Device,
        layout: &vk::PipelineLayoutCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let layout = unsafe { device.create_pipeline_layout(layout, None) }?;
        Ok(Self { device, layout })
    }

    pub fn take(self) -> vk::PipelineLayout {
        let layout = self.layout;
        std::mem::forget(self);
        layout
    }
}

impl<'a> Drop for PipelineLayoutWrapper<'a> {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}

impl<'a> Deref for PipelineLayoutWrapper<'a> {
    type Target = vk::PipelineLayout;

    fn deref(&self) -> &Self::Target {
        &self.layout
    }
}

#[must_use]
pub struct RasterPipelineWrapper<'a> {
    device: &'a ash::Device,
    pipeline: vk::Pipeline,
}

impl<'a> RasterPipelineWrapper<'a> {
    pub fn new(
        device: &'a ash::Device,
        info: vk::GraphicsPipelineCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let pipeline =
            unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) }
                .map_err(|(_, err)| err)?[0];
        Ok(Self { device, pipeline })
    }

    pub fn take(self) -> vk::Pipeline {
        let piepline = self.pipeline;
        std::mem::forget(self);
        piepline
    }
}

impl<'a> Deref for RasterPipelineWrapper<'a> {
    type Target = vk::Pipeline;

    fn deref(&self) -> &Self::Target {
        &self.pipeline
    }
}

impl<'a> Drop for RasterPipelineWrapper<'a> {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
        }
    }
}

#[must_use]
pub struct ComputePipelineWrapper<'a> {
    device: &'a ash::Device,
    pipeline: vk::Pipeline,
}

impl<'a> ComputePipelineWrapper<'a> {
    pub fn new(
        device: &'a ash::Device,
        info: vk::ComputePipelineCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let pipeline =
            unsafe { device.create_compute_pipelines(vk::PipelineCache::null(), &[info], None) }
                .map_err(|(_, err)| err)?[0];
        Ok(Self { device, pipeline })
    }

    pub fn take(self) -> vk::Pipeline {
        let piepline = self.pipeline;
        std::mem::forget(self);
        piepline
    }
}

impl<'a> Drop for ComputePipelineWrapper<'a> {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_pipeline(self.pipeline, None);
        }
    }
}

impl<'a> Deref for ComputePipelineWrapper<'a> {
    type Target = vk::Pipeline;

    fn deref(&self) -> &Self::Target {
        &self.pipeline
    }
}

#[must_use]
pub struct MemoryWrapper<'a> {
    device: &'a Device,
    memory: GpuMemoryBlock,
}

impl<'a> MemoryWrapper<'a> {
    pub fn new(device: &'a Device, request: gpu_alloc::Request) -> Result<Self, BackendError> {
        let memory = device.allocate(request)?;
        Ok(Self { device, memory })
    }

    pub fn take(self) -> GpuMemoryBlock {
        let memory = unsafe { std::ptr::read(&self.memory) };
        std::mem::forget(self);
        memory
    }
}

impl Drop for MemoryWrapper<'_> {
    fn drop(&mut self) {
        let memory = unsafe { std::ptr::read(&self.memory) };
        self.device.deallocate(memory);
    }
}

impl Deref for MemoryWrapper<'_> {
    type Target = GpuMemoryBlock;

    fn deref(&self) -> &Self::Target {
        &self.memory
    }
}

#[must_use]
pub struct InstanceWrapper {
    instance: ash::Instance,
}

impl InstanceWrapper {
    pub fn new(
        entry: &ash::Entry,
        info: &vk::InstanceCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let instance = unsafe { entry.create_instance(info, None) }?;
        Ok(Self { instance })
    }

    pub fn take(self) -> ash::Instance {
        let instance = unsafe { std::ptr::read(&self.instance) };
        std::mem::forget(self);
        instance
    }
}

impl Drop for InstanceWrapper {
    fn drop(&mut self) {
        unsafe { self.instance.destroy_instance(None) };
    }
}

impl Deref for InstanceWrapper {
    type Target = ash::Instance;

    fn deref(&self) -> &Self::Target {
        &self.instance
    }
}

#[must_use]
pub struct DeviceWrapper {
    device: ash::Device,
}

impl DeviceWrapper {
    pub fn new(
        instance: &ash::Instance,
        physical_device: vk::PhysicalDevice,
        info: &vk::DeviceCreateInfo<'_>,
    ) -> Result<Self, BackendError> {
        let device = unsafe { instance.create_device(physical_device, info, None) }?;
        Ok(Self { device })
    }

    pub fn take(self) -> ash::Device {
        let device = unsafe { std::ptr::read(&self.device) };
        std::mem::forget(self);
        device
    }
}

impl Drop for DeviceWrapper {
    fn drop(&mut self) {
        unsafe { self.device.destroy_device(None) };
    }
}

impl Deref for DeviceWrapper {
    type Target = ash::Device;

    fn deref(&self) -> &Self::Target {
        &self.device
    }
}
