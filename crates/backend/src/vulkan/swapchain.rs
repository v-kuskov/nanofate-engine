// SPDX-License-Identifier: GPL-3.0-or-later

use std::{fmt, sync::Arc};

use ash::vk;
use log::info;

use crate::{
    BackendError,
    vulkan::{
        GraphicsDevice, ImageDecl, ImageHandle, ImageSize,
        wrapper::{SemaphoreWrapper, SwapchainWrapper},
    },
};

const PRESENT_MODES: [vk::PresentModeKHR; 2] = [
    vk::PresentModeKHR::MAILBOX,
    vk::PresentModeKHR::FIFO_RELAXED,
];

/// The texel formats the renderer has work for.
///
/// A surface offers a format the renderer supports only when it is one of these, so a Swapchain
/// presents in a format the Image and Pipeline declarations can name.
const SUPPORTED_FORMATS: [vk::Format; 86] = [
    vk::Format::R8_UNORM,
    vk::Format::R8_SNORM,
    vk::Format::R8_UINT,
    vk::Format::R8_SINT,
    vk::Format::R8G8_UNORM,
    vk::Format::R8G8_SNORM,
    vk::Format::R8G8_UINT,
    vk::Format::R8G8_SINT,
    vk::Format::R8G8B8_UNORM,
    vk::Format::R8G8B8_SNORM,
    vk::Format::R8G8B8_UINT,
    vk::Format::R8G8B8_SINT,
    vk::Format::R8G8B8_SRGB,
    vk::Format::B8G8R8_UNORM,
    vk::Format::B8G8R8_SNORM,
    vk::Format::B8G8R8_UINT,
    vk::Format::B8G8R8_SINT,
    vk::Format::B8G8R8_SRGB,
    vk::Format::R8G8B8A8_UNORM,
    vk::Format::R8G8B8A8_SNORM,
    vk::Format::R8G8B8A8_UINT,
    vk::Format::R8G8B8A8_SINT,
    vk::Format::R8G8B8A8_SRGB,
    vk::Format::B8G8R8A8_UNORM,
    vk::Format::B8G8R8A8_SNORM,
    vk::Format::B8G8R8A8_UINT,
    vk::Format::B8G8R8A8_SINT,
    vk::Format::B8G8R8A8_SRGB,
    vk::Format::A8B8G8R8_UNORM_PACK32,
    vk::Format::A8B8G8R8_SNORM_PACK32,
    vk::Format::A8B8G8R8_UINT_PACK32,
    vk::Format::A8B8G8R8_SINT_PACK32,
    vk::Format::A8B8G8R8_SRGB_PACK32,
    vk::Format::R16_UNORM,
    vk::Format::R16_SNORM,
    vk::Format::R16_UINT,
    vk::Format::R16_SINT,
    vk::Format::R16_SFLOAT,
    vk::Format::R16G16_UNORM,
    vk::Format::R16G16_SNORM,
    vk::Format::R16G16_UINT,
    vk::Format::R16G16_SINT,
    vk::Format::R16G16_SFLOAT,
    vk::Format::R16G16B16_UNORM,
    vk::Format::R16G16B16_SNORM,
    vk::Format::R16G16B16_UINT,
    vk::Format::R16G16B16_SINT,
    vk::Format::R16G16B16_SFLOAT,
    vk::Format::R16G16B16A16_UNORM,
    vk::Format::R16G16B16A16_SNORM,
    vk::Format::R16G16B16A16_UINT,
    vk::Format::R16G16B16A16_SINT,
    vk::Format::R16G16B16A16_SFLOAT,
    vk::Format::R32_UINT,
    vk::Format::R32_SINT,
    vk::Format::R32_SFLOAT,
    vk::Format::R32G32_UINT,
    vk::Format::R32G32_SINT,
    vk::Format::R32G32_SFLOAT,
    vk::Format::R32G32B32_UINT,
    vk::Format::R32G32B32_SINT,
    vk::Format::R32G32B32_SFLOAT,
    vk::Format::R32G32B32A32_UINT,
    vk::Format::R32G32B32A32_SINT,
    vk::Format::R32G32B32A32_SFLOAT,
    vk::Format::D16_UNORM,
    vk::Format::D32_SFLOAT,
    vk::Format::D24_UNORM_S8_UINT,
    vk::Format::D32_SFLOAT_S8_UINT,
    vk::Format::S8_UINT,
    vk::Format::BC1_RGB_UNORM_BLOCK,
    vk::Format::BC1_RGB_SRGB_BLOCK,
    vk::Format::BC1_RGBA_UNORM_BLOCK,
    vk::Format::BC1_RGBA_SRGB_BLOCK,
    vk::Format::BC2_UNORM_BLOCK,
    vk::Format::BC2_SRGB_BLOCK,
    vk::Format::BC3_UNORM_BLOCK,
    vk::Format::BC3_SRGB_BLOCK,
    vk::Format::BC4_UNORM_BLOCK,
    vk::Format::BC4_SNORM_BLOCK,
    vk::Format::BC5_UNORM_BLOCK,
    vk::Format::BC5_SNORM_BLOCK,
    vk::Format::BC6H_UFLOAT_BLOCK,
    vk::Format::BC6H_SFLOAT_BLOCK,
    vk::Format::BC7_UNORM_BLOCK,
    vk::Format::BC7_SRGB_BLOCK,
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
/// use backend::{GraphicsDevice, PresentOutcome, Swapchain};
///
/// fn present_one(
///     device: &Arc<GraphicsDevice>,
///     swapchain: &mut Swapchain,
/// ) -> Result<(), backend::BackendError> {
///     let outcome = device.frame(swapchain, &[], |image, command_buffer, resolver| {
///         let _ = (image, command_buffer, resolver);
///     })?;
///     if outcome == PresentOutcome::RecreateSwapchain {
///         let _ = device.create_swapchain()?;
///     }
///     Ok(())
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub(crate) enum Acquired<'a> {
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
    /// The surface no longer matches the Swapchain, so the caller destroys it and builds a new
    /// one with [`GraphicsDevice::create_swapchain`].
    RecreateSwapchain,
}

