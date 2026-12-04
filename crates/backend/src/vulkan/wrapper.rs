use std::mem::ManuallyDrop;
use std::ops::Deref;

use ash::vk;

use crate::{
    BackendError,
    error::VkResultExt,
    vulkan::{GpuMemoryBlock, GraphicsDevice},
};

macro_rules! vulkan_wrapper {
    (
        $vis:vis struct $name:ident $(<$life:lifetime>)? {
            $(owner $owner:ident : $owner_ty:ty,)*
            handle $handle:ident : $handle_ty:ty $(,)?
        }
        new($($new_args:tt)*) = $create:expr;
        take;
        drop(|$self_name:ident| $drop_body:block)
    ) => {
        vulkan_wrapper!(@common $vis struct $name $(<$life>)? {
            $(owner $owner: $owner_ty,)*
            handle $handle: $handle_ty
        }
        new($($new_args)*) = $create;
        drop(|$self_name| $drop_body));

        impl $(<$life>)? $name $(<$life>)? {
            pub(crate) fn take(self) -> $handle_ty {
                let mut this = ManuallyDrop::new(self);
                unsafe { ManuallyDrop::take(&mut this.$handle) }
            }
        }
    };
    (
        $vis:vis struct $name:ident $(<$life:lifetime>)? {
            $(owner $owner:ident : $owner_ty:ty,)*
            handle $handle:ident : $handle_ty:ty $(,)?
        }
        new($($new_args:tt)*) = $create:expr;
        drop(|$self_name:ident| $drop_body:block)
    ) => {
        vulkan_wrapper!(@common $vis struct $name $(<$life>)? {
            $(owner $owner: $owner_ty,)*
            handle $handle: $handle_ty
        }
        new($($new_args)*) = $create;
        drop(|$self_name| $drop_body));
    };
    (@common
        $vis:vis struct $name:ident $(<$life:lifetime>)? {
            $(owner $owner:ident : $owner_ty:ty,)*
            handle $handle:ident : $handle_ty:ty $(,)?
        }
        new($($new_args:tt)*) = $create:expr;
        drop(|$self_name:ident| $drop_body:block)
    ) => {
        #[must_use]
        $vis struct $name $(<$life>)? {
            $($owner: $owner_ty,)*
            $handle: ManuallyDrop<$handle_ty>,
        }

        impl $(<$life>)? $name $(<$life>)? {
            pub(crate) fn new($($new_args)*) -> Result<Self, BackendError> {
                let $handle: $handle_ty = $create;
                Ok(Self { $($owner,)* $handle: ManuallyDrop::new($handle) })
            }
        }

        impl $(<$life>)? Drop for $name $(<$life>)? {
            fn drop(&mut self) {
                let $self_name = self;
                let $handle = unsafe { ManuallyDrop::take(&mut $self_name.$handle) };
                $drop_body
            }
        }

        impl $(<$life>)? Deref for $name $(<$life>)? {
            type Target = $handle_ty;

            fn deref(&self) -> &Self::Target {
                &self.$handle
            }
        }
    };
}

