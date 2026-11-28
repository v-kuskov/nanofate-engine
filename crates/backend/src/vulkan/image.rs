use std::{collections::HashMap, sync::Arc};

use ash::vk;
use parking_lot::{RwLock, RwLockUpgradableReadGuard};

use crate::{
    BackendError,
    vulkan::{Device, GpuMemoryBlock, VulkanHandle, wrapper::ImageWrapper, wrapper::MemoryWrapper},
};

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum ImageSize {
    Image1D(usize),
    Image1DArray(usize, usize),
    Image2D(usize, usize),
    Image2DArray(usize, usize, usize),
    ImageCube(usize, usize),
    Image3D(usize, usize, usize),
}

impl ImageSize {
    pub fn image1d(size: usize) -> Self {
        Self::Image1D(size)
    }

    pub fn image1d_array(size: usize, layers: usize) -> Self {
        Self::Image1DArray(size, layers)
    }

    pub fn image2d(width: usize, height: usize) -> Self {
        Self::Image2D(width, height)
    }

    pub fn image2d_array(width: usize, height: usize, layers: usize) -> Self {
        Self::Image2DArray(width, height, layers)
    }

    pub fn image_cube(width: usize, height: usize) -> Self {
        Self::ImageCube(width, height)
    }

    pub fn image3d(width: usize, height: usize, depth: usize) -> Self {
        Self::Image3D(width, height, depth)
    }

    pub fn layers(&self) -> usize {
        match self {
            ImageSize::Image1DArray(_, layers) | ImageSize::Image2DArray(_, _, layers) => *layers,
            ImageSize::ImageCube(..) => 6,
            _ => 1,
        }
    }

    pub fn extent(&self) -> vk::Extent3D {
        match self {
            ImageSize::Image1D(size) | ImageSize::Image1DArray(size, _) => vk::Extent3D {
                width: *size as u32,
                height: 1,
                depth: 1,
            },
            ImageSize::Image2D(width, height)
            | ImageSize::Image2DArray(width, height, _)
            | ImageSize::ImageCube(width, height) => vk::Extent3D {
                width: *width as u32,
                height: *height as u32,
                depth: 1,
            },
            ImageSize::Image3D(width, height, depth) => vk::Extent3D {
                width: *width as u32,
                height: *height as u32,
                depth: *depth as u32,
            },
        }
    }

    fn image_type(&self) -> vk::ImageType {
        match self {
            ImageSize::Image1D(..) | ImageSize::Image1DArray(_, _) => vk::ImageType::TYPE_1D,
            ImageSize::Image2D(..) | ImageSize::Image2DArray(..) | ImageSize::ImageCube(..) => {
                vk::ImageType::TYPE_2D
            }
            ImageSize::Image3D(..) => vk::ImageType::TYPE_3D,
        }
    }

    fn view_type(&self) -> vk::ImageViewType {
        match self {
            ImageSize::Image1D(..) => vk::ImageViewType::TYPE_1D,
            ImageSize::Image1DArray(..) => vk::ImageViewType::TYPE_1D_ARRAY,
            ImageSize::Image2D(..) => vk::ImageViewType::TYPE_2D,
            ImageSize::Image2DArray(..) => vk::ImageViewType::TYPE_2D_ARRAY,
            ImageSize::ImageCube(..) => vk::ImageViewType::CUBE,
            ImageSize::Image3D(..) => vk::ImageViewType::TYPE_3D,
        }
    }