/// The presentable image locked for one frame, with its semaphores.
///
/// Record Draw Calls into [`AcquiredImage::image`], then hand the value to
/// [`AcquiredImage::present`], which consumes it and gives the lock back.
#[derive(Debug)]
pub(crate) struct AcquiredImage<'a> {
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
    format: vk::Format,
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
        format: vk::Format,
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
        // SAFETY: both semaphores were created by `SemaphoreWrapper::new(device, ...)` in
        // `SwapchainImage::new` with default allocation callbacks, which `None` matches.
        // `dispose` consumes `self`, so each handle is destroyed once, and the only caller is
        // the `Swapchain` destructor, which waits for the device to go idle first.
        unsafe {
            device.destroy_semaphore(self.acquire, None);
            device.destroy_semaphore(self.finished, None);
        }
    }
}

impl Swapchain {
    /// The format of the presentable images.
    pub fn format(&self) -> vk::Format {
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
    pub(crate) fn acquire_image<'a>(&'a mut self) -> Result<Acquired<'a>, BackendError> {
        let slot = self.next_acquire_slot;
        let acquire = self.images[slot].acquire;
        // SAFETY: `self.loader` was built in `create_swapchain` from this device and the
        // Instance that owns the surface, and `self.swapchain` is the swapchain it created, so
        // both handles belong to it. `acquire` is the semaphore of the slot
        // `next_acquire_slot` names, and slots rotate one per acquire, so the semaphore is not
        // signalled by a frame still in flight.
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
            Err(other) => Err(BackendError::from(other)),
        }
    }

    fn present_to_main_queue(&self, info: &vk::PresentInfoKHR) -> Result<Presented, BackendError> {
        let queue = self.device.main_queue();
        let handle = queue.queue.lock();
        // SAFETY: `self.loader` was built from this device, `*handle` is the main queue of that
        // device, and `info` names `self.swapchain` with the image index the acquire returned and
        // the finished semaphore of that same image, so every handle in it belongs to the device
        // and the swapchain. The info and its slices live for the call, and the queue's lock keeps
        // other submissions of the queue from interleaving with the present.
        match unsafe { self.loader.queue_present(*handle, info) } {
            Ok(false) => Ok(Presented::Shown),
            Ok(true) => Ok(Presented::Suboptimal),
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(Presented::OutOfDate),
            Err(error) => Err(BackendError::from(error)),
        }
    }
}

