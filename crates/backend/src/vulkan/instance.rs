// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::HashSet,
    ffi::{CStr, CString, c_void},
    fmt::{self, Debug, Display},
    marker::PhantomData,
    sync::Arc,
};

use ash::vk::{self, Bool32};
use log::{Level, info, log, warn};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

use crate::{
    BackendError,
    vulkan::{GraphicsLimits, wrapper::InstanceWrapper},
};

pub(crate) struct DebugUtils {
    debug_utils_loader: ash::ext::debug_utils::Instance,
    debug_callback: vk::DebugUtilsMessengerEXT,
}

/// The root driver object: it enumerates Physical Gpus and owns debug reporting.
///
/// A Vulkan Instance is shared through an [`Arc`] by everything opened from it, and it carries the
/// native display and window handles the Gpu creates its surface from. When it was created with
/// debug reporting, the driver's messages are logged and a Vulkan error panics.
pub struct VulkanInstance {
    entry: ash::Entry,
    instance: ash::Instance,
    handles: Option<(RawDisplayHandle, RawWindowHandle)>,
    debug: Option<DebugUtils>,
}

impl fmt::Debug for VulkanInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VulkanInstance")
            .field("debug", &self.debug.is_some())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct QueueFamily {
    pub(crate) index: u32,
    pub(crate) properties: vk::QueueFamilyProperties,
}

/// A graphics processor in the machine, borrowed from the Vulkan Instance that enumerated it.
///
/// The renderer opens one Gpu from it through [`VulkanInstance::create_graphics_device`].
#[derive(Debug, Clone)]
pub struct PhysicalGraphicsDevice<'a> {
    physical_device: vk::PhysicalDevice,
    properties: vk::PhysicalDeviceProperties,
    info: PhysicalGraphicsDeviceInfo,
    queue_families: Vec<QueueFamily>,
    /// Mesh shader extension with both task and mesh shader features.
    mesh_shaders: bool,
    /// Ray tracing extensions with the acceleration structure, ray tracing pipeline and ray query
    /// features.
    ray_tracing: bool,
    /// Whether the calibrated timestamps extension is available.
    #[cfg(feature = "tracy")]
    calibrated_timestamps: bool,
    /// The limits the Gpu puts on the work the backend records.
    limits: GraphicsLimits,
    owner: PhantomData<&'a VulkanInstance>,
}

/// The name of a Physical Gpu, printed as that name, and the kind of processor it is.
#[derive(Debug, Clone)]
pub struct PhysicalGraphicsDeviceInfo {
    id: String,
    device_type: vk::PhysicalDeviceType,
}

impl PhysicalGraphicsDeviceInfo {
    fn new(info: &vk::PhysicalDeviceProperties) -> Self {
        Self {
            id: info
                .device_name_as_c_str()
                .expect("the driver nul-terminates the Physical Gpu name")
                .to_str()
                .expect("the driver reports the Physical Gpu name as UTF-8")
                .to_owned(),
            device_type: info.device_type,
        }
    }

    /// The kind of processor the Physical Gpu is.
    #[must_use]
    pub fn device_type(&self) -> vk::PhysicalDeviceType {
        self.device_type
    }
}

impl Display for PhysicalGraphicsDeviceInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.id)
    }
}

impl<'a> PhysicalGraphicsDevice<'a> {
    pub(crate) fn raw(&self) -> vk::PhysicalDevice {
        self.physical_device
    }