    fn flags(&self) -> vk::ImageCreateFlags {
        match self {
            ImageSize::ImageCube(..) => vk::ImageCreateFlags::CUBE_COMPATIBLE,
            _ => vk::ImageCreateFlags::empty(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImageDecl<'a> {
    pub size: ImageSize,
    pub format: vk::Format,
    pub mip_levels: usize,
    pub usage: vk::ImageUsageFlags,
    pub name: Option<&'a str>,
}

impl<'a> ImageDecl<'a> {
    pub fn new(format: vk::Format, size: ImageSize) -> Self {
        Self {
            size,
            format,
            mip_levels: 1,
            usage: vk::ImageUsageFlags::empty(),
            name: None,
        }
    }

    #[must_use]
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    #[must_use]
    pub fn mip_levels(mut self, mip_levels: usize) -> Self {
        self.mip_levels = mip_levels;
        self
    }

    #[must_use]
    pub fn sampled(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::SAMPLED;
        self
    }

    #[must_use]
    pub fn storage(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::STORAGE;
        self
    }

    #[must_use]
    pub fn color_attachment(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
        self
    }

    #[must_use]
    pub fn depth_attachment(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        self
    }

    #[must_use]
    pub fn transfer_src(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::TRANSFER_SRC;
        self
    }

    #[must_use]
    pub fn transfer_dst(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::TRANSFER_DST;
        self
    }

    fn build(&self) -> vk::ImageCreateInfo<'a> {
        vk::ImageCreateInfo::default()
            .array_layers(self.size.layers() as _)
            .extent(self.size.extent())
            .usage(self.usage)
            .image_type(self.size.image_type())
            .flags(self.size.flags())
            .format(self.format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .tiling(vk::ImageTiling::OPTIMAL)
            .mip_levels(self.mip_levels as _)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageViewDecl {
    pub aspect: vk::ImageAspectFlags,
    pub format: Option<vk::Format>,
    pub ty: Option<vk::ImageViewType>,
    pub base_mip_level: Option<usize>,
    pub base_layer: Option<usize>,
    pub level_count: Option<usize>,
    pub layer_count: Option<usize>,
}

impl ImageViewDecl {
    pub fn new(aspect: vk::ImageAspectFlags) -> Self {
        Self {
            aspect,
            format: None,
            ty: None,
            base_mip_level: None,
            base_layer: None,
            level_count: None,
            layer_count: None,
        }
    }

    #[must_use]
    pub fn format(mut self, format: vk::Format) -> Self {
        self.format = Some(format);
        self
    }

    #[must_use]
    pub fn ty(mut self, ty: vk::ImageViewType) -> Self {
        self.ty = Some(ty);
        self
    }

    #[must_use]
    pub fn base_mip_level(mut self, level: usize) -> Self {
        self.base_mip_level = Some(level);
        self
    }

    #[must_use]
    pub fn base_layer(mut self, layer: usize) -> Self {
        self.base_layer = Some(layer);
        self
    }

    #[must_use]
    pub fn level_count(mut self, count: usize) -> Self {
        self.level_count = Some(count);
        self
    }

    #[must_use]
    pub fn layer_count(mut self, count: usize) -> Self {
        self.layer_count = Some(count);
        self
    }

    fn build<'a>(&'a self, image: &Image) -> vk::ImageViewCreateInfo<'a> {
        vk::ImageViewCreateInfo::default()
            .format(self.format.unwrap_or(image.format))
            .view_type(self.ty.unwrap_or(image.size.view_type()))
            .components(vk::ComponentMapping {
                r: vk::ComponentSwizzle::R,
                g: vk::ComponentSwizzle::G,
                b: vk::ComponentSwizzle::B,
                a: vk::ComponentSwizzle::A,
            })
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: self.aspect,
                base_mip_level: self.base_mip_level.unwrap_or(0) as _,
                level_count: self.level_count.unwrap_or(image.mip_levels) as _,
                base_array_layer: self.base_layer.unwrap_or(0) as _,
                layer_count: self.layer_count.unwrap_or(image.size.layers()) as _,
            })
            .image(image.image)
    }
}

pub struct Image {
    device: Arc<Device>,
    image: vk::Image,
    memory: Option<GpuMemoryBlock>,
    size: ImageSize,
    mip_levels: usize,
    format: vk::Format,
    views: RwLock<HashMap<ImageViewDecl, vk::ImageView>>,
}

impl Image {
    pub fn get_or_create_view(&self, decl: ImageViewDecl) -> Result<vk::ImageView, BackendError> {
        let views = self.views.upgradable_read();
        if let Some(view) = views.get(&decl) {
            Ok(*view)
        } else {
            let mut views = RwLockUpgradableReadGuard::upgrade(views);
            if let Some(view) = views.get(&decl) {
                Ok(*view)
            } else {
                let view = unsafe {
                    self.device
                        .device()
                        .create_image_view(&decl.build(self), None)
                }?;
                views.insert(decl, view);
                Ok(view)
            }
        }
    }

    pub fn size(&self) -> ImageSize {
        self.size
    }

    pub fn format(&self) -> vk::Format {
        self.format
    }

    pub fn mip_levels(&self) -> usize {
        self.mip_levels
    }
}

impl VulkanHandle for Image {
    type Target = vk::Image;

    fn handle(&self) -> Self::Target {
        self.image
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        self.device.with_drop_list(|drop_list| {
            self.views
                .write()
                .drain()
                .for_each(|(_, view)| drop_list.add_view(view));
            if let Some(memory) = self.memory.take() {
                drop_list.add_memory(memory);
                drop_list.add_image(self.image);
            }
        });
    }
}

impl Device {
    pub(crate) fn create_external_image(
        self: &Arc<Self>,
        decl: ImageDecl,
        image: vk::Image,
    ) -> Image {
        if let Some(name) = decl.name {
            self.set_name(image, name);
        }
        Image {
            device: self.clone(),
            image,
            memory: None,
            size: decl.size,
            mip_levels: decl.mip_levels,
            format: decl.format,
            views: RwLock::new(HashMap::new()),
        }
    }

    pub fn create_image(self: &Arc<Self>, decl: ImageDecl) -> Result<Image, BackendError> {
        let image = ImageWrapper::new(self.device(), &decl.build())?;
        if let Some(name) = decl.name {
            self.set_name(*image, name);
        }
        let memory_req = unsafe { self.device().get_image_memory_requirements(*image) };
        let memory = MemoryWrapper::new(
            self,
            gpu_alloc::Request {
                size: memory_req.size,
                align_mask: memory_req.alignment,
                usage: gpu_alloc::UsageFlags::FAST_DEVICE_ACCESS,
                memory_types: memory_req.memory_type_bits,
            },
        )?;
        unsafe {
            self.device()
                .bind_image_memory(*image, *memory.memory(), memory.offset())
        }?;

        Ok(Image {
            device: self.clone(),
            image: image.take(),
            memory: Some(memory.take()),
            size: decl.size,
            mip_levels: decl.mip_levels,
            format: decl.format,
            views: RwLock::new(HashMap::new()),
        })
    }
}
