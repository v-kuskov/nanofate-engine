// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::{HashMap, HashSet},
    ffi::CString,
    fmt, mem,
    sync::Arc,
};

use ash::vk;
use log::info;
use parking_lot::{Mutex, RwLock};
use smallvec::SmallVec;

use crate::{
    BackendError, PresentOutcome, Resolver, Swapchain,
    vulkan::{
        AccelerationStructureHandle, AccelerationStructurePool, BufferDataPool, BufferHandle,
        BufferPool, CompactionQueryHandle, CompactionQueryPool, ComputePipelineHandle,
        ComputePipelinePool, DeferredDestruction, GpuAllocator, GpuMemoryBlock,
        GraphicsPipelineHandle, GraphicsPipelinePool, ImageHandle, ImagePool, MeshPipelineHandle,
        MeshPipelinePool, PhysicalGraphicsDevice, RayTracingPipelineHandle, RayTracingPipelinePool,
        SubmitHandle, SyncHandle, SyncPool, VulkanInstance,
        command_buffer::CommandBufferPool,
        frame::{DeviceFrame, DeviceFrameWrapper},
        limits::GraphicsLimits,
        profiler::Profiler,
        texture::{TEXTURE_BINDING, TextureHandle, TexturePool},
        tracy,
        wrapper::{
            DescriptorPoolWrapper, DescriptorSetLayoutWrapper, DescriptorSetWrapper, DeviceWrapper,
            SamplerWrapper,
        },
    },
};

/// The most queues the Gpu opens: one for each [`Queue`] role.
pub(crate) const MAX_QUEUES: u32 = 3;

pub(crate) const RESOURCE_TABLE_CAPACITY: u32 = 16_384;

/// The role of Gpu work, and the Gpu Queue that serves it.
///
/// The Gpu opens one Gpu Queue for each role, and serves several roles from one queue when its
/// queue family offers fewer.
/// [`GraphicsDevice::frame`] records on the Main Queue, because a Frame presents.
/// [`GraphicsDevice::submit`] records on the Queue of the role it is given.
#[derive(Debug, Clone, Copy)]
pub enum Queue {
    /// Graphics and presentation. The Main Queue serves it.
    Main,
    /// Dispatches, so compute overlaps rendering. The Compute Queue serves it.
    Compute,
    /// Transfers, so uploads overlap rendering. The Transfer Queue serves it.
    Transfer,
}

impl Queue {
    fn slot(self) -> usize {
        match self {
            Queue::Main => 0,
            Queue::Compute => 1,
            Queue::Transfer => 2,
        }
    }
}

/// One queue the Gpu records submissions to.
///
/// The queue sits behind a lock, so a submission owns the queue it targets and two
/// submissions to one queue cannot interleave.
#[derive(Debug)]
pub(crate) struct GraphicsDeviceQueue {
    pub(crate) queue: Mutex<vk::Queue>,
    pub(crate) family_index: u32,
}

/// The queues the Gpu opened, and which of them serves each [`Queue`] role.
///
/// A queue family that offers fewer queues than there are roles serves several roles from one
/// queue. Those roles share its lock, so their work runs in the order it was submitted.
#[derive(Debug)]
pub(crate) struct Queues {
    opened: Vec<GraphicsDeviceQueue>,
    roles: [usize; MAX_QUEUES as usize],
}

impl Queues {
    fn new(device: &ash::Device, family_index: u32, count: u32) -> Self {
        let opened = (0..count)
            .map(|index| GraphicsDeviceQueue {
                // SAFETY: `device` was created from a `DeviceCreateInfo` that requested
                // `count` queues of `family_index`, and `index` runs below `count`, so each
                // index names a queue the device actually opened.
                queue: Mutex::new(unsafe { device.get_device_queue(family_index, index) }),
                family_index,
            })
            .collect::<Vec<_>>();
        let last = opened.len() - 1;
        Self {
            roles: [0, last.min(1), last.min(2)],
            opened,
        }
    }

    pub(crate) fn role(&self, role: Queue) -> &GraphicsDeviceQueue {
        &self.opened[self.roles[role.slot()]]
    }

    pub(crate) fn main(&self) -> &GraphicsDeviceQueue {
        self.role(Queue::Main)
    }
}

/// How many samples anisotropic filtering averages over.
///
/// A Gpu that supports fewer samples than asked for clamps the count to its
/// [`PhysicalGraphicsDevice::max_sampler_anisotropy`].
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum Anisotropy {
    /// Two samples.
    X2,
    /// Four samples.
    X4,
    /// Eight samples.
    X8,
    /// Sixteen samples.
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

/// The full sampling state that names one pre-created Sampler.
///
/// Every Sampler is created together with the Gpu, so a declaration is a key into them: it names
/// a Sampler, and no Sampler is created later. Start from [`SamplerDecl::nearest`],
/// [`SamplerDecl::linear`], [`SamplerDecl::trilinear`] or [`SamplerDecl::anisotropic`], then pick
/// the address mode.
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

    /// A Sampler that picks the nearest texel and the nearest mip.
    pub fn nearest() -> Self {
        Self::make(vk::Filter::NEAREST, vk::SamplerMipmapMode::NEAREST)
    }

    /// A Sampler that filters linearly across texels without blending mips.
    pub fn linear() -> Self {
        Self::make(vk::Filter::LINEAR, vk::SamplerMipmapMode::NEAREST)
    }

    /// A Sampler that filters linearly across texels and blends between mips.
    pub fn trilinear() -> Self {
        Self::make(vk::Filter::LINEAR, vk::SamplerMipmapMode::LINEAR)
    }

    /// A Sampler that filters trilinearly and averages `anisotropy` samples.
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

    /// The same declaration with [`vk::SamplerAddressMode::REPEAT`], tiling the image.
    #[must_use]
    pub fn repeat(self) -> Self {
        self.address_mode(vk::SamplerAddressMode::REPEAT)
    }

    /// The same declaration with [`vk::SamplerAddressMode::CLAMP_TO_EDGE`], holding the edge
    /// texels.
    #[must_use]
    pub fn clamp(self) -> Self {
        self.address_mode(vk::SamplerAddressMode::CLAMP_TO_EDGE)
    }

    /// The same declaration with [`vk::SamplerAddressMode::CLAMP_TO_BORDER`], reading the border
    /// color outside the image.
    #[must_use]
    pub fn clamp_to_border(self) -> Self {
        self.address_mode(vk::SamplerAddressMode::CLAMP_TO_BORDER)
    }
}