    fn new(instance: &'a ash::Instance, physical_device: vk::PhysicalDevice) -> Self {
        let mut acceleration_structure_properties =
            vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
        let mut ray_tracing_pipeline_properties =
            vk::PhysicalDeviceRayTracingPipelinePropertiesKHR::default();
        let mut maintenance4 = vk::PhysicalDeviceMaintenance4Properties::default();
        let mut info = vk::PhysicalDeviceProperties2::default()
            .push_next(&mut acceleration_structure_properties)
            .push_next(&mut ray_tracing_pipeline_properties)
            .push_next(&mut maintenance4);
        // SAFETY: `physical_device` was enumerated by this same `instance`, and every struct the
        // query writes through `info` is a local declared above, so the chain of `p_next`
        // pointers stays valid for the call.
        unsafe { instance.get_physical_device_properties2(physical_device, &mut info) };
        let properties = info.properties;
        let limits = GraphicsLimits::new(
            &properties,
            &maintenance4,
            &acceleration_structure_properties,
            &ray_tracing_pipeline_properties,
        );
        // SAFETY: `physical_device` was enumerated by this same `instance`, so the two handles
        // belong together.
        let queue_families =
            unsafe { instance.get_physical_device_queue_family_properties(physical_device) }
                .into_iter()
                .enumerate()
                .map(|(index, properties)| QueueFamily {
                    index: index as u32,
                    properties,
                })
                .collect::<Vec<_>>();
        // SAFETY: `physical_device` was enumerated by this same `instance`, so the two handles
        // belong together.
        let device_extensions =
            unsafe { instance.enumerate_device_extension_properties(physical_device) }
                .expect("Physical Gpu extensions are enumerable");
        let has_extension = |name: &CStr| {
            device_extensions.iter().any(|extension| {
                // SAFETY: `extension_name` is the fixed-size name array of an element the driver
                // filled in, which it nul-terminates, and the element lives in
                // `device_extensions` for the whole call.
                unsafe { CStr::from_ptr(extension.extension_name.as_ptr()) == name }
            })
        };
        let mut mesh_features = vk::PhysicalDeviceMeshShaderFeaturesEXT::default();
        let mut acceleration_structure =
            vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
        let mut ray_tracing_pipeline = vk::PhysicalDeviceRayTracingPipelineFeaturesKHR::default();
        let mut ray_query = vk::PhysicalDeviceRayQueryFeaturesKHR::default();
        let mut features = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut mesh_features)
            .push_next(&mut acceleration_structure)
            .push_next(&mut ray_tracing_pipeline)
            .push_next(&mut ray_query);
        // SAFETY: `physical_device` was enumerated by this same `instance`, and every feature
        // struct the query writes through `features` is a local declared above, so the chain of
        // `p_next` pointers stays valid for the call.
        unsafe { instance.get_physical_device_features2(physical_device, &mut features) };
        let mesh_shaders = has_extension(ash::ext::mesh_shader::NAME)
            && mesh_features.mesh_shader == vk::TRUE
            && mesh_features.task_shader == vk::TRUE;
        #[cfg(feature = "tracy")]
        let calibrated_timestamps = has_extension(ash::ext::calibrated_timestamps::NAME);
        let ray_tracing = has_extension(ash::khr::deferred_host_operations::NAME)
            && has_extension(ash::khr::acceleration_structure::NAME)
            && has_extension(ash::khr::ray_tracing_pipeline::NAME)
            && has_extension(c"VK_KHR_ray_query")
            && acceleration_structure.acceleration_structure == vk::TRUE
            && ray_tracing_pipeline.ray_tracing_pipeline == vk::TRUE
            && ray_query.ray_query == vk::TRUE;
        Self {
            physical_device,
            properties,
            info: PhysicalGraphicsDeviceInfo::new(&properties),
            queue_families,
            mesh_shaders,
            ray_tracing,
            #[cfg(feature = "tracy")]
            calibrated_timestamps,
            limits,
            owner: PhantomData,
        }
    }

    /// Whether one queue family of this Physical Gpu can serve as the Gpu Queue.
    pub(crate) fn is_supported(&self) -> bool {
        self.queue_family().is_some()
    }

    /// Whether this Physical Gpu reports calibrated timestamps.
    #[cfg(feature = "tracy")]
    pub(crate) fn calibrated_timestamps(&self) -> bool {
        self.calibrated_timestamps
    }

    /// The index of the first queue family that can serve as the Gpu Queue.
    pub(crate) fn queue_family(&self) -> Option<u32> {
        self.queue_families
            .iter()
            .find(|x| {
                x.properties.queue_flags.contains(
                    vk::QueueFlags::GRAPHICS | vk::QueueFlags::TRANSFER | vk::QueueFlags::COMPUTE,
                )
            })
            .map(|x| x.index)
    }

    /// How many queues the family that serves as the Gpu Queue offers.
    pub(crate) fn queue_count(&self) -> u32 {
        self.queue_family()
            .and_then(|index| self.queue_families.iter().find(|x| x.index == index))
            .map_or(1, |x| x.properties.queue_count)
    }

    /// The highest anisotropy sample count this Physical Gpu supports.
    pub fn max_sampler_anisotropy(&self) -> f32 {
        self.properties.limits.max_sampler_anisotropy
    }

    /// A copy of the name of this Physical Gpu.
    pub fn info(&self) -> PhysicalGraphicsDeviceInfo {
        self.info.clone()
    }

    /// The limits this Physical Gpu puts on the work the backend records.
    pub fn limits(&self) -> GraphicsLimits {
        self.limits
    }
}

