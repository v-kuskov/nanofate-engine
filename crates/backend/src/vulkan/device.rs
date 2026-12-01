use std::{
    collections::{HashMap, HashSet},
    ffi::CString,
    fmt,
    mem::{self, ManuallyDrop},
    sync::Arc,
};

use ash::vk;
use log::info;
use parking_lot::{Mutex, RwLock};

use crate::{
    BackendError,
    vulkan::{
        BufferDataPool, BufferHandle, BufferPool, ComputePipelineHandle, ComputePipelinePool,
        DropList, GpuAllocator, GpuMemoryBlock, GraphicsPipelineHandle, GraphicsPipelinePool,
        ImageHandle, ImagePool, Instance, PhysicalDevice, SyncHandle, SyncPool,
        command_buffer::CommandBufferPool,
        frame::{DeviceFrame, DeviceFrameWrapper},
        wrapper::{DeviceWrapper, SamplerWrapper},
    },
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Queue {
    pub queue: vk::Queue,
    pub family_index: u32,
}

pub struct Frame<'a> {
    device: &'a Device,
    frame: ManuallyDrop<Arc<DeviceFrame>>,
}

impl<'a> Frame<'a> {
    pub fn end(self) {}
}

impl fmt::Debug for Frame<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frame").finish_non_exhaustive()
    }
}

impl<'a> Drop for Frame<'a> {
    fn drop(&mut self) {
        let frame = unsafe { ManuallyDrop::take(&mut self.frame) };
        self.device.end_frame(frame);
    }
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum Anisotropy {
    X2,
    X4,
    X8,
    X16,
}

impl Anisotropy {
    fn samples(self) -> usize {
        match self {
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
            Self::X16 => 16,
        }
    }
}

const LINEAR_ANISOTROPIES: [Option<Anisotropy>; 5] = [
    None,
    Some(Anisotropy::X2),
    Some(Anisotropy::X4),
    Some(Anisotropy::X8),
    Some(Anisotropy::X16),
];
const NEAREST_ANISOTROPIES: [Option<Anisotropy>; 1] = [None];

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub struct SamplerDecl {
    texel_filter: vk::Filter,
    mip_filter: vk::SamplerMipmapMode,
    address_mode: vk::SamplerAddressMode,
    anisotropy: Option<Anisotropy>,
}

impl SamplerDecl {
    fn make(texel_filter: vk::Filter, mip_filter: vk::SamplerMipmapMode) -> Self {
        Self {
            texel_filter,
            mip_filter,
            address_mode: vk::SamplerAddressMode::REPEAT,
            anisotropy: None,
        }
    }

    /// Nearest texel and mip selection.
    pub fn nearest() -> Self {
        Self::make(vk::Filter::NEAREST, vk::SamplerMipmapMode::NEAREST)
    }

    /// Linear texel filtering without mip blending.
    pub fn linear() -> Self {
        Self::make(vk::Filter::LINEAR, vk::SamplerMipmapMode::NEAREST)
    }

    /// Linear texel filtering with mip blending.
    pub fn trilinear() -> Self {
        Self::make(vk::Filter::LINEAR, vk::SamplerMipmapMode::LINEAR)
    }

    /// Trilinear filtering averaged over `anisotropy` samples.
    pub fn anisotropic(anisotropy: Anisotropy) -> Self {
        Self {
            anisotropy: Some(anisotropy),
            ..Self::trilinear()
        }
    }

    fn address_mode(mut self, address_mode: vk::SamplerAddressMode) -> Self {
        self.address_mode = address_mode;
        self
    }

    /// [`vk::SamplerAddressMode::REPEAT`].
    #[must_use]
    pub fn repeat(self) -> Self {
        self.address_mode(vk::SamplerAddressMode::REPEAT)
    }

    /// [`vk::SamplerAddressMode::CLAMP_TO_EDGE`].
    #[must_use]
    pub fn clamp(self) -> Self {
        self.address_mode(vk::SamplerAddressMode::CLAMP_TO_EDGE)
    }

