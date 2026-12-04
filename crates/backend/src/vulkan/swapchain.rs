use std::{fmt, sync::Arc};

use ash::vk;
use log::info;

use crate::{
    BackendError,
    error::VkResultExt,
    vulkan::{
        GraphicsDevice, ImageDecl, ImageHandle, ImageSize,
        format::Format,
        wrapper::{SemaphoreWrapper, SwapchainWrapper},
    },
};

const PRESENT_MODES: [vk::PresentModeKHR; 2] = [
    vk::PresentModeKHR::MAILBOX,
    vk::PresentModeKHR::FIFO_RELAXED,
];

struct SwapchainImage {
    image: ImageHandle,
    acquire: vk::Semaphore,
    finished: vk::Semaphore,
}

/// The result of [`Swapchain::acquire_image`].
///
/// [`Acquired::NeedRecreate`] is the single signal that the Swapchain must be destroyed and
/// rebuilt: the surface no longer matches it, so nothing can be drawn for this frame and the
/// caller starts the frame over on a Swapchain from [`GraphicsDevice::create_swapchain`].
///
/// # Examples
/// ```no_run
/// use std::sync::Arc;
///
/// use backend::vulkan::{Acquired, GraphicsDevice, PresentOutcome};
///
/// fn present_one(device: &Arc<GraphicsDevice>) -> Result<(), backend::BackendError> {
///     let mut swapchain = device.create_swapchain()?;
///     let image = match swapchain.acquire_image()? {
///         Acquired::Image(image) => image,
///         _ => return Ok(()),
///     };
///     match device.command_buffer()?.present(image, &[])? {
///         PresentOutcome::Shown => {}
///         PresentOutcome::Suboptimal | PresentOutcome::OutOfDate => {}
///     }
///     Ok(())
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum Acquired<'a> {
    /// The surface no longer matches the Swapchain; destroy it and build a new one.
    NeedRecreate,
    /// The presentable image locked for this frame.
    Image(AcquiredImage<'a>),
}

/// How the presentation of an [`AcquiredImage`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentOutcome {
    /// The image was presented and the Swapchain is up to date.
    Shown,
    /// The image was presented, but the surface no longer matches the Swapchain.
    Suboptimal,
    /// The image was not presented: the surface no longer matches the Swapchain.
    OutOfDate,
}

/// The presentable image locked for one frame, with its semaphores.
///
/// Record Draw Calls into [`AcquiredImage::image`], then hand the value to
/// [`AcquiredImage::present`], which consumes it and gives the lock back.
#[derive(Debug)]
pub struct AcquiredImage<'a> {
    swapchain: &'a Swapchain,
    image: ImageHandle,
    pub(crate) image_index: usize,
    pub(crate) acquire: vk::Semaphore,
    pub(crate) finished: vk::Semaphore,
}

/// The presentable images with their format, size and sequencing semaphores.
///
/// A Swapchain never resizes itself. When the surface stops matching it, [`Acquired::NeedRecreate`]
/// or [`PresentOutcome::OutOfDate`] reports it, and the caller destroys the Swapchain and builds a
/// new one with [`GraphicsDevice::create_swapchain`] -- the Swapchain Rebuild.
pub struct Swapchain {
    device: Arc<GraphicsDevice>,
    format: Format,
    size: ImageSize,
    swapchain: vk::SwapchainKHR,
    loader: ash::khr::swapchain::Device,
    images: Vec<SwapchainImage>,
    next_acquire_slot: usize,
}

impl fmt::Debug for Swapchain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Swapchain")
            .field("format", &self.format)
            .field("size", &self.size)
            .field("image_count", &self.images.len())
            .finish_non_exhaustive()
    }
}

impl SwapchainImage {
    fn new(
        device: &Arc<GraphicsDevice>,
        format: Format,
        size: ImageSize,
        image: vk::Image,
        ordinal: usize,
    ) -> Result<Self, BackendError> {
        let image = device.create_external_image(
            ImageDecl::new(format, size)
                .transfer_dst()
                .name(&format!("Swapchain Image {ordinal}")),
            image,
        );
        let acquire = SemaphoreWrapper::new(device.raw(), &vk::SemaphoreCreateInfo::default())?;
        let finished = SemaphoreWrapper::new(device.raw(), &vk::SemaphoreCreateInfo::default())?;

        Ok(Self {
            image,
            acquire: acquire.take(),
            finished: finished.take(),
        })
    }

    fn dispose(self, device: &ash::Device) {
        unsafe {
            device.destroy_semaphore(self.acquire, None);
            device.destroy_semaphore(self.finished, None);
        }
    }
}