/// Every resource pool a recording can name, behind the one lock that gates recording.
///
/// The pools a CommandBuffer reads are held together, so a recording takes the whole set for as
/// long as it records and a creation or a destruction takes the whole set for its own duration.
/// A recording therefore cannot name a pool it did not lock, and no creation can slip between two
/// pools a recording reads.
#[derive(Default)]
pub(crate) struct ResourcePools {
    pub(crate) buffers: BufferPool,
    pub(crate) buffer_data: BufferDataPool,
    pub(crate) images: ImagePool,
    pub(crate) graphics_pipelines: GraphicsPipelinePool,
    pub(crate) mesh_pipelines: MeshPipelinePool,
    pub(crate) compute_pipelines: ComputePipelinePool,
    pub(crate) ray_tracing_pipelines: RayTracingPipelinePool,
    pub(crate) acceleration_structures: AccelerationStructurePool,
    pub(crate) syncs: SyncPool,
}

/// The renderer's access to one Gpu.
///
/// A Gpu owns the Gpu Queues, the memory allocator, the Frames, the pre-created Samplers and every
/// resource pool. Resources leave through Deferred Destruction: a destroy call only queues the
/// resource, and a later Frame frees it once the Gpu finished the work that could use it.
///
/// The Gpu keeps the Vulkan Instance that opened it alive and, when that Vulkan Instance carries
/// native handles, presents through the surface it created.
pub struct GraphicsDevice {
    instance: Arc<VulkanInstance>,
    pub(crate) device: ash::Device,
    pub(crate) ray_tracing_pipeline: ash::khr::ray_tracing_pipeline::Device,
    pub(crate) acceleration_structure: ash::khr::acceleration_structure::Device,
    pub(crate) push_descriptor: ash::khr::push_descriptor::Device,
    pub(crate) mesh_shader: ash::ext::mesh_shader::Device,
    pub(crate) physical_device: vk::PhysicalDevice,
    pub(crate) limits: GraphicsLimits,
    surface: Option<vk::SurfaceKHR>,
    queues: Queues,
    debug_utils: Option<ash::ext::debug_utils::Device>,
    #[cfg(feature = "tracy")]
    calibrated_timestamps: Option<ash::ext::calibrated_timestamps::Device>,
    pub(crate) query_pools_to_destroy: Mutex<Vec<vk::QueryPool>>,
    pub(crate) semaphores_to_destroy: Mutex<Vec<vk::Semaphore>>,
    allocator: Mutex<GpuAllocator>,
    pub(crate) command_pool: Mutex<CommandBufferPool>,
    frames: [Mutex<Arc<DeviceFrame>>; 2],
    samplers: HashMap<SamplerDecl, vk::Sampler>,
    pub(crate) pools: RwLock<ResourcePools>,
    pub(crate) compaction_queries: RwLock<CompactionQueryPool>,
    pub(crate) textures: RwLock<TexturePool>,
    pub(crate) buffers_to_destroy: Mutex<HashSet<BufferHandle>>,
    pub(crate) images_to_destroy: Mutex<HashSet<ImageHandle>>,
    pub(crate) syncs_to_destroy: Mutex<HashSet<SyncHandle>>,
    pub(crate) graphics_pipelines_to_destroy: Mutex<HashSet<GraphicsPipelineHandle>>,
    pub(crate) mesh_pipelines_to_destroy: Mutex<HashSet<MeshPipelineHandle>>,
    pub(crate) compute_pipelines_to_destroy: Mutex<HashSet<ComputePipelineHandle>>,
    pub(crate) ray_tracing_pipelines_to_destroy: Mutex<HashSet<RayTracingPipelineHandle>>,
    pub(crate) acceleration_structures_to_destroy: Mutex<HashSet<AccelerationStructureHandle>>,
    pub(crate) compaction_queries_to_destroy: Mutex<HashSet<CompactionQueryHandle>>,
    pub(crate) textures_to_destroy: Mutex<HashSet<TextureHandle>>,
    pub(crate) dirty_textures: Mutex<HashSet<TextureHandle>>,
    pub(crate) bindless_descriptor_set_layout: vk::DescriptorSetLayout,
    bindless_descriptor_pool: vk::DescriptorPool,
    pub(crate) bindless_descriptor_set: vk::DescriptorSet,
}

impl VulkanInstance {
    /// Opens the Gpu on `physical_device`, sharing this Vulkan Instance with it.
    ///
    /// The Gpu comes up with one Gpu Queue for graphics, transfer and compute, with the
    /// extensions and features the backend draws on -- timeline Syncs, synchronization2,
    /// dynamic rendering, descriptor indexing, device addresses, push descriptors and mesh
    /// shaders -- and with every [`SamplerDecl`] pre-created. The Swapchain extension is enabled
    /// only when this Vulkan Instance was created with native handles.
    ///
    /// # Errors
    /// Returns an error when the Gpu rejects the requested extensions or features, and when
    /// creating the surface, the allocator, the Frames or the Samplers fails.
    ///
    /// # Panics
    /// Panics when the Physical Gpu has no queue family with graphics, transfer and compute:
    /// [`VulkanInstance::physical_graphics_devices`] is expected to have filtered such a Gpu out already.
    ///
    /// # Examples
    /// ```no_run
    /// use backend::{VulkanInstance, VulkanInstanceDecl};
    ///
    /// # fn main() -> Result<(), backend::BackendError> {
    /// let instance = VulkanInstance::new(VulkanInstanceDecl::new("nanofate"))?;
    /// let physical_graphics_devices = instance.physical_graphics_devices()?;
    /// let physical_device = physical_graphics_devices.first().expect("a Physical Gpu");
    /// let device = instance.clone().create_graphics_device(physical_device)?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn create_graphics_device(
        self: &Arc<Self>,
        physical_device: &PhysicalGraphicsDevice,
    ) -> Result<Arc<GraphicsDevice>, BackendError> {
        GraphicsDevice::new(self.clone(), physical_device.clone())
    }
}