    /// [`vk::SamplerAddressMode::CLAMP_TO_BORDER`].
    #[must_use]
    pub fn clamp_to_border(self) -> Self {
        self.address_mode(vk::SamplerAddressMode::CLAMP_TO_BORDER)
    }
}

pub struct Device {
    instance: Arc<Instance>,
    pub(crate) device: ash::Device,
    pub(crate) push_descriptors: ash::khr::push_descriptor::Device,
    pub(crate) mesh_shaders: ash::ext::mesh_shader::Device,
    pub(crate) physical_device: vk::PhysicalDevice,
    surface: Option<vk::SurfaceKHR>,
    main_queue: Queue,
    debug_utils: Option<ash::ext::debug_utils::Device>,
    allocator: Mutex<GpuAllocator>,
    pub(crate) command_pool: Mutex<CommandBufferPool>,
    frames: [Mutex<Arc<DeviceFrame>>; 2],
    samplers: HashMap<SamplerDecl, vk::Sampler>,
    pub(crate) buffers: RwLock<BufferPool>,
    pub(crate) images: RwLock<ImagePool>,
    pub(crate) graphics_pipelines: RwLock<GraphicsPipelinePool>,
    pub(crate) compute_pipelines: RwLock<ComputePipelinePool>,
    pub(crate) buffer_data: RwLock<BufferDataPool>,
    pub(crate) syncs: RwLock<SyncPool>,
    pub(crate) buffers_to_destroy: Mutex<HashSet<BufferHandle>>,
    pub(crate) images_to_destroy: Mutex<HashSet<ImageHandle>>,
    pub(crate) syncs_to_destroy: Mutex<HashSet<SyncHandle>>,
    pub(crate) graphics_pipelines_to_destroy: Mutex<HashSet<GraphicsPipelineHandle>>,
    pub(crate) compute_pipleines_to_destroy: Mutex<HashSet<ComputePipelineHandle>>,
}

impl Instance {
    pub fn create_device(
        self: &Arc<Self>,
        physical_device: &PhysicalDevice,
    ) -> Result<Arc<Device>, BackendError> {
        Device::new(self.clone(), physical_device.clone())
    }
}

impl fmt::Debug for Device {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Device")
            .field("physical_device", &self.physical_device)
            .field("main_queue", &self.main_queue)
            .finish_non_exhaustive()
    }
}

unsafe impl Send for Device {}
unsafe impl std::marker::Sync for Device {}

impl Device {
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
        let mut timeline_semaphore =
            vk::PhysicalDeviceTimelineSemaphoreFeatures::default().timeline_semaphore(true);
        let mut descriptor_indexing = vk::PhysicalDeviceDescriptorIndexingFeatures::default()
            .runtime_descriptor_array(true)
            .shader_sampled_image_array_non_uniform_indexing(true)
            .shader_storage_image_array_non_uniform_indexing(true)
            .descriptor_binding_sampled_image_update_after_bind(true)
            .descriptor_binding_storage_image_update_after_bind(true)
            .descriptor_binding_partially_bound(true)
            .descriptor_binding_variable_descriptor_count(true);
        // Device filtering guarantees mesh shader support.
        let mut mesh_shaders = vk::PhysicalDeviceMeshShaderFeaturesEXT::default()
            .mesh_shader(true)
            .task_shader(true);

        let mut extensions = vec![ash::khr::push_descriptor::NAME, ash::ext::mesh_shader::NAME];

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
            .push_next(&mut timeline_semaphore)
            .push_next(&mut descriptor_indexing)
            .push_next(&mut mesh_shaders)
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

        let push_descriptors = ash::khr::push_descriptor::Device::new(instance.instance(), &device);
        let mesh_shaders = ash::ext::mesh_shader::Device::new(instance.instance(), &device);

        let frame0 = DeviceFrameWrapper::new(&device)?.take();
        let frame1 = DeviceFrameWrapper::new(&device)?.take();
        let frames = [Mutex::new(Arc::new(frame0)), Mutex::new(Arc::new(frame1))];

        let samplers =
            Self::build_samplers(&device, physical_device.max_sampler_anisotropy() as usize)?
                .into_iter()
                .map(|(decl, sampler)| (decl, sampler.take()))
                .collect();