/// The parameters a Vulkan Instance is created from.
///
/// [`VulkanInstanceDecl::new`] starts one with just a title; [`VulkanInstanceDecl::debug`] adds
/// validation layers and the debug messenger, and [`VulkanInstanceDecl::handle`] adds the native
/// handles the Gpu creates its surface from. Without handles the Vulkan Instance is headless and
/// [`crate::GraphicsDevice::create_swapchain`] reports [`BackendError::NoSurface`].
#[derive(Debug, Clone, Copy)]
pub struct VulkanInstanceDecl<'a> {
    /// The application title reported to the driver.
    pub title: &'a str,
    /// Whether to enable validation layers and the debug messenger.
    pub debug: bool,
    /// The native display and window to present to, or `None` for a headless Vulkan Instance.
    pub handles: Option<(RawDisplayHandle, RawWindowHandle)>,
}

impl<'a> VulkanInstanceDecl<'a> {
    /// A declaration with `title`, without debug reporting or native handles.
    #[must_use]
    pub fn new(title: &'a str) -> Self {
        Self {
            title,
            debug: false,
            handles: None,
        }
    }

    /// The same declaration with validation layers and the debug messenger enabled.
    #[must_use]
    pub fn debug(mut self) -> Self {
        self.debug = true;
        self
    }

    /// The same declaration presenting to the display and window of `handle`.
    ///
    /// # Panics
    /// Panics when `handle` yields no raw display or window handle.
    #[must_use]
    pub fn handle<T: HasWindowHandle + HasDisplayHandle>(mut self, handle: T) -> Self {
        self.handles = Some((
            handle
                .display_handle()
                .expect("the handle names a display")
                .as_raw(),
            handle
                .window_handle()
                .expect("the handle names a window")
                .as_raw(),
        ));
        self
    }
}

impl<'a> VulkanInstanceDecl<'a> {
    fn extensions(&self) -> Vec<CString> {
        let mut extensions = vec![ash::khr::get_physical_device_properties2::NAME.to_owned()];
        if let Some((display, _)) = self.handles {
            for extension in ash_window::enumerate_required_extensions(display)
                .expect("the display handle names a platform the backend can present to")
            {
                // SAFETY: `enumerate_required_extensions` returns pointers to nul-terminated
                // names that belong to the platform, so they outlive the borrow taken here.
                let extension = unsafe { CStr::from_ptr(*extension) };
                if !extensions.iter().any(|x| x.as_c_str() == extension) {
                    extensions.push(extension.to_owned());
                }
            }
        } else {
            extensions.push(ash::khr::surface::NAME.to_owned());
        }
        if self.debug {
            extensions.push(ash::ext::debug_utils::NAME.to_owned());
        }
        extensions
    }

    fn layers(&self) -> Vec<CString> {
        vec![CString::new("VK_LAYER_KHRONOS_validation").unwrap()]
    }
}

#[expect(
    clippy::arc_with_non_send_sync,
    reason = "the Arc only keeps the Instance alive while a Gpu opened from it exists; \
              VulkanInstance is neither Send nor Sync, so the Arc cannot carry it across threads"
)]
impl VulkanInstance {
    /// Creates the Vulkan Instance that `decl` describes.
    ///
    /// The Vulkan entry point is loaded, the instance extensions the backend needs are enabled
    /// and, when `decl` asks for it, so are the validation layers the driver provides together
    /// with the debug messenger that logs the driver's messages.
    ///
    /// # Errors
    /// Returns [`BackendError::VulkanLoadFailed`] when no Vulkan loader can be loaded, and
    /// [`BackendError::InitializationFailed`] or another mapped Vulkan result when the Vulkan
    /// Instance cannot be created.
    ///
    /// # Panics
    /// Panics when the debug messenger cannot be created, and afterwards whenever the driver
    /// reports a Vulkan error through it.
    ///
    /// # Examples
    /// ```no_run
    /// use backend::{VulkanInstance, VulkanInstanceDecl};
    ///
    /// # fn main() -> Result<(), backend::BackendError> {
    /// let instance = VulkanInstance::new(VulkanInstanceDecl::new("nanofate").debug())?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn new(decl: VulkanInstanceDecl) -> Result<Arc<Self>, BackendError> {
        info!("Initialize Vulkan");
        // SAFETY: the backend draws with the Vulkan loader of the machine, which is why this
        // entry is loaded at all; a machine without one makes the call return an error, which
        // `new` reports as `BackendError::VulkanLoadFailed`.
        let entry = unsafe { ash::Entry::load() }?;