impl fmt::Debug for GraphicsDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GraphicsDevice")
            .field("physical_device", &self.physical_device)
            .field("queues", &self.queues)
            .finish_non_exhaustive()
    }
}

// SAFETY: the handles this Gpu holds are plain values whose driver state is externally
// synchronized, and the backend reaches its mutable state through its own locks: the resource
// pools are one `RwLock` over every pool a recording reads, the texture pool and the compaction
// queries are `RwLock`s of their own, the destruction queues and the allocator are `Mutex`es, and
// every submission holds the queue lock of the queue it targets. Moving the Gpu to another thread
// carries no unsynchronized access with it.
unsafe impl Send for GraphicsDevice {}
// SAFETY: as for `Send`, every shared access goes through those locks or reads state that is
// fixed once `GraphicsDevice::new` returns (`samplers`, `queues`, `limits`, the descriptor
// layout), so two threads sharing the Gpu never touch one handle unsynchronized.
unsafe impl Sync for GraphicsDevice {}

impl GraphicsDevice {
    fn new(
        instance: Arc<VulkanInstance>,
        physical_device: PhysicalGraphicsDevice,
    ) -> Result<Arc<Self>, BackendError> {
        info!("Create graphics device");
        let queue_family_index = physical_device
            .queue_family()
            .expect("Physical Gpu supporting graphics, transfer and compute");
        let queue_count = physical_device.queue_count().clamp(1, MAX_QUEUES);
        let queue_priorities = [1.0f32; MAX_QUEUES as usize];
        let queue_info = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family_index)
            .queue_priorities(&queue_priorities[..queue_count as usize])];
        let mut features = vk::PhysicalDeviceFeatures2::default().features(
            vk::PhysicalDeviceFeatures::default()
                .sampler_anisotropy(true)
                .shader_storage_image_extended_formats(true),
        );

        let mut vulkan_11 =
            vk::PhysicalDeviceVulkan11Features::default().shader_draw_parameters(true);
        let mut demote_to_helper_invocation =
            vk::PhysicalDeviceShaderDemoteToHelperInvocationFeatures::default()
                .shader_demote_to_helper_invocation(true);
        let mut vulkan_12 = vk::PhysicalDeviceVulkan12Features::default()
            .buffer_device_address(true)
            .timeline_semaphore(true)
            .host_query_reset(true)
            .draw_indirect_count(true)
            .runtime_descriptor_array(true)
            .shader_sampled_image_array_non_uniform_indexing(true)
            .shader_storage_image_array_non_uniform_indexing(true)
            .descriptor_binding_sampled_image_update_after_bind(true)
            .descriptor_binding_storage_image_update_after_bind(true)
            .descriptor_binding_partially_bound(true)
            .descriptor_binding_variable_descriptor_count(true);
        let mut synchronization2 =
            vk::PhysicalDeviceSynchronization2Features::default().synchronization2(true);
        let mut dynamic_rendering =
            vk::PhysicalDeviceDynamicRenderingFeatures::default().dynamic_rendering(true);
        let mut mesh_shaders = vk::PhysicalDeviceMeshShaderFeaturesEXT::default()
            .mesh_shader(true)
            .task_shader(true);
        let mut acceleration_structure =
            vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
                .acceleration_structure(true);
        let mut ray_tracing_pipeline = vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default()
            .ray_tracing_pipeline(true)
            .ray_tracing_pipeline_trace_rays_indirect(true);
        let mut ray_query = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let mut maintenance4 = vk::PhysicalDeviceMaintenance4Features::default().maintenance4(true);

        let mut extensions = vec![
            ash::khr::push_descriptor::NAME,
            ash::ext::mesh_shader::NAME,
            ash::khr::deferred_host_operations::NAME,
            ash::khr::acceleration_structure::NAME,
            ash::khr::ray_tracing_pipeline::NAME,
            c"VK_KHR_ray_query",
        ];

        if instance.handles().is_some() {
            extensions.push(ash::khr::swapchain::NAME);
        }

        #[cfg(feature = "tracy")]
        if physical_device.calibrated_timestamps() {
            extensions.push(ash::ext::calibrated_timestamps::NAME);
        }

        let device_extensions = extensions.iter().map(|x| x.as_ptr()).collect::<Vec<_>>();
        let device_create_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_extension_names(&device_extensions)
            .push_next(&mut vulkan_11)
            .push_next(&mut vulkan_12)
            .push_next(&mut demote_to_helper_invocation)
            .push_next(&mut synchronization2)
            .push_next(&mut dynamic_rendering)
            .push_next(&mut mesh_shaders)
            .push_next(&mut acceleration_structure)
            .push_next(&mut ray_tracing_pipeline)
            .push_next(&mut ray_query)
            .push_next(&mut maintenance4)
            .push_next(&mut features);

        let device =
            DeviceWrapper::new(instance.raw(), physical_device.raw(), &device_create_info)?;

        let queues = Queues::new(&device, queue_family_index, queue_count);

        let debug_utils = instance
            .debug()
            .map(|_| ash::ext::debug_utils::Device::new(instance.raw(), &device));

        let allocator_config = gpu_alloc::Config {
            dedicated_threshold: 64 * 1024 * 1024,
            preferred_dedicated_threshold: 32 * 1024 * 1024,
            transient_dedicated_threshold: 16 * 1024 * 1024,
            starting_free_list_chunk: 256 * 1024 * 1024,
            final_free_list_chunk: 8 * 1024 * 1024,
            minimal_buddy_size: 64 * 1024,
            initial_buddy_dedicated_size: 64 * 1024 * 1024,
        };

        let allocator = GpuAllocator::new(
            allocator_config,
            // SAFETY: `physical_device` was enumerated by `instance`, so the two handles belong
            // together, and `vk::API_VERSION_1_3` is the version the Instance itself was created
            // with.
            unsafe {
                gpu_alloc_ash::device_properties(
                    instance.raw(),
                    vk::API_VERSION_1_3,
                    physical_device.raw(),
                )
            }?,
        );

        let surface = if let Some((display, window)) = instance.handles() {
            Some(
                // SAFETY: the handles come from `instance.handles()`, which the caller set from a
                // window that outlives the Instance, and `VulkanInstanceDecl::extensions` enabled
                // the platform extensions those handles need. `None` matches the default
                // allocation callbacks the Instance was created with.
                unsafe {
                    ash_window::create_surface(
                        instance.entry(),
                        instance.raw(),
                        display,
                        window,
                        None,
                    )
                }?,
            )
        } else {
            None
        };

        let ray_tracing_pipeline =
            ash::khr::ray_tracing_pipeline::Device::new(instance.raw(), &device);
        let acceleration_structure =
            ash::khr::acceleration_structure::Device::new(instance.raw(), &device);
        let push_descriptor = ash::khr::push_descriptor::Device::new(instance.raw(), &device);
        let mesh_shader = ash::ext::mesh_shader::Device::new(instance.raw(), &device);

        #[cfg(feature = "tracy")]
        let calibrated_timestamps = physical_device
            .calibrated_timestamps()
            .then(|| ash::ext::calibrated_timestamps::Device::new(instance.raw(), &device));

        // The wrappers destroy both Device Frames on every path that fails below, and `take`
        // hands them to the Gpu at the end.
        let frame0 = DeviceFrameWrapper::new(&device)?;
        let frame1 = DeviceFrameWrapper::new(&device)?;

        let samplers =
            Self::build_samplers(&device, physical_device.max_sampler_anisotropy() as usize)?
                .into_iter()
                .map(|(decl, sampler)| (decl, sampler.take()))
                .collect();

        let max_textures: u32 = RESOURCE_TABLE_CAPACITY;
        let binding_flags = [vk::DescriptorBindingFlags::UPDATE_AFTER_BIND
            | vk::DescriptorBindingFlags::PARTIALLY_BOUND
            | vk::DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT];
        let mut binding_flags_info =
            vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&binding_flags);
        let bindings = [vk::DescriptorSetLayoutBinding::default()
            .binding(TEXTURE_BINDING)
            .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
            .descriptor_count(max_textures)
            .stage_flags(vk::ShaderStageFlags::ALL)];
        let layout_info = vk::DescriptorSetLayoutCreateInfo::default()
            .flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL)
            .bindings(&bindings)
            .push_next(&mut binding_flags_info);
        let bindless_descriptor_set_layout =
            DescriptorSetLayoutWrapper::new(&device, &layout_info)?;

        let pool_sizes = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::SAMPLED_IMAGE)
            .descriptor_count(max_textures)];
        let pool_info = vk::DescriptorPoolCreateInfo::default()
            .flags(
                vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND
                    | vk::DescriptorPoolCreateFlags::FREE_DESCRIPTOR_SET,
            )
            .max_sets(1)
            .pool_sizes(&pool_sizes);
        let bindless_descriptor_pool = DescriptorPoolWrapper::new(&device, &pool_info)?;

        let layouts = [*bindless_descriptor_set_layout];
        let counts = [max_textures];
        let mut variable_counts = vk::DescriptorSetVariableDescriptorCountAllocateInfo::default()
            .descriptor_counts(&counts);
        let allocate_info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(*bindless_descriptor_pool)
            .set_layouts(&layouts)
            .push_next(&mut variable_counts);
        let bindless_descriptor_set =
            DescriptorSetWrapper::new(&device, *bindless_descriptor_pool, &allocate_info)?;

        info!("Created graphics device: {}", physical_device.info());
        Ok(Arc::new(Self {
            instance,
            physical_device: physical_device.raw(),
            limits: physical_device.limits(),
            frames: [
                Mutex::new(Arc::new(frame0.take())),
                Mutex::new(Arc::new(frame1.take())),
            ],
            ray_tracing_pipeline,
            acceleration_structure,
            push_descriptor,
            mesh_shader,
            queues,
            debug_utils,
            #[cfg(feature = "tracy")]
            calibrated_timestamps,
            query_pools_to_destroy: Default::default(),
            semaphores_to_destroy: Default::default(),
            surface,
            allocator: Mutex::new(allocator),
            command_pool: Default::default(),
            pools: Default::default(),
            compaction_queries: Default::default(),
            textures: Default::default(),
            buffers_to_destroy: Default::default(),
            images_to_destroy: Default::default(),
            syncs_to_destroy: Default::default(),
            textures_to_destroy: Default::default(),
            graphics_pipelines_to_destroy: Default::default(),
            mesh_pipelines_to_destroy: Default::default(),
            compute_pipelines_to_destroy: Default::default(),
            ray_tracing_pipelines_to_destroy: Default::default(),
            acceleration_structures_to_destroy: Default::default(),
            compaction_queries_to_destroy: Default::default(),
            dirty_textures: Default::default(),
            samplers,
            bindless_descriptor_set_layout: bindless_descriptor_set_layout.take(),
            bindless_descriptor_pool: bindless_descriptor_pool.take(),
            bindless_descriptor_set: bindless_descriptor_set.take(),
            device: device.take(),
        }))
    }

    pub(crate) fn instance(&self) -> &VulkanInstance {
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

    /// The raw Vulkan device handle, for the loaders this crate builds.
    ///
    /// The crate builds the command loader of an extension, such as
    /// `ash::ext::mesh_shader::Device`, from this handle. The Gpu keeps ownership of the
    /// handle and keeps it alive for as long as this Gpu exists.
    pub(crate) fn raw(&self) -> &ash::Device {
        &self.device
    }

    /// The Vulkan handle of the Physical Gpu this Gpu runs on.
    pub(crate) fn physical_device(&self) -> vk::PhysicalDevice {
        self.physical_device
    }

    pub(crate) fn debug_utils(&self) -> Option<&ash::ext::debug_utils::Device> {
        self.debug_utils.as_ref()
    }

    /// A device timestamp read without waiting on the Gpu.
    #[cfg(feature = "tracy")]
    pub(crate) fn device_timestamp(&self) -> Option<u64> {
        let loader = self.calibrated_timestamps.as_ref()?;
        let info =
            [vk::CalibratedTimestampInfoEXT::default().time_domain(vk::TimeDomainEXT::DEVICE)];
        // SAFETY: `loader` is the calibrated timestamps loader this Gpu created from its own
        // device, and `info` is a local array that outlives the call.
        let (timestamps, _) = unsafe { loader.get_calibrated_timestamps(&info) }.ok()?;
        timestamps.first().copied()
    }

    pub(crate) fn defer_profiler_resources(
        &self,
        query_pools: Vec<vk::QueryPool>,
        semaphores: Vec<vk::Semaphore>,
    ) {
        self.query_pools_to_destroy.lock().extend(query_pools);
        self.semaphores_to_destroy.lock().extend(semaphores);
    }

    /// The limits this Gpu puts on the work the backend records.
    ///
    /// The backend checks each of them before it records the work that would break one, so read
    /// them to size Buffers, to align Descriptor offsets, and to stay inside the grid a Dispatch or
    /// a Trace may start.
    pub fn limits(&self) -> GraphicsLimits {
        self.limits
    }

    pub(crate) fn surface(&self) -> Option<vk::SurfaceKHR> {
        self.surface
    }

    pub(crate) fn main_queue(&self) -> &GraphicsDeviceQueue {
        self.queues.main()
    }

    pub(crate) fn allocate(
        &self,
        request: gpu_alloc::Request,
    ) -> Result<GpuMemoryBlock, BackendError> {
        // SAFETY: the allocator belongs to this Gpu, and the memory device wraps the same
        // `self.device` the allocator was created for, so the block it hands out belongs to this
        // device and is freed through `deallocate` on the same one.
        Ok(unsafe {
            self.allocator
                .lock()
                .alloc(gpu_alloc_ash::AshMemoryDevice::wrap(&self.device), request)
        }?)
    }

    pub(crate) fn deallocate(&self, memory: GpuMemoryBlock) {
        // SAFETY: `memory` is a block this Gpu's allocator handed out, the memory device wraps
        // the same device, and `deallocate` consumes the block, so it is freed once and no live
        // value names it afterwards.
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
            // SAFETY: `debug_utils` was created with this device, and every caller names an
            // object that this device created. `name_info` borrows `name`, which is a local of
            // this function, so the string it points at outlives the call.
            unsafe {
                let _ = debug_utils.set_debug_utils_object_name(&name_info);
            }
        }
    }

    /// Opens the next Frame, waiting for the work that last owned its Device Frame to finish.
    ///
    /// The Frame is reset before it is handed out: it waits for its Fence, which the last
    /// Submission raised, frees what it queued for Deferred Destruction, and makes its command
    /// buffers reusable. Frames rotate, so the Frame opened here is never the one the Gpu is
    /// executing.
    ///
    /// The Frame then opens the Command Buffer it records into, from the command pool the Frame
    /// border swaps with the Frame's own pool, so the recording belongs to the Frame that frees it.
    /// This call submits that recording, marks the Frame, and presents the Acquired Image.
    ///
    /// Every Frame presents, so a Swapchain is always needed. A caller that wants no visible
    /// output builds a Swapchain over a hidden Window and ignores what it presents, and a caller
    /// that wants work which does not present records it with [`GraphicsDevice::submit`].
    ///
    /// # The resource lock
    ///
    /// The Frame holds a read lock on the Resource Pools until it is submitted or dropped. Creating
    /// a Buffer, an Image or a Sync while the Frame is open takes the write lock, so it blocks the
    /// caller forever. Create and destroy resources before the Frame opens, or after it rotates.
    /// Destroying a Buffer or an Image inside a Frame stays legal, because it only queues a handle
    /// for Deferred Destruction.
    ///
    /// # Errors
    /// Returns any error raised while waiting for the previous Frame, while resetting it, or while
    /// opening the Frame's Command Buffer.
    ///
    /// # Panics
    /// Panics when a Frame is still open on this Gpu: Frames do not nest, so the previous one has
    /// to be ended first.
    ///
    /// # Examples
    /// ```no_run
    /// use std::sync::Arc;
    ///
    /// use backend::{GraphicsDevice, Swapchain};
    ///
    /// fn render(
    ///     device: &Arc<GraphicsDevice>,
    ///     swapchain: &mut Swapchain,
    /// ) -> Result<(), backend::BackendError> {
    ///     device.frame(swapchain, &[], |image, command_buffer, resolver| {
    ///         let _ = (image, command_buffer, resolver);
    ///     })?;
    ///     Ok(())
    /// }
    /// ```
    pub fn frame<CB: FnOnce(ImageHandle, vk::CommandBuffer, &Resolver) + 'static>(
        &self,
        swapchain: &mut Swapchain,
        wait: &[SubmitHandle],
        cb: CB,
    ) -> Result<PresentOutcome, BackendError> {
        let frame = self.begin_frame()?;
        let command_buffer = self.allocate_command_buffer()?;
        // SAFETY: `command_buffer` was allocated from this Gpu's pool by
        // `allocate_command_buffer` and is not recording yet, so it can be begun, and the begin
        // info is a value that outlives the call. `ONE_TIME_SUBMIT` holds, because this call
        // submits the recording once and never records into the Command Buffer again.
        unsafe {
            self.device.begin_command_buffer(
                command_buffer,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
        }?;
        let image = match swapchain.acquire_image()? {
            crate::vulkan::swapchain::Acquired::NeedRecreate => {
                return Ok(PresentOutcome::RecreateSwapchain);
            }
            crate::vulkan::swapchain::Acquired::Image(acquired_image) => acquired_image,
        };
        self.update_texture_descriptors()?;
        let resolver = Resolver::new(
            self,
            command_buffer,
            self.pools.read(),
            &self.limits,
            &self.compaction_queries,
            self.bindless_descriptor_set,
        );

        cb(image.image(), command_buffer, &resolver);

        // The recording closes first: it writes the end timestamp of every Zone still open, which
        // is a command, so it needs the Command Buffer still recording.
        resolver.close();
        // SAFETY: `command_buffer` was begun above and is still recording, because the callback
        // and `Resolver::close` only record commands into it. This call ends it once, and the
        // Submission below is the only one that hands it to the Gpu.
        unsafe { self.device.end_command_buffer(command_buffer) }?;
        let armed = arm_sessions(&resolver);

        let waits = wait
            .iter()
            .map(|x| {
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(
                        resolver
                            .pools
                            .syncs
                            .get(x.handle)
                            .copied()
                            .expect("wait handle must be valid"),
                    )
                    .value(x.count)
                    .stage_mask(x.stage)
            })
            .chain([vk::SemaphoreSubmitInfo::default()
                .semaphore(image.acquire)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)])
            .collect::<SmallVec<[_; 8]>>();
        let triggers = std::iter::once(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(image.finished)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS),
        )
        .chain(armed.iter().map(session_signal))
        .collect::<SmallVec<[_; 8]>>();
        // `begin_frame` reset the Fence of this Device Frame, so it is unsignaled here, which
        // `vkQueueSubmit2` requires. The Submission below is the only one that raises it.
        // SAFETY: `command_buffer` was recorded on this Gpu and is not submitted yet, every
        // semaphore names a Sync this Gpu created, and the Gpu Queue is locked for the call, so
        // the Submission hands the Gpu work that belongs to it.
        let submitted = unsafe {
            self.device.queue_submit2(
                *self.main_queue().queue.lock(),
                &[vk::SubmitInfo2::default()
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(command_buffer)
                    ])
                    .wait_semaphore_infos(&waits)
                    .signal_semaphore_infos(&triggers)],
                frame.fence(),
            )
        };
        match submitted {
            Ok(()) => commit_sessions(armed),
            Err(error) => {
                fail_sessions(armed);
                return Err(error.into());
            }
        }
        // The Resolver holds the read lock on the Resource Pools, and the Frame border takes the
        // write lock to drain what the Gpu destroyed, so it goes before the border.
        drop(resolver);
        self.end_frame(frame);
        image.present()?;
        Ok(PresentOutcome::Shown)
    }

    /// Records one Command Buffer and hands it to the Gpu as one Submission.
    ///
    /// `cb` records the work: it receives the Command Buffer to record into, and the Resolver
    /// that turns backend handles into Vulkan objects. The Submission waits on the Sync Points
    /// of `wait` and signals the Sync Points of `signal`, on the Gpu Queue that `queue` names.
    ///
    /// This call never presents, so it needs no Swapchain. It records work on the Queue of the
    /// role it is given, so a caller records a Dispatch on the Compute Queue and a copy on the
    /// Transfer Queue, outside the Frame path.
    ///
    /// # The resource lock
    ///
    /// The call holds a read lock on the Resource Pools until it returns. Creating a Buffer, an
    /// Image or a Sync inside `cb` takes the write lock, so it blocks the caller forever.
    /// Create and destroy resources before this call, or after it returns. Destroying a Buffer
    /// or an Image inside `cb` stays legal, because it only queues a handle for Deferred
    /// Destruction.
    ///
    /// # Errors
    ///
    /// Returns any error raised while the Command Buffer is opened, while the Resource Table is
    /// updated, and any Vulkan error the Submission raises.
    ///
    /// # Panics
    ///
    /// Panics when a Sync Point of `wait` or `signal` names no live Sync.
    pub fn submit<CB: FnOnce(vk::CommandBuffer, &Resolver) + 'static>(
        &self,
        queue: Queue,
        wait: &[SubmitHandle],
        signal: &[SubmitHandle],
        cb: CB,
    ) -> Result<(), BackendError> {
        let command_buffer = self.allocate_command_buffer()?;
        // SAFETY: `command_buffer` was allocated from this Gpu's pool by
        // `allocate_command_buffer` and is not recording yet, so it can be begun, and the begin
        // info is a value that outlives the call. `ONE_TIME_SUBMIT` holds, because this call
        // submits the recording once and never records into the Command Buffer again.
        unsafe {
            self.device.begin_command_buffer(
                command_buffer,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
        }?;
        self.update_texture_descriptors()?;
        let resolver = Resolver::new(
            self,
            command_buffer,
            self.pools.read(),
            &self.limits,
            &self.compaction_queries,
            self.bindless_descriptor_set,
        );
        cb(command_buffer, &resolver);

        // The recording closes first: it writes the end timestamp of every Zone still open, which
        // is a command, so it needs the Command Buffer still recording.
        resolver.close();
        // SAFETY: `command_buffer` was begun above and is still recording, because the callback
        // and `Resolver::close` only record commands into it. This call ends it once, and the
        // Submission below is the only one that hands it to the Gpu.
        unsafe { self.device.end_command_buffer(command_buffer) }?;
        let armed = arm_sessions(&resolver);

        let waits = wait
            .iter()
            .map(|x| {
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(
                        resolver
                            .pools
                            .syncs
                            .get(x.handle)
                            .copied()
                            .expect("wait handle must be valid"),
                    )
                    .value(x.count)
                    .stage_mask(x.stage)
            })
            .collect::<SmallVec<[_; 8]>>();
        let triggers = signal
            .iter()
            .map(|x| {
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(
                        resolver
                            .pools
                            .syncs
                            .get(x.handle)
                            .copied()
                            .expect("wait handle must be valid"),
                    )
                    .value(x.count)
                    .stage_mask(x.stage)
            })
            .chain(armed.iter().map(session_signal))
            .collect::<SmallVec<[_; 8]>>();
        // SAFETY: `command_buffer` was recorded on this Gpu and is not submitted yet, every
        // semaphore names a Sync this Gpu created, and the Gpu Queue is locked for the call, so
        // the Submission hands the Gpu work that belongs to it. No Fence marks the Submission, so
        // a caller waits on the Sync Points it signals.
        let submitted = unsafe {
            self.device.queue_submit2(
                *self.queues.role(queue).queue.lock(),
                &[vk::SubmitInfo2::default()
                    .command_buffer_infos(&[
                        vk::CommandBufferSubmitInfo::default().command_buffer(command_buffer)
                    ])
                    .wait_semaphore_infos(&waits)
                    .signal_semaphore_infos(&triggers)],
                vk::Fence::null(),
            )
        };
        match submitted {
            Ok(()) => commit_sessions(armed),
            Err(error) => {
                fail_sessions(armed);
                return Err(error.into());
            }
        }

        Ok(())
    }

    fn begin_frame(&self) -> Result<Arc<DeviceFrame>, BackendError> {
        let mut frame = self.frames[0].lock();
        {
            let frame = Arc::get_mut(&mut frame).expect("Frame is in use");
            frame.wait_and_reset(
                &self.device,
                &self.acceleration_structure,
                &mut self.allocator.lock(),
            )?;
        }
        Ok(frame.clone())
    }

    fn end_frame(&self, frame: Arc<DeviceFrame>) {
        drop(frame);
        let mut frame = self.frames[0].lock();
        {
            let mut deferred = DeferredDestruction::default();

            let mut pools = self.pools.write();
            let mut textures = self.textures.write();
            self.buffers_to_destroy.lock().drain().for_each(|handle| {
                if let Some(buffer) = pools.buffers.remove(handle) {
                    deferred.add_buffer(buffer);
                }
                if let Some(data) = pools.buffer_data.remove(handle) {
                    // SAFETY: the handle was just removed from `pools.buffer_data`, so this is
                    // the only `BufferData` of it and its block is queued for destruction once.
                    // The buffer itself was removed above, so no live handle names the memory.
                    unsafe { data.dispose(&mut deferred) };
                }
            });
            self.images_to_destroy.lock().drain().for_each(|handle| {
                // Do not process textures, correct destruction is on user
                if let Some(image) = pools.images.remove(handle) {
                    image.dispose(&mut deferred);
                }
            });
            self.graphics_pipelines_to_destroy
                .lock()
                .drain()
                .for_each(|handle| {
                    if let Some(pipeline) = pools.graphics_pipelines.remove(handle) {
                        pipeline.inner.dispose(&mut deferred);
                    }
                });
            self.mesh_pipelines_to_destroy
                .lock()
                .drain()
                .for_each(|handle| {
                    if let Some(pipeline) = pools.mesh_pipelines.remove(handle) {
                        pipeline.inner.dispose(&mut deferred);
                    }
                });
            self.compute_pipelines_to_destroy
                .lock()
                .drain()
                .for_each(|handle| {
                    if let Some(pipeline) = pools.compute_pipelines.remove(handle) {
                        pipeline.inner.dispose(&mut deferred);
                    }
                });
            self.ray_tracing_pipelines_to_destroy
                .lock()
                .drain()
                .for_each(|handle| {
                    if let Some(pipeline) = pools.ray_tracing_pipelines.remove(handle) {
                        if let Some(table) =
                            pools.buffers.remove(pipeline.shader_binding_table.buffer)
                        {
                            deferred.add_buffer(table);
                        }
                        if let Some(data) = pools
                            .buffer_data
                            .remove(pipeline.shader_binding_table.buffer)
                        {
                            // SAFETY: the handle was just removed from `pools.buffer_data`, so
                            // this is its only `BufferData` and its block is queued for
                            // destruction once. The buffer was removed above and the pipeline
                            // that used it is being destroyed here, so nothing reads the memory.
                            unsafe { data.dispose(&mut deferred) };
                        }
                        pipeline.inner.dispose(&mut deferred);
                    }
                });
            self.acceleration_structures_to_destroy
                .lock()
                .drain()
                .for_each(|handle| {
                    if let Some(structure) = pools.acceleration_structures.remove(handle) {
                        if let Some(buffer) = pools.buffers.remove(structure.storage) {
                            deferred.add_buffer(buffer);
                        }
                        if let Some(data) = pools.buffer_data.remove(structure.storage) {
                            // SAFETY: the handle was just removed from `pools.buffer_data`, so
                            // this is its only `BufferData` and its block is queued for
                            // destruction once. The structure that read the memory is being
                            // destroyed here, so nothing reads it afterwards.
                            unsafe { data.dispose(&mut deferred) };
                        }
                        structure.dispose(&mut deferred);
                    }
                });
            self.syncs_to_destroy.lock().drain().for_each(|handle| {
                if let Some(semaphore) = pools.syncs.remove(handle) {
                    deferred.add_semaphore(semaphore);
                }
            });
            self.compaction_queries_to_destroy
                .lock()
                .drain()
                .collect::<Vec<_>>()
                .into_iter()
                .for_each(|handle| {
                    if let Some(query) = self.compaction_queries.write().remove(handle) {
                        deferred.add_query_pool(query.pool);
                    }
                });
            self.textures_to_destroy.lock().drain().for_each(|handle| {
                // It's on user to not use any invalid texture after removal.
                textures.remove(handle);
            });
            self.query_pools_to_destroy
                .lock()
                .drain(..)
                .for_each(|pool| deferred.add_query_pool(pool));
            self.semaphores_to_destroy
                .lock()
                .drain(..)
                .for_each(|semaphore| deferred.add_semaphore(semaphore));

            let frame = Arc::get_mut(&mut frame).expect("Frame is still in use");
            frame.push_deferred_destruction(deferred);
            frame.swap_command_pool(&mut self.command_pool.lock());
            // `frame` submitted the recording before it reached this border, so the Device Frame
            // now holds a Submission and the next `wait_and_reset` waits for its Fence.
            frame.mark_submitted();
        }
        let mut next_frame = self.frames[1].lock();
        mem::swap(&mut *frame, &mut *next_frame);
        tracy::frame_mark();
    }

    pub(crate) fn allocate_command_buffer(&self) -> Result<vk::CommandBuffer, BackendError> {
        self.command_pool
            .lock()
            .allocate(&self.device, self.queues.main().family_index)
    }
}