impl Swapchain {
    /// The format of the presentable images.
    pub fn format(&self) -> Format {
        self.format
    }

    /// The size of the presentable images.
    pub fn size(&self) -> ImageSize {
        self.size
    }

    /// Locks the next presentable image for one frame.
    ///
    /// Acquire semaphores rotate with the images, so the semaphore of an image still in flight is
    /// never handed out again.
    ///
    /// # Errors
    /// Returns [`BackendError::SurfaceLost`] when the surface no longer exists, and other mapped
    /// Vulkan results when acquiring fails. A Swapchain the surface outgrew is not an error: it
    /// comes back as [`Acquired::NeedRecreate`].
    pub fn acquire_image<'a>(&'a mut self) -> Result<Acquired<'a>, BackendError> {
        let slot = self.next_acquire_slot;
        let acquire = self.images[slot].acquire;
        let result = unsafe {
            self.loader
                .acquire_next_image(self.swapchain, u64::MAX, acquire, vk::Fence::null())
        };
        match result {
            Ok((acquired_index, _)) => {
                self.next_acquire_slot = (slot + 1) % self.images.len();
                let image = &self.images[acquired_index as usize];
                Ok(Acquired::Image(AcquiredImage {
                    swapchain: self,
                    image_index: acquired_index as usize,
                    image: image.image,
                    acquire,
                    finished: image.finished,
                }))
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(Acquired::NeedRecreate),
            Err(vk::Result::ERROR_SURFACE_LOST_KHR) => Err(BackendError::SurfaceLost),
            Err(other) => Err(BackendError::from_vk(other)),
        }
    }

    fn present_to_main_queue(&self, info: &vk::PresentInfoKHR) -> Result<bool, vk::Result> {
        let queue = self.device.main_queue();
        let _submission = queue.submission.lock();
        unsafe { self.loader.queue_present(queue.queue, info) }
    }
}

impl<'a> AcquiredImage<'a> {
    /// The Image of the presentable image, to draw into.
    pub fn image(&self) -> ImageHandle {
        self.image
    }

    /// Presents the image and gives the lock back.
    ///
    /// Consumes the Acquired Image, waiting on the semaphore its drawing work signals, so the
    /// submission that writes into it has to be in flight before this call.
    /// [`CommandBuffer::present`](crate::vulkan::CommandBuffer::present)
    /// records that submission and presents in one step, and is what to reach for: presenting an
    /// image nothing signalled for hangs the presentation engine.
    ///
    /// # Errors
    /// Returns [`BackendError::SurfaceLost`] when the surface no longer exists, and other mapped
    /// Vulkan results when presenting fails. A surface that no longer matches the Swapchain is not
    /// an error: it comes back as [`PresentOutcome::OutOfDate`].
    pub fn present(self) -> Result<PresentOutcome, BackendError> {
        let wait = [self.finished];
        let swapchains = [self.swapchain.swapchain];
        let indices = [self.image_index as u32];
        let info = vk::PresentInfoKHR::default()
            .wait_semaphores(&wait)
            .swapchains(&swapchains)
            .image_indices(&indices);
        match self.swapchain.present_to_main_queue(&info) {
            Ok(false) => Ok(PresentOutcome::Shown),
            Ok(true) => Ok(PresentOutcome::Suboptimal),
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(PresentOutcome::OutOfDate),
            Err(vk::Result::ERROR_SURFACE_LOST_KHR) => Err(BackendError::SurfaceLost),
            Err(other) => Err(BackendError::from_vk(other)),
        }
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        let _ = unsafe { self.device.raw().device_wait_idle() };
        self.images.drain(..).for_each(|x| {
            self.device.destroy_image(x.image);
            x.dispose(self.device.raw());
        });
        unsafe { self.loader.destroy_swapchain(self.swapchain, None) }
    }
}

