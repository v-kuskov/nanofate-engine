// SPDX-License-Identifier: GPL-3.0-or-later

use std::mem::ManuallyDrop;
use std::ops::Deref;

use ash::vk;

use crate::{
    BackendError,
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
                // SAFETY: `this` wraps `self` and is never dropped, so the handle field is still
                // initialized and is moved out exactly once; `self` is consumed here, so the
                // `Drop` impl below never takes it a second time.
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
                // SAFETY: `Drop::drop` runs at most once per value, and the only other place that
                // moves the handle out is `take`, which consumes `self` so `Drop` cannot follow it;
                // the field is therefore initialized here and is taken exactly once.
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
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the buffer is destroyed by the device that created it, and `info` outlives the
        // call together with the queue family slice its `'_` lifetime borrows.
        unsafe { device.create_buffer(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `buffer` is the handle taken from the `ManuallyDrop` field, which `new` filled from
    // this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_buffer(buffer, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct ImageWrapper<'a> {
        owner device: &'a ash::Device,
        handle image: vk::Image,
    }
    new(device: &'a ash::Device, info: &vk::ImageCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the image is destroyed by the device that created it, and `info`
        // outlives the call together with the queue family slice its `'_` lifetime borrows.
        unsafe { device.create_image(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `image` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_image(image, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct SamplerWrapper<'a> {
        owner device: &'a ash::Device,
        handle sampler: vk::Sampler,
    }
    new(device: &'a ash::Device, info: &vk::SamplerCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the sampler is destroyed by the device that created it, and `info`
        // outlives the call, as do the pointers it borrows through its `'_` lifetime.
        unsafe { device.create_sampler(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `sampler` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_sampler(sampler, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct QueryPoolWrapper<'a> {
        owner device: &'a ash::Device,
        handle query_pool: vk::QueryPool,
    }
    new(device: &'a ash::Device, info: &vk::QueryPoolCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the query pool is destroyed by the device that created it, and `info`
        // outlives the call.
        unsafe { device.create_query_pool(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `query_pool` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_query_pool(query_pool, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct SemaphoreWrapper<'a> {
        owner device: &'a ash::Device,
        handle semaphore: vk::Semaphore,
    }
    new(device: &'a ash::Device, info: &vk::SemaphoreCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the semaphore is destroyed by the device that created it, and `info`
        // outlives the call.
        unsafe { device.create_semaphore(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `semaphore` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_semaphore(semaphore, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct TimelineSemaphoreWrapper<'a> {
        owner device: &'a ash::Device,
        handle semaphore: vk::Semaphore,
    }
    new(device: &'a ash::Device) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the semaphore is destroyed by the device that created it; the
        // `SemaphoreTypeCreateInfo` pushed into the chain is a temporary that outlives the call.
        unsafe {
            device.create_semaphore(
                &vk::SemaphoreCreateInfo::default().push_next(
                    &mut vk::SemaphoreTypeCreateInfo::default()
                        .semaphore_type(vk::SemaphoreType::TIMELINE)
                        .initial_value(0),
                ),
                None,
            )
        }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `semaphore` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_semaphore(semaphore, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct CommandPoolWrapper<'a> {
        owner device: &'a ash::Device,
        handle pool: vk::CommandPool,
    }
    new(device: &'a ash::Device, info: &vk::CommandPoolCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the command pool is destroyed by the device that created it, and `info`
        // outlives the call.
        unsafe { device.create_command_pool(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `pool` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_command_pool(pool, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct SwapchainWrapper {
        owner loader: ash::khr::swapchain::Device,
        handle swapchain: vk::SwapchainKHR,
    }
    new(loader: ash::khr::swapchain::Device, info: &vk::SwapchainCreateInfoKHR<'_>) =
        // SAFETY: `loader` is the swapchain device loader, and it is moved into the wrapper as
        // the owner, so the swapchain is created and destroyed through the same loader; `info`
        // outlives the call, including the surface and queue family pointers it borrows.
        unsafe { loader.create_swapchain(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `swapchain` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // through this same `loader`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.loader.destroy_swapchain(swapchain, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct DescriptorSetLayoutWrapper<'a> {
        owner device: &'a ash::Device,
        handle layout: vk::DescriptorSetLayout,
    }
    new(device: &'a ash::Device, info: &vk::DescriptorSetLayoutCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the layout is destroyed by the device that created it, and `info`
        // outlives the call together with the binding slice and the flags chain its `'_` lifetime
        // borrows.
        unsafe { device.create_descriptor_set_layout(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `layout` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_descriptor_set_layout(layout, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct DescriptorPoolWrapper<'a> {
        owner device: &'a ash::Device,
        handle pool: vk::DescriptorPool,
    }
    new(device: &'a ash::Device, info: &vk::DescriptorPoolCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the pool is destroyed by the device that created it, and `info`
        // outlives the call together with the pool size slice its `'_` lifetime borrows.
        unsafe { device.create_descriptor_pool(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `pool` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_descriptor_pool(pool, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct DescriptorSetWrapper<'a> {
        owner device: &'a ash::Device,
        owner pool: vk::DescriptorPool,
        handle set: vk::DescriptorSet,
    }
    new(device: &'a ash::Device, pool: vk::DescriptorPool, info: &vk::DescriptorSetAllocateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and `info` outlives the call; the
        // caller passes the pool that `info` allocates from as `pool`, and one set layout, so the
        // returned vector holds the set that index 0 reads.
        unsafe { device.allocate_descriptor_sets(info) }.map_err(BackendError::from_vk)?[0];
    take;
    // SAFETY: `set` is the handle taken from the `ManuallyDrop` field and it was allocated from
    // `this.pool`, the pool `new` was given, and `Drop` runs once per value, so it is freed once.
    drop(|this| { let _ = unsafe { this.device.free_descriptor_sets(this.pool, &[set]) }; })
}

vulkan_wrapper! {
    pub(crate) struct PipelineLayoutWrapper<'a> {
        owner device: &'a ash::Device,
        handle layout: vk::PipelineLayout,
    }
    new(device: &'a ash::Device, info: &vk::PipelineLayoutCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the layout is destroyed by the device that created it, and `info` outlives
        // the call together with the set layout and push constant slices its `'_` lifetime borrows.
        unsafe { device.create_pipeline_layout(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `layout` is the handle taken from the `ManuallyDrop` field, which `new` filled from
    // this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_pipeline_layout(layout, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct RasterPipelineWrapper<'a> {
        owner device: &'a ash::Device,
        handle pipeline: vk::Pipeline,
    }
    new(device: &'a ash::Device, info: vk::GraphicsPipelineCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the graphics pipeline is destroyed by the device that created it; `info`
        // outlives the call, `vk::PipelineCache::null()` is the allowed "no cache" handle, and one
        // create info is passed, so the returned vector holds exactly one pipeline at index 0.
        unsafe { device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None) }
            .map_err(|(_, err)| err)
            .map_err(BackendError::from_vk)?[0];
    take;
    // SAFETY: `pipeline` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
    drop(|this| { unsafe { this.device.destroy_pipeline(pipeline, None) }; })
}

vulkan_wrapper! {
    pub(crate) struct ComputePipelineWrapper<'a> {
        owner device: &'a ash::Device,
        handle pipeline: vk::Pipeline,
    }
    new(device: &'a ash::Device, info: vk::ComputePipelineCreateInfo<'_>) =
        // SAFETY: `device` is a live handle borrowed for `'a` and stored as the owner of the new
        // handle, so the compute pipeline is destroyed by the device that created it; `info`
        // outlives the call, `vk::PipelineCache::null()` is the allowed "no cache" handle, and one
        // create info is passed, so the returned vector holds exactly one pipeline at index 0.
        unsafe { device.create_compute_pipelines(vk::PipelineCache::null(), &[info], None) }
            .map_err(|(_, err)| err)
            .map_err(BackendError::from_vk)?[0];
    take;
    // SAFETY: `pipeline` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // from this same `device`, and `Drop` runs once per value, so it is destroyed exactly once.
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
        // SAFETY: the caller contract is that `loader` was created for `device`, which `new` stores
        // as the owner and `Drop` destroys the pipeline with; `info` outlives the call,
        // `vk::DeferredOperationKHR::null()` and `vk::PipelineCache::null()` are the allowed "none"
        // handles, and one create info is passed, so index 0 of the returned vector exists.
        unsafe {
            loader.create_ray_tracing_pipelines(
                vk::DeferredOperationKHR::null(),
                vk::PipelineCache::null(),
                &[info],
                None,
            )
        }
        .map_err(|(_, err)| err)
        .map_err(BackendError::from_vk)?[0];
    take;
    // SAFETY: `pipeline` is the handle taken from the `ManuallyDrop` field, which `new` filled
    // through `loader`, and `Drop` runs once per value, so it is destroyed exactly once.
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
        // SAFETY: `entry` is a live loader reference and `info` outlives the call, including the
        // application info, layer and extension slices it borrows through its `'_` lifetime.
        unsafe { entry.create_instance(info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `instance` is the handle taken from the `ManuallyDrop` field, so it is the one `new`
    // created with a live `entry`, and `ash::Instance` has no destructor of its own, so
    // `vkDestroyInstance` runs exactly once for this handle.
    drop(|_this| { unsafe { instance.destroy_instance(None) }; })
}

vulkan_wrapper! {
    pub(crate) struct DeviceWrapper {
        handle device: ash::Device,
    }
    new(instance: &ash::Instance, physical_device: vk::PhysicalDevice, info: &vk::DeviceCreateInfo<'_>) =
        // SAFETY: `instance` is a live handle and `physical_device` was enumerated from it; `info`
        // outlives the call, and the handle is destroyed exactly once, by this wrapper's `Drop` on
        // the error path or by the owner that takes it.
        unsafe { instance.create_device(physical_device, info, None) }.map_err(BackendError::from_vk)?;
    take;
    // SAFETY: `device` is the handle taken from the `ManuallyDrop` field, and `ash::Device` has no
    // destructor of its own, so `vkDestroyDevice` runs exactly once for it; every wrapper made from
    // it holds a `&'a ash::Device` borrow, so those children drop before this value.
    drop(|_this| { unsafe { device.destroy_device(None) }; })
}