/// The Sessions one recording holds, each with the Sync Point its Submission signals.
type ArmedSessions = SmallVec<[(Profiler, usize, (vk::Semaphore, u64)); 4]>;

/// Arms every Session a recording holds, so its Submission can signal the Sync Point.
fn arm_sessions(resolver: &Resolver<'_>) -> ArmedSessions {
    resolver
        .sessions()
        .into_iter()
        .map(|(profiler, session)| {
            let armed = profiler.arm_session(session);
            (profiler, session, armed)
        })
        .collect()
}

/// The Sync Point of one armed Session, as the Submission signals it.
fn session_signal(
    &(_, _, (semaphore, value)): &(Profiler, usize, (vk::Semaphore, u64)),
) -> vk::SemaphoreSubmitInfo<'static> {
    vk::SemaphoreSubmitInfo::default()
        .semaphore(semaphore)
        .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .value(value)
}

/// Commits every Session the Submission signalled.
fn commit_sessions(armed: ArmedSessions) {
    for (profiler, session, (_, value)) in armed {
        profiler.commit_session(session, value);
    }
}

/// Kills every Session of a Submission that failed, so the Profiler replaces it.
fn fail_sessions(armed: ArmedSessions) {
    for (profiler, session, _) in armed {
        profiler.fail_session(session);
    }
}