impl GraphicsDevice {
    /// Builds a Swapchain over the surface of this Gpu, sized to the current window.
    ///
    /// The format is B8G8R8A8 UNORM with a nonlinear sRGB color space where the surface has it,
    /// then R8G8B8A8 UNORM, then the first format the renderer supports. Presentation prefers
    /// MAILBOX over FIFO_RELAXED and falls back to FIFO. Every presentable image becomes an Image of
    /// this device with transfer-destination usage, paired with the acquire and finished semaphores
    /// the presentation flow waits on and signals.
    ///
    /// # Errors
    /// - [`BackendError::NoSurface`] when the Vulkan Instance was created without native handles.
    /// - [`BackendError::ZeroExtent`] when the surface has an empty extent, which is what a
    ///   minimized or hidden window reports.
    /// - [`BackendError::SurfaceLost`] and other mapped Vulkan results when querying the surface,
    ///   creating the Swapchain or enumerating its images fails.
    ///
    /// # Panics
    /// Panics when the queue family of the Gpu Queue cannot present to the surface, when the
    /// surface does not support opaque composite alpha, and when it offers no format the renderer
    /// supports.
    ///
    /// # Examples
    /// ```no_run
    /// use std::sync::Arc;
    ///
    /// use backend::vulkan::{GraphicsDevice, Swapchain};
    ///
    /// fn build(device: &Arc<GraphicsDevice>) -> Result<Swapchain, backend::BackendError> {
    ///     device.create_swapchain()
    /// }
    /// ```
    pub fn create_swapchain(self: &Arc<Self>) -> Result<Swapchain, BackendError> {
        let surface = self.surface().ok_or(BackendError::NoSurface)?;
        let pd = self.physical_device();
        let surface_loader =
            ash::khr::surface::Instance::new(self.instance().entry(), self.instance().raw());

        let can_present = unsafe {
            surface_loader.get_physical_device_surface_support(
                pd,
                self.main_queue().family_index,
                surface,
            )
        }
        .vk()?;
        assert!(can_present, "Main queue family supports present");

        let caps =
            unsafe { surface_loader.get_physical_device_surface_capabilities(pd, surface) }.vk()?;
        let formats =
            unsafe { surface_loader.get_physical_device_surface_formats(pd, surface) }.vk()?;
        let present_modes =
            unsafe { surface_loader.get_physical_device_surface_present_modes(pd, surface) }
                .vk()?;

        let surface_format = formats
            .iter()
            .copied()
            .find(|f| {
                f.format == Format::B8G8R8A8Unorm.to_vk()
                    && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            })
            .or_else(|| {
                formats.iter().copied().find(|f| {
                    f.format == Format::R8G8B8A8Unorm.to_vk()
                        && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
                })
            })
            .or_else(|| {
                formats
                    .iter()
                    .copied()
                    .find(|f| Format::from_vk(f.format).is_some())
            })
            .expect("Surface offers a format the renderer supports");
        let format = Format::from_vk(surface_format.format)
            .expect("Surface format was picked from the supported ones");

        let mut extent = if caps.current_extent.width != u32::MAX {
            caps.current_extent
        } else {
            caps.min_image_extent
        };
        extent.width = extent.width.max(caps.min_image_extent.width);
        extent.height = extent.height.max(caps.min_image_extent.height);
        if extent.width == 0 || extent.height == 0 {
            return Err(BackendError::ZeroExtent);
        }
        let size = ImageSize::image2d(extent.width, extent.height);

        let image_count = if caps.max_image_count > 0 {
            (caps.min_image_count + 1).min(caps.max_image_count)
        } else {
            caps.min_image_count + 1
        };

        assert!(
            caps.supported_composite_alpha
                .contains(vk::CompositeAlphaFlagsKHR::OPAQUE),
            "Surface supports opaque composite alpha"
        );

        let present_mode = PRESENT_MODES
            .into_iter()
            .find(|mode| present_modes.contains(mode))
            .unwrap_or(vk::PresentModeKHR::FIFO);

        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count(image_count)
            .image_format(format.to_vk())
            .image_color_space(surface_format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::TRANSFER_DST)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(present_mode)
            .clipped(true)
            .old_swapchain(vk::SwapchainKHR::null());

        let loader = ash::khr::swapchain::Device::new(self.instance().raw(), self.raw());
        let swapchain = SwapchainWrapper::new(loader.clone(), &info)?;
        let raw_images = unsafe { loader.get_swapchain_images(*swapchain) }.vk()?;
        self.set_name(*swapchain, "Swapchain");

        let mut images = Vec::with_capacity(raw_images.len());
        for (ordinal, image) in raw_images.into_iter().enumerate() {
            match SwapchainImage::new(self, format, size, image, ordinal) {
                Ok(image) => images.push(image),
                Err(err) => {
                    images
                        .drain(..)
                        .for_each(|image: SwapchainImage| image.dispose(self.raw()));
                    return Err(err);
                }
            }
        }

        info!(
            "Created swapchain {}x{}:{:?} {:?}",
            extent.width, extent.height, format, present_mode
        );

        Ok(Swapchain {
            device: self.clone(),
            format,
            size,
            swapchain: swapchain.take(),
            loader,
            images,
            next_acquire_slot: 0,
        })
    }
}