        info!("Created Vulkan device: {}", physical_device.info());
        Ok(Arc::new(Self {
            instance,
            physical_device: physical_device.device(),
            frames,
            device: device.take(),
            push_descriptors,
            mesh_shaders,
            main_queue: Queue {
                queue,
                family_index: queue_family_index,
            },
            debug_utils,
            surface,
            allocator: Mutex::new(allocator),
            command_pool: Default::default(),
            buffers: Default::default(),
            images: Default::default(),
            graphics_pipelines: Default::default(),
            compute_pipelines: Default::default(),
            buffer_data: Default::default(),
            syncs: Default::default(),
            buffers_to_destroy: Default::default(),
            images_to_destroy: Default::default(),
            syncs_to_destroy: Default::default(),
            graphics_pipelines_to_destroy: Default::default(),
            compute_pipleines_to_destroy: Default::default(),
            samplers,
        }))
    }

    pub(crate) fn instance(&self) -> &Instance {
        &self.instance
    }

    fn build_samplers(
        device: &ash::Device,
        max_anisotropy: usize,
    ) -> Result<HashMap<SamplerDecl, SamplerWrapper<'_>>, BackendError> {
        let mut samplers = HashMap::default();
        let texel_filters = [vk::Filter::LINEAR, vk::Filter::NEAREST];
        let mip_filters = [
            vk::SamplerMipmapMode::LINEAR,
            vk::SamplerMipmapMode::NEAREST,
        ];
        let address_modes = [
            vk::SamplerAddressMode::REPEAT,
            vk::SamplerAddressMode::CLAMP_TO_BORDER,
            vk::SamplerAddressMode::CLAMP_TO_EDGE,
        ];
        for texel_filter in texel_filters {
            let anisotropies: &[Option<Anisotropy>] = if texel_filter == vk::Filter::LINEAR {
                &LINEAR_ANISOTROPIES
            } else {
                &NEAREST_ANISOTROPIES
            };
            for mip_filter in mip_filters {
                for address_mode in address_modes {
                    for &anisotropy in anisotropies {
                        let key = SamplerDecl {
                            texel_filter,
                            mip_filter,
                            address_mode,
                            anisotropy,
                        };
                        let samples = anisotropy
                            .map_or(1, Anisotropy::samples)
                            .min(max_anisotropy)
                            .max(1);
                        let sampler = SamplerWrapper::new(
                            device,
                            &vk::SamplerCreateInfo::default()
                                .mag_filter(texel_filter)
                                .min_filter(texel_filter)
                                .mipmap_mode(mip_filter)
                                .address_mode_u(address_mode)
                                .address_mode_v(address_mode)
                                .address_mode_w(address_mode)
                                .anisotropy_enable(samples > 1)
                                .max_anisotropy(samples as f32)
                                .min_lod(0.0)
                                .max_lod(vk::LOD_CLAMP_NONE),
                        )?;
                        samplers.insert(key, sampler);
                    }
                }
            }
        }
        Ok(samplers)
    }

    /// Returns the pre-created sampler for `decl`.
    pub fn sampler(&self, decl: &SamplerDecl) -> vk::Sampler {
        self.samplers
            .get(decl)
            .copied()
            .expect("every sampler decl is pre-created")
    }

    pub fn device(&self) -> &ash::Device {
        &self.device
    }

    pub(crate) fn push_descriptors(&self) -> &ash::khr::push_descriptor::Device {
        &self.push_descriptors
    }

    pub(crate) fn mesh_shaders(&self) -> &ash::ext::mesh_shader::Device {
        &self.mesh_shaders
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

    pub fn begin_frame(&self) -> Result<Frame<'_>, BackendError> {
        let mut frame = self.frames[0].lock();
        {
            let frame = Arc::get_mut(&mut frame).expect("Frame is in use");
            frame.wait_and_reset(&self.device, &mut self.allocator.lock())?;
        }
        Ok(Frame {
            device: self,
            frame: ManuallyDrop::new(frame.clone()),
        })
    }

    fn end_frame(&self, frame: Arc<DeviceFrame>) {
        unsafe {
            self.device
                .queue_submit2(
                    self.main_queue.queue,
                    &[vk::SubmitInfo2::default()],
                    frame.fence,
                )
                .expect("frame completion submit must succeed");
        }
        drop(frame);
        let mut frame = self.frames[0].lock();
        {
            let mut drop_list = DropList::default();

            let mut buffers = self.buffers.write();
            let mut buffer_data = self.buffer_data.write();
            let mut images = self.images.write();
            let mut graphics_pipelines = self.graphics_pipelines.write();
            let mut compute_pipelines = self.compute_pipelines.write();
            let mut syncs = self.syncs.write();
            self.buffers_to_destroy.lock().drain().for_each(|handle| {
                if let Some(buffer) = buffers.remove(handle) {
                    drop_list.add_buffer(buffer);
                }
                if let Some(data) = buffer_data.remove(handle) {
                    unsafe { data.dispose(&mut drop_list) };
                }
            });
            self.images_to_destroy.lock().drain().for_each(|handle| {
                if let Some(image) = images.remove(handle) {
                    image.dispose(&mut drop_list);
                }
            });
            self.graphics_pipelines_to_destroy
                .lock()
                .drain()
                .for_each(|handle| {
                    if let Some(pipeline) = graphics_pipelines.remove(handle) {
                        pipeline.inner.dispose(&mut drop_list);
                    }
                });
            self.compute_pipleines_to_destroy
                .lock()
                .drain()
                .for_each(|handle| {
                    if let Some(pipeline) = compute_pipelines.remove(handle) {
                        pipeline.inner.dispose(&mut drop_list);
                    }
                });
            self.syncs_to_destroy.lock().drain().for_each(|handle| {
                if let Some(semaphore) = syncs.remove(handle) {
                    drop_list.add_semaphore(semaphore);
                }
            });
            let frame = Arc::get_mut(&mut frame).expect("Frame is still in use");
            frame.push_drop_list(drop_list);
            frame.swap_command_pool(&mut self.command_pool.lock());
        }
        let mut next_frame = self.frames[1].lock();
        mem::swap(&mut *frame, &mut *next_frame);
    }

    pub(crate) fn allocate_command_buffer(&self) -> Result<vk::CommandBuffer, BackendError> {
        self.command_pool
            .lock()
            .allocate(&self.device, self.main_queue.family_index)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            let mut allocator = self.allocator.lock();
            let mut drop_list = DropList::default();
            self.frames.iter().map(Mutex::lock).for_each(|mut x| {
                Arc::get_mut(&mut x)
                    .unwrap()
                    .dispose(&self.device, &mut allocator)
            });
            self.samplers.values().for_each(|&sampler| {
                self.device.destroy_sampler(sampler, None);
            });
            self.buffers
                .write()
                .drain()
                .for_each(|(_, buffer)| drop_list.add_buffer(buffer));
            self.buffer_data.write().drain().for_each(|(_, data)| {
                data.dispose(&mut drop_list);
            });
            self.images
                .write()
                .drain()
                .for_each(|(_, image)| image.dispose(&mut drop_list));
            self.graphics_pipelines
                .write()
                .drain()
                .for_each(|(_, pipeline)| pipeline.inner.dispose(&mut drop_list));
            self.compute_pipelines
                .write()
                .drain()
                .for_each(|(_, pipeline)| pipeline.inner.dispose(&mut drop_list));
            self.syncs
                .get_mut()
                .drain()
                .for_each(|(_, semaphore)| drop_list.add_semaphore(semaphore));
            drop_list.clear(&self.device, &mut allocator);
            self.command_pool.lock().dispose(&self.device);
            allocator.cleanup(gpu_alloc_ash::AshMemoryDevice::wrap(&self.device));
            self.device.destroy_device(None);
            if let Some(surface) = self.surface.take() {
                let loader = ash::khr::surface::Instance::new(
                    self.instance.entry(),
                    self.instance.instance(),
                );
                loader.destroy_surface(surface, None);
            }
        }
    }
}