        let extension_names = decl.extensions();
        let extensions = extension_names
            .iter()
            .map(|x| x.as_ptr())
            .collect::<Vec<_>>();

        // SAFETY: `entry` is the loaded loader and lives in this function for the whole call.
        let reported = unsafe { entry.enumerate_instance_layer_properties() }?;
        // The names the loader reported live in `reported`, so `reported` outlives the borrows
        // taken here.
        let avialable_layers = reported
            .iter()
            .map(|x| {
                // SAFETY: the loader fills `layer_name` with a nul-terminated name, and
                // `reported` keeps that name alive for as long as the borrow is used.
                unsafe { CStr::from_ptr(x.layer_name.as_ptr()) }
            })
            .collect::<HashSet<_>>();
        let desired_layers = decl.layers();
        let layers = desired_layers
            .iter()
            .filter(|&x| {
                let available = avialable_layers.contains(x.as_ref());
                if !available {
                    warn!("Vulkan layer {} is not available", x.to_string_lossy());
                }
                available
            })
            .map(|x| x.as_ptr())
            .collect::<Vec<_>>();
        let engine_name = CString::new("crawlspace").expect("the engine name holds no nul byte");
        let application_name =
            CString::new(decl.title).expect("the application title holds no nul byte");
        let application_info = vk::ApplicationInfo::default()
            .api_version(vk::API_VERSION_1_3)
            .engine_name(&engine_name)
            .application_name(&application_name)
            .engine_version(1);
        let mut validation_features = vk::ValidationFeaturesEXT::default()
            .enabled_validation_features(&[
                vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION,
            ]);
        let mut create_info = vk::InstanceCreateInfo::default()
            .application_info(&application_info)
            .enabled_extension_names(&extensions)
            .enabled_layer_names(&layers);
        if !layers.is_empty() {
            create_info = create_info.push_next(&mut validation_features);
        }
        let instance = InstanceWrapper::new(&entry, &create_info)?;

        let debug = if decl.debug {
            let debug_info = vk::DebugUtilsMessengerCreateInfoEXT::default()
                .message_severity(
                    vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                        | vk::DebugUtilsMessageSeverityFlagsEXT::INFO
                        | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING,
                )
                .message_type(
                    vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                        | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE
                        | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION,
                )
                .pfn_user_callback(Some(Self::vk_debug));
            let debug_utils_loader = ash::ext::debug_utils::Instance::new(&entry, &instance);
            // SAFETY: `debug_utils_loader` was built from the `entry` and the `instance` just
            // created, `debug_info` is a local that outlives the call and names this function's
            // callback, and `None` matches the default allocation callbacks the instance was
            // created with.
            let debug_callback = unsafe {
                debug_utils_loader
                    .create_debug_utils_messenger(&debug_info, None)
                    .expect("the instance enables the debug utils extension")
            };
            Some(DebugUtils {
                debug_utils_loader,
                debug_callback,
            })
        } else {
            None
        };

        info!("Created a Vulkan Instance");