/// What one presentation reported about the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Presented {
    /// The image reached the surface.
    Shown,
    /// The image reached the surface, and the surface no longer matches the Swapchain.
    Suboptimal,
    /// The surface no longer matches the Swapchain, so the image did not reach it.
    OutOfDate,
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
    /// [`CommandBuffer::present`](crate::CommandBuffer::present)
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
        match self.swapchain.present_to_main_queue(&info)? {
            Presented::Shown => Ok(PresentOutcome::Shown),
            Presented::Suboptimal | Presented::OutOfDate => Ok(PresentOutcome::RecreateSwapchain),
        }
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        // SAFETY: `self.device` is the `Arc<GraphicsDevice>` this Swapchain was built on, so the
        // device outlives the call, and it is idle once the wait returns, which lets the images and
        // the swapchain be destroyed below.
        let _ = unsafe { self.device.raw().device_wait_idle() };
        self.images.drain(..).for_each(|x| {
            self.device.destroy_image(x.image);
            x.dispose(self.device.raw());
        });
        // SAFETY: `self.loader` is the loader that created `self.swapchain` on this device,
        // the swapchain was created with default allocation callbacks, which `None` matches, and
        // `self` is being dropped, so the handle is destroyed once after the device went idle.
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
    /// use backend::{GraphicsDevice, Swapchain};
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

        // SAFETY: `surface_loader` was built from this device's Instance, `surface` is the
        // surface that Instance created, and `pd` is a physical device of it, so the query names
        // handles of one Instance.
        let can_present = unsafe {
            surface_loader.get_physical_device_surface_support(
                pd,
                self.main_queue().family_index,
                surface,
            )
        }?;
        assert!(can_present, "Main queue family supports present");

        // SAFETY: `surface_loader` and `surface` belong to the same Instance, and `pd` is a
        // physical device of that Instance, so the query names handles of one Instance.
        let caps = unsafe { surface_loader.get_physical_device_surface_capabilities(pd, surface) }?;
        // SAFETY: as above, the loader, the surface and the physical device all belong to one
        // Instance.
        let formats = unsafe { surface_loader.get_physical_device_surface_formats(pd, surface) }?;
        // SAFETY: as above, the loader, the surface and the physical device all belong to one
        // Instance.
        let present_modes =
            unsafe { surface_loader.get_physical_device_surface_present_modes(pd, surface) }?;

        let surface_format = formats
            .iter()
            .copied()
            .find(|f| {
                f.format == vk::Format::B8G8R8A8_UNORM
                    && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            })
            .or_else(|| {
                formats.iter().copied().find(|f| {
                    f.format == vk::Format::R8G8B8A8_UNORM
                        && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
                })
            })
            .or_else(|| {
                formats
                    .iter()
                    .copied()
                    .find(|f| SUPPORTED_FORMATS.contains(&f.format))
            })
            .expect("Surface offers a format the renderer supports");
        let format = surface_format.format;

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
            .image_format(format)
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
        // SAFETY: `loader` is the loader `swapchain` was created with, and `swapchain` is
        // still held by its wrapper, so the handle is live and the returned images belong to it
        // until the swapchain is destroyed.
        let raw_images = unsafe { loader.get_swapchain_images(*swapchain) }?;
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
