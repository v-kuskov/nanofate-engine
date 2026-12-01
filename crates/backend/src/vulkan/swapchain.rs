use std::{fmt, sync::Arc};

use ash::vk;
use log::info;

use crate::{
    BackendError,
    vulkan::{
        Device, ImageDecl, ImageHandle, ImageSize,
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

#[derive(Debug)]
#[non_exhaustive]
pub enum Acquired<'a> {
    NeedRecreate,
    Image(AcquiredImage<'a>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentOutcome {
    Shown,
    Suboptimal,
    OutOfDate,
}

#[derive(Debug)]
pub struct AcquiredImage<'a> {
    swapchain: &'a Swapchain,
    image: ImageHandle,
    pub(crate) image_index: usize,
    pub(crate) acquire: vk::Semaphore,
    pub(crate) finished: vk::Semaphore,
}

pub struct Swapchain {
    device: Arc<Device>,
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
        device: &Arc<Device>,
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
        let acquire = SemaphoreWrapper::new(device.device(), &vk::SemaphoreCreateInfo::default())?;
        let finished = SemaphoreWrapper::new(device.device(), &vk::SemaphoreCreateInfo::default())?;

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
    pub fn format(&self) -> vk::Format {
        self.format
    }

    pub fn size(&self) -> ImageSize {
        self.size
    }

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
            Err(other) => Err(BackendError::from(other)),
        }
    }

    fn present_to_main_queue(&self, info: &vk::PresentInfoKHR) -> Result<bool, vk::Result> {
        unsafe {
            self.loader
                .queue_present(self.device.main_queue().queue, info)
        }
    }
}

impl<'a> AcquiredImage<'a> {
    pub fn image(&self) -> ImageHandle {
        self.image
    }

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
            Err(other) => Err(BackendError::from(other)),
        }
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        let _ = unsafe { self.device.device().device_wait_idle() };
        self.images.drain(..).for_each(|x| {
            self.device.destroy_image(x.image);
            x.dispose(self.device.device());
        });
        unsafe { self.loader.destroy_swapchain(self.swapchain, None) }
    }
}

impl Device {
    pub fn create_swapchain(self: &Arc<Self>) -> Result<Swapchain, BackendError> {
        let surface = self.surface().ok_or(BackendError::NoSurface)?;
        let pd = self.physical_device();
        let surface_loader =
            ash::khr::surface::Instance::new(self.instance().entry(), self.instance().instance());

        let can_present = unsafe {
            surface_loader.get_physical_device_surface_support(
                pd,
                self.main_queue().family_index,
                surface,
            )
        }?;
        assert!(can_present, "Main queue family supports present");

        let caps = unsafe { surface_loader.get_physical_device_surface_capabilities(pd, surface) }?;
        let formats = unsafe { surface_loader.get_physical_device_surface_formats(pd, surface) }?;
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
            .unwrap_or(formats[0]);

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
        let size = ImageSize::image2d(extent.width as usize, extent.height as usize);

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
            .image_format(surface_format.format)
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

        let loader = ash::khr::swapchain::Device::new(self.instance().instance(), self.device());
        let swapchain = SwapchainWrapper::new(loader.clone(), &info)?;
        let raw_images = unsafe { loader.get_swapchain_images(*swapchain) }?;
        self.set_name(*swapchain, "Swapchain");

        let mut images = Vec::with_capacity(raw_images.len());
        for (ordinal, image) in raw_images.into_iter().enumerate() {
            match SwapchainImage::new(self, surface_format.format, size, image, ordinal) {
                Ok(image) => images.push(image),
                Err(err) => {
                    images
                        .drain(..)
                        .for_each(|image: SwapchainImage| image.dispose(self.device()));
                    return Err(err);
                }
            }
        }

        info!(
            "Created swapchain {}x{}:{:?} {:?}",
            extent.width, extent.height, surface_format.format, present_mode
        );

        Ok(Swapchain {
            device: self.clone(),
            format: surface_format.format,
            size,
            swapchain: swapchain.take(),
            loader,
            images,
            next_acquire_slot: 0,
        })
    }
}