        Ok(Arc::new(Self {
            entry,
            instance: instance.take(),
            handles: decl.handles,
            debug,
        }))
    }

    /// Enumerates the Physical Gpus this Vulkan Instance can use, best first.
    ///
    /// Only Gpus the renderer can draw on are listed: one queue family supporting graphics,
    /// transfer and compute, mesh shaders with task shaders, ray tracing with acceleration
    /// structures, and a discrete or integrated Gpu type. Discrete Gpus come before integrated
    /// ones.
    ///
    /// # Errors
    /// Returns an error when the driver fails to enumerate Physical Gpus.
    ///
    /// # Examples
    /// ```no_run
    /// use backend::{VulkanInstance, VulkanInstanceDecl};
    ///
    /// # fn main() -> Result<(), backend::BackendError> {
    /// let instance = VulkanInstance::new(VulkanInstanceDecl::new("nanofate"))?;
    /// for physical_device in instance.physical_graphics_devices()? {
    ///     println!("{}", physical_device.info());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn physical_graphics_devices<'a>(
        &'a self,
    ) -> Result<Vec<PhysicalGraphicsDevice<'a>>, BackendError> {
        // SAFETY: `self.instance` is the live instance this type owns, so the enumerated
        // devices belong to it and the returned borrows are tied to `&'a self`.
        let mut physical_graphics_devices: Vec<PhysicalGraphicsDevice<'a>> =
            unsafe { self.instance.enumerate_physical_devices() }?
                .into_iter()
                .map(|physical_device| PhysicalGraphicsDevice::new(&self.instance, physical_device))
                .filter(|x| {
                    x.is_supported()
                        && (x.properties.device_type == vk::PhysicalDeviceType::DISCRETE_GPU
                            || x.properties.device_type == vk::PhysicalDeviceType::INTEGRATED_GPU)
                        && x.mesh_shaders
                        && x.ray_tracing
                })
                .collect();

        // The filter above keeps only a Discrete or an Integrated processor, and the Vulkan
        // ordering puts an Integrated one first, so the renderer's preference reverses it.
        physical_graphics_devices.sort_by_key(|x| std::cmp::Reverse(x.info.device_type));

        Ok(physical_graphics_devices)
    }

    pub(crate) fn debug(&self) -> Option<&DebugUtils> {
        self.debug.as_ref()
    }

    pub(crate) fn handles(&self) -> Option<(RawDisplayHandle, RawWindowHandle)> {
        self.handles
    }

    pub(crate) fn entry(&self) -> &ash::Entry {
        &self.entry
    }

    /// The raw Vulkan instance handle, for the loaders this crate builds.
    ///
    /// The crate builds the command loader of an extension, such as
    /// `ash::ext::debug_utils::Instance`, from this handle. The Instance keeps ownership of
    /// the handle and keeps it alive for as long as this Instance exists.
    pub(crate) fn raw(&self) -> &ash::Instance {
        &self.instance
    }

    fn vk_message_type(message_type: vk::DebugUtilsMessageTypeFlagsEXT) -> &'static str {
        match message_type {
            vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE => "VK:Performance",
            vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION => "VK:Validation:",
            _ => "VK",
        }
    }

    fn vk_message_severity(message_severity: vk::DebugUtilsMessageSeverityFlagsEXT) -> Level {
        match message_severity {
            vk::DebugUtilsMessageSeverityFlagsEXT::WARNING => Level::Warn,
            vk::DebugUtilsMessageSeverityFlagsEXT::ERROR => Level::Error,
            vk::DebugUtilsMessageSeverityFlagsEXT::INFO => Level::Info,
            _ => Level::Debug,
        }
    }

    unsafe extern "system" fn vk_debug(
        message_severity: vk::DebugUtilsMessageSeverityFlagsEXT,
        message_type: vk::DebugUtilsMessageTypeFlagsEXT,
        data: *const vk::DebugUtilsMessengerCallbackDataEXT,
        _: *mut c_void,
    ) -> Bool32 {
        // SAFETY: the driver calls a debug messenger with a valid callback data pointer whose
        // `p_message` points to a nul-terminated string that stays valid for the callback, which
        // is the contract of `PFN_vkDebugUtilsMessengerCallbackEXT`.
        let message = unsafe {
            CStr::from_ptr((*data).p_message)
                .to_str()
                .expect("the driver reports its message as UTF-8")
        };
        log!(
            target: Self::vk_message_type(message_type),
            Self::vk_message_severity(message_severity),
            "{}",
            message
        );

        if message_severity == vk::DebugUtilsMessageSeverityFlagsEXT::ERROR {
            panic!(
                "********** FATAL VULKAN ERROR **********\n{}\n*****************************************",
                message
            );
        }

        vk::FALSE
    }
}

impl Drop for VulkanInstance {
    fn drop(&mut self) {
        if let Some(debug) = self.debug.take() {
            // SAFETY: `debug_utils_loader` is the loader that created `debug_callback`, with
            // default allocation callbacks, which `None` matches, and `take` makes this the one
            // place the messenger is destroyed.
            unsafe {
                debug
                    .debug_utils_loader
                    .destroy_debug_utils_messenger(debug.debug_callback, None)
            };
        }
        // SAFETY: `self.instance` is the handle `InstanceWrapper::new` created on the loaded
        // `entry` with default allocation callbacks, which `None` matches. The debug messenger
        // that the instance owns was destroyed just above, and `Drop` runs once, so the instance
        // is destroyed once and after its children.
        unsafe { self.instance.destroy_instance(None) };
    }
}