vulkan_wrapper! {
    pub(crate) struct BufferWrapper<'a> {
        owner device: &'a ash::Device,
        handle buffer: vk::Buffer,
    }
    new(device: &'a ash::Device, info: &vk::BufferCreateInfo<'_>) =
        unsafe { device.create_buffer(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_buffer(buffer, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct ImageWrapper<'a> {
        owner device: &'a ash::Device,
        handle image: vk::Image,
    }
    new(device: &'a ash::Device, info: &vk::ImageCreateInfo<'_>) =
        unsafe { device.create_image(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_image(image, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct SamplerWrapper<'a> {
        owner device: &'a ash::Device,
        handle sampler: vk::Sampler,
    }
    new(device: &'a ash::Device, info: &vk::SamplerCreateInfo<'_>) =
        unsafe { device.create_sampler(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_sampler(sampler, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct FenceWrapper<'a> {
        owner device: &'a ash::Device,
        handle fence: vk::Fence,
    }
    new(device: &'a ash::Device, info: &vk::FenceCreateInfo<'_>) =
        unsafe { device.create_fence(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_fence(fence, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct QueryPoolWrapper<'a> {
        owner device: &'a ash::Device,
        handle query_pool: vk::QueryPool,
    }
    new(device: &'a ash::Device, info: &vk::QueryPoolCreateInfo<'_>) =
        unsafe { device.create_query_pool(info, None) }.vk()?;
    drop(|this| { unsafe { this.device.destroy_query_pool(query_pool, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct SemaphoreWrapper<'a> {
        owner device: &'a ash::Device,
        handle semaphore: vk::Semaphore,
    }
    new(device: &'a ash::Device, info: &vk::SemaphoreCreateInfo<'_>) =
        unsafe { device.create_semaphore(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_semaphore(semaphore, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct TimelineSemaphoreWrapper<'a> {
        owner device: &'a ash::Device,
        handle semaphore: vk::Semaphore,
    }
    new(device: &'a ash::Device) =
        unsafe {
            device.create_semaphore(
                &vk::SemaphoreCreateInfo::default().push_next(
                    &mut vk::SemaphoreTypeCreateInfo::default()
                        .semaphore_type(vk::SemaphoreType::TIMELINE)
                        .initial_value(0),
                ),
                None,
            )
        }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_semaphore(semaphore, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct CommandPoolWrapper<'a> {
        owner device: &'a ash::Device,
        handle pool: vk::CommandPool,
    }
    new(device: &'a ash::Device, info: &vk::CommandPoolCreateInfo<'_>) =
        unsafe { device.create_command_pool(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_command_pool(pool, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct SwapchainWrapper {
        owner loader: ash::khr::swapchain::Device,
        handle swapchain: vk::SwapchainKHR,
    }
    new(loader: ash::khr::swapchain::Device, info: &vk::SwapchainCreateInfoKHR<'_>) =
        unsafe { loader.create_swapchain(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.loader.destroy_swapchain(swapchain, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct DescriptorSetLayoutWrapper<'a> {
        owner device: &'a ash::Device,
        handle layout: vk::DescriptorSetLayout,
    }
    new(device: &'a ash::Device, info: &vk::DescriptorSetLayoutCreateInfo<'_>) =
        unsafe { device.create_descriptor_set_layout(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_descriptor_set_layout(layout, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct DescriptorPoolWrapper<'a> {
        owner device: &'a ash::Device,
        handle pool: vk::DescriptorPool,
    }
    new(device: &'a ash::Device, info: &vk::DescriptorPoolCreateInfo<'_>) =
        unsafe { device.create_descriptor_pool(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_descriptor_pool(pool, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct DescriptorSetWrapper<'a> {
        owner device: &'a ash::Device,
        owner pool: vk::DescriptorPool,
        handle set: vk::DescriptorSet,
    }
    new(device: &'a ash::Device, pool: vk::DescriptorPool, info: &vk::DescriptorSetAllocateInfo<'_>) =
        unsafe { device.allocate_descriptor_sets(info) }.vk()?[0];
    take;
    drop(|this| { let _ = unsafe { this.device.free_descriptor_sets(this.pool, &[set]) }; })
}

vulkan_wrapper! {
    pub(crate) struct PipelineLayoutWrapper<'a> {
        owner device: &'a ash::Device,
        handle layout: vk::PipelineLayout,
    }
    new(device: &'a ash::Device, info: &vk::PipelineLayoutCreateInfo<'_>) =
        unsafe { device.create_pipeline_layout(info, None) }.vk()?;
    take;
    drop(|this| { unsafe { this.device.destroy_pipeline_layout(layout, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct RasterPipelineWrapper<'a> {
        owner device: &'a ash::Device,
        handle pipeline: vk::Pipeline,
    }
    new(device: &'a ash::Device, info: vk::GraphicsPipelineCreateInfo<'_>) =
        unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) }
            .map_err(|(_, err)| err)
            .vk()?[0];
    take;
    drop(|this| { unsafe { this.device.destroy_pipeline(pipeline, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct ComputePipelineWrapper<'a> {
        owner device: &'a ash::Device,
        handle pipeline: vk::Pipeline,
    }
    new(device: &'a ash::Device, info: vk::ComputePipelineCreateInfo<'_>) =
        unsafe { device.create_compute_pipelines(vk::PipelineCache::null(), &[info], None) }
            .map_err(|(_, err)| err)
            .vk()?[0];
    take;
    drop(|this| { unsafe { this.device.destroy_pipeline(pipeline, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct RayTracingPipelineWrapper<'a> {
        owner device: &'a ash::Device,
        handle pipeline: vk::Pipeline,
    }
    new(
        device: &'a ash::Device,
        loader: &ash::khr::ray_tracing_pipeline::Device,
        info: vk::RayTracingPipelineCreateInfoKHR<'_>,
    ) =
        unsafe {
            loader.create_ray_tracing_pipelines(
                vk::DeferredOperationKHR::null(),
                vk::PipelineCache::null(),
                &[info],
                None,
            )
        }
        .map_err(|(_, err)| err)
        .vk()?[0];
    take;
    drop(|this| { unsafe { this.device.destroy_pipeline(pipeline, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct MemoryWrapper<'a> {
        owner device: &'a GraphicsDevice,
        handle memory: GpuMemoryBlock,
    }
    new(device: &'a GraphicsDevice, request: gpu_alloc::Request) =
        device.allocate(request)?;
    take;
    drop(|this| { this.device.deallocate(memory); })
}

vulkan_wrapper! {
    pub(crate) struct InstanceWrapper {
        handle instance: ash::Instance,
    }
    new(entry: &ash::Entry, info: &vk::InstanceCreateInfo<'_>) =
        unsafe { entry.create_instance(info, None) }.vk()?;
    take;
    drop(|_this| { unsafe { instance.destroy_instance(None) }; })
}

vulkan_wrapper! {
    pub(crate) struct DeviceWrapper {
        handle device: ash::Device,
    }
    new(instance: &ash::Instance, physical_device: vk::PhysicalDevice, info: &vk::DeviceCreateInfo<'_>) =
        unsafe { instance.create_device(physical_device, info, None) }.vk()?;
    take;
    drop(|_this| { unsafe { device.destroy_device(None) }; })
}
