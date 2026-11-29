use std::{ffi::CString, mem, sync::Arc};

use ash::vk;
use log::info;
use parking_lot::Mutex;

use crate::{
    BackendError,
    vulkan::{
        DropList, GpuAllocator, GpuMemoryBlock, Instance, PhysicalDevice,
        frame::{DeviceFrame, DeviceFrameWrapper},
        wrapper::DeviceWrapper,
    },
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Queue {
    pub queue: vk::Queue,
    pub family_index: u32,
}

pub struct Frame<'a> {
    device: &'a Device,
    frame: Arc<DeviceFrame>,
}

impl<'a> Frame<'a> {
    pub fn end(self) {
        self.device.end_frame(self.frame);
    }

    pub fn main_command_buffer(&self) -> vk::CommandBuffer {
        self.frame.main_cb
    }

    pub fn present_command_buffer(&self) -> vk::CommandBuffer {
        self.frame.present_cb
    }

    pub fn render_finished_semaphore(&self) -> vk::Semaphore {
        self.frame.render_finished
    }

    pub fn fence(&self) -> vk::Fence {
        self.frame.fence
    }
}

pub struct Device {
    instance: Arc<Instance>,
    device: ash::Device,
    physical_device: vk::PhysicalDevice,
    surface: Option<vk::SurfaceKHR>,
    main_queue: Queue,
    debug_utils: Option<ash::ext::debug_utils::Device>,
    allocator: Mutex<GpuAllocator>,
    drop_list: Mutex<DropList>,
    frames: [Mutex<Arc<DeviceFrame>>; 2],
}

impl Instance {
    pub fn create_device(
        self: Arc<Self>,
        physical_device: &PhysicalDevice,
    ) -> Result<Arc<Device>, BackendError> {
        Device::new(self.clone(), physical_device.clone())
    }
}