impl Drop for GraphicsDevice {
    fn drop(&mut self) {
        // SAFETY: every handle freed here was created on `self.device` with default allocation
        // callbacks, and `device_wait_idle` returned before the first destroy, so no submitted
        // work still uses one. `Drop` runs once, the lists are drained, and the children go
        // before the surface and the device, so each handle is freed exactly once.
        unsafe {
            let _ = self.device.device_wait_idle();
            let mut allocator = self.allocator.lock();
            let mut deferred = DeferredDestruction::default();
            self.frames.iter().map(Mutex::lock).for_each(|mut x| {
                Arc::get_mut(&mut x)
                    .expect("no Frame is open while the Gpu drops, so it holds the only reference")
                    .dispose(&self.device, &self.acceleration_structure, &mut allocator)
            });
            self.samplers.values().for_each(|&sampler| {
                self.device.destroy_sampler(sampler, None);
            });
            self.device
                .free_descriptor_sets(
                    self.bindless_descriptor_pool,
                    std::slice::from_ref(&self.bindless_descriptor_set),
                )
                .ok();
            self.device
                .destroy_descriptor_pool(self.bindless_descriptor_pool, None);
            self.device
                .destroy_descriptor_set_layout(self.bindless_descriptor_set_layout, None);
            let pools = self.pools.get_mut();
            pools
                .buffers
                .drain()
                .for_each(|(_, buffer)| deferred.add_buffer(buffer));
            pools.buffer_data.drain().for_each(|(_, data)| {
                data.dispose(&mut deferred);
            });
            pools
                .images
                .drain()
                .for_each(|(_, image)| image.dispose(&mut deferred));
            pools
                .graphics_pipelines
                .drain()
                .for_each(|(_, pipeline)| pipeline.inner.dispose(&mut deferred));
            pools
                .mesh_pipelines
                .drain()
                .for_each(|(_, pipeline)| pipeline.inner.dispose(&mut deferred));
            pools
                .compute_pipelines
                .drain()
                .for_each(|(_, pipeline)| pipeline.inner.dispose(&mut deferred));
            pools
                .ray_tracing_pipelines
                .drain()
                .for_each(|(_, pipeline)| pipeline.inner.dispose(&mut deferred));
            pools
                .acceleration_structures
                .drain()
                .for_each(|(_, structure)| structure.dispose(&mut deferred));
            pools
                .syncs
                .drain()
                .for_each(|(_, semaphore)| deferred.add_semaphore(semaphore));
            self.compaction_queries
                .get_mut()
                .drain()
                .for_each(|(_, query)| deferred.add_query_pool(query.pool));
            self.query_pools_to_destroy
                .lock()
                .drain(..)
                .for_each(|pool| deferred.add_query_pool(pool));
            self.semaphores_to_destroy
                .lock()
                .drain(..)
                .for_each(|semaphore| deferred.add_semaphore(semaphore));
            deferred.clear(&self.device, &self.acceleration_structure, &mut allocator);
            self.command_pool.lock().dispose(&self.device);
            allocator.cleanup(gpu_alloc_ash::AshMemoryDevice::wrap(&self.device));
            self.device.destroy_device(None);
            if let Some(surface) = self.surface.take() {
                let loader =
                    ash::khr::surface::Instance::new(self.instance.entry(), self.instance.raw());
                loader.destroy_surface(surface, None);
            }
        }
    }
}