impl Device {
    #[allow(clippy::arc_with_non_send_sync)]
    fn new(
        instance: Arc<Instance>,
        physical_device: PhysicalDevice,
    ) -> Result<Arc<Self>, BackendError> {
        info!("Create Vulkan device");
        let queue_family_index = physical_device
            .find_queue(
                vk::QueueFlags::GRAPHICS | vk::QueueFlags::TRANSFER | vk::QueueFlags::COMPUTE,
            )
            .expect("Physical device supporting graphics, transfer and compute");
        let queue_info = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family_index)
            .queue_priorities(&[1.0])];
        let mut features = vk::PhysicalDeviceFeatures2::default().features(
            vk::PhysicalDeviceFeatures::default()
                .sampler_anisotropy(true)
                .shader_storage_image_extended_formats(true),
        );

        let mut physical_device_address =
            vk::PhysicalDeviceBufferDeviceAddressFeatures::default().buffer_device_address(true);
        let mut synchronization2 =
            vk::PhysicalDeviceSynchronization2Features::default().synchronization2(true);
        let mut dynamic_rendering =
            vk::PhysicalDeviceDynamicRenderingFeatures::default().dynamic_rendering(true);
        let mut timeline_sempahore =
            vk::PhysicalDeviceTimelineSemaphoreFeatures::default().timeline_semaphore(true);
        let mut descriptor_indexing = vk::PhysicalDeviceDescriptorIndexingFeatures::default()
            .runtime_descriptor_array(true)
            .shader_sampled_image_array_non_uniform_indexing(true)
            .shader_storage_image_array_non_uniform_indexing(true)
            .descriptor_binding_sampled_image_update_after_bind(true)
            .descriptor_binding_storage_image_update_after_bind(true)
            .descriptor_binding_partially_bound(true)
            .descriptor_binding_variable_descriptor_count(true);

        let mut extensions = vec![ash::khr::push_descriptor::NAME];

        if instance.handles().is_some() {
            extensions.push(ash::khr::swapchain::NAME);
        }

        let device_extensions = extensions.iter().map(|x| x.as_ptr()).collect::<Vec<_>>();
        let device_create_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_extension_names(&device_extensions)
            .push_next(&mut physical_device_address)
            .push_next(&mut synchronization2)
            .push_next(&mut dynamic_rendering)
            .push_next(&mut timeline_sempahore)
            .push_next(&mut descriptor_indexing)
            .push_next(&mut features);

        let device = DeviceWrapper::new(
            instance.instance(),
            physical_device.device(),
            &device_create_info,
        )?;

        let queue = unsafe { device.get_device_queue(queue_family_index, 0) };

        let debug_utils = instance
            .debug()
            .map(|_| ash::ext::debug_utils::Device::new(instance.instance(), &device));

        let allocator_config = gpu_alloc::Config {
            dedicated_threshold: 64 * 1024 * 1024,
            preferred_dedicated_threshold: 32 * 1024 * 1024,
            transient_dedicated_threshold: 16 * 1024 * 1024,
            starting_free_list_chunk: 256 * 1024 * 1024,
            final_free_list_chunk: 8 * 1024 * 1024,
            minimal_buddy_size: 64 * 1024,
            initial_buddy_dedicated_size: 64 * 1024 * 1024,
        };

        let allocator = GpuAllocator::new(allocator_config, unsafe {
            gpu_alloc_ash::device_properties(
                instance.instance(),
                vk::API_VERSION_1_3,
                physical_device.device(),
            )?
        });

        let surface = if let Some((display, window)) = instance.handles() {
            Some(unsafe {
                ash_window::create_surface(
                    instance.entry(),
                    instance.instance(),
                    display,
                    window,
                    None,
                )?
            })
        } else {
            None
        };

        let frame0 = DeviceFrameWrapper::new(&device, queue_family_index)?;
        let frame1 = DeviceFrameWrapper::new(&device, queue_family_index)?;
        let frames = [
            Mutex::new(Arc::new(frame0.take())),
            Mutex::new(Arc::new(frame1.take())),
        ];

        info!("Created Vulkan device: {}", physical_device.info());
        Ok(Arc::new(Self {
            instance,
            physical_device: physical_device.device(),
            frames,
            device: device.take(),
            main_queue: Queue {
                queue,
                family_index: queue_family_index,
            },
            debug_utils,
            surface,
            allocator: Mutex::new(allocator),
            drop_list: Default::default(),
        }))
    }

    pub fn instance(&self) -> &Instance {
        &self.instance
    }

    pub fn device(&self) -> &ash::Device {
        &self.device
    }

    pub fn physical_device(&self) -> vk::PhysicalDevice {
        self.physical_device
    }

    pub(crate) fn surface(&self) -> Option<vk::SurfaceKHR> {
        self.surface
    }

    pub(crate) fn main_queue(&self) -> Queue {
        self.main_queue
    }

    pub(crate) fn allocate(
        &self,
        request: gpu_alloc::Request,
    ) -> Result<GpuMemoryBlock, BackendError> {
        Ok(unsafe {
            self.allocator
                .lock()
                .alloc(gpu_alloc_ash::AshMemoryDevice::wrap(&self.device), request)
        }?)
    }

    pub(crate) fn deallocate(&self, memory: GpuMemoryBlock) {
        unsafe {
            self.allocator
                .lock()
                .dealloc(gpu_alloc_ash::AshMemoryDevice::wrap(&self.device), memory);
        }
    }

    pub(crate) fn with_drop_list(&self, cb: impl FnOnce(&mut DropList)) {
        cb(&mut self.drop_list.lock())
    }

    pub(crate) fn set_name(&self, handle: impl vk::Handle, name: &str) {
        if let Some(debug_utils) = &self.debug_utils
            && let Ok(name) = CString::new(name)
        {
            let name_info = vk::DebugUtilsObjectNameInfoEXT::default()
                .object_handle(handle)
                .object_name(&name);
            unsafe {
                let _ = debug_utils.set_debug_utils_object_name(&name_info);
            }
        }
    }

    pub fn frame(&self) -> Result<Frame<'_>, BackendError> {
        let mut frame = self.frames[0].lock();
        {
            let frame = Arc::get_mut(&mut frame).expect("Frame is in use");
            frame.wait_and_reset(&self.device, &mut self.allocator.lock())?;
        }
        Ok(Frame {
            device: self,
            frame: frame.clone(),
        })
    }

    fn end_frame(&self, frame: Arc<DeviceFrame>) {
        drop(frame);
        let mut frame = self.frames[0].lock();
        {
            let frame = Arc::get_mut(&mut frame).expect("Frame is still in use");
            frame.prepare(mem::take(&mut self.drop_list.lock()));
        }
        let mut next_frame = self.frames[1].lock();
        mem::swap(&mut frame, &mut next_frame);
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            let mut allocator = self.allocator.lock();
            self.drop_list.lock().clear(&self.device, &mut allocator);
            self.frames
                .iter()
                .map(Mutex::lock)
                .for_each(|x| x.dispose(&self.device, &mut allocator));
            allocator.cleanup(gpu_alloc_ash::AshMemoryDevice::wrap(&self.device));
            self.device.destroy_device(None);
        }
    }
}
