use std::collections::HashMap;

use ash::vk;
use containers::{SparsePool, decl_handle};
use parking_lot::{RwLock, RwLockUpgradableReadGuard};

use crate::{
    BackendError,
    vulkan::{
        Device, DropList, GpuMemoryBlock,
        wrapper::{ImageWrapper, MemoryWrapper},
    },
};

decl_handle!(pub struct ImageHandle);
pub(crate) type ImagePool = SparsePool<ImageHandle, Image>;

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImageSize(Size);

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
enum Size {
    Image1D(usize),
    Image1DArray(usize, usize),
    Image2D(usize, usize),
    Image2DArray(usize, usize, usize),
    ImageCube(usize, usize),
    Image3D(usize, usize, usize),
}

impl ImageSize {
    #[must_use]
    pub fn image1d(size: usize) -> Self {
        assert!(size > 0, "image width must be more than 0");
        Self(Size::Image1D(size))
    }

    #[must_use]
    pub fn image1d_array(size: usize, layers: usize) -> Self {
        assert!(size > 0, "image width must be more than 0");
        assert!(layers > 0, "image array layer count must be more than 0");
        Self(Size::Image1DArray(size, layers))
    }

    #[must_use]
    pub fn image2d(width: usize, height: usize) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert!(height > 0, "image height must be more than 0");
        Self(Size::Image2D(width, height))
    }

    #[must_use]
    pub fn image2d_array(width: usize, height: usize, layers: usize) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert!(height > 0, "image height must be more than 0");
        assert!(layers > 0, "image array layer count must be more than 0");
        Self(Size::Image2DArray(width, height, layers))
    }

    #[must_use]
    pub fn image_cube(width: usize, height: usize) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert_eq!(width, height, "cube image must have equal width and height");
        Self(Size::ImageCube(width, height))
    }

    #[must_use]
    pub fn image3d(width: usize, height: usize, depth: usize) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert!(height > 0, "image height must be more than 0");
        assert!(depth > 0, "image depth must be more than 0");
        Self(Size::Image3D(width, height, depth))
    }

    fn full_mip_levels(&self) -> usize {
        let extent = self.extent();
        let largest = extent.width.max(extent.height).max(extent.depth);
        largest.ilog2() as usize + 1
    }

    pub fn layers(&self) -> usize {
        match self.0 {
            Size::Image1DArray(_, layers) | Size::Image2DArray(_, _, layers) => layers,
            Size::ImageCube(..) => 6,
            _ => 1,
        }
    }

    pub fn extent(&self) -> vk::Extent3D {
        match self.0 {
            Size::Image1D(size) | Size::Image1DArray(size, _) => vk::Extent3D {
                width: size as u32,
                height: 1,
                depth: 1,
            },
            Size::Image2D(width, height)
            | Size::Image2DArray(width, height, _)
            | Size::ImageCube(width, height) => vk::Extent3D {
                width: width as u32,
                height: height as u32,
                depth: 1,
            },
            Size::Image3D(width, height, depth) => vk::Extent3D {
                width: width as u32,
                height: height as u32,
                depth: depth as u32,
            },
        }
    }

    fn image_type(&self) -> vk::ImageType {
        match self.0 {
            Size::Image1D(..) | Size::Image1DArray(_, _) => vk::ImageType::TYPE_1D,
            Size::Image2D(..) | Size::Image2DArray(..) | Size::ImageCube(..) => {
                vk::ImageType::TYPE_2D
            }
            Size::Image3D(..) => vk::ImageType::TYPE_3D,
        }
    }

    fn view_type(&self) -> vk::ImageViewType {
        match self.0 {
            Size::Image1D(..) => vk::ImageViewType::TYPE_1D,
            Size::Image1DArray(..) => vk::ImageViewType::TYPE_1D_ARRAY,
            Size::Image2D(..) => vk::ImageViewType::TYPE_2D,
            Size::Image2DArray(..) => vk::ImageViewType::TYPE_2D_ARRAY,
            Size::ImageCube(..) => vk::ImageViewType::CUBE,
            Size::Image3D(..) => vk::ImageViewType::TYPE_3D,
        }
    }

    fn flags(&self) -> vk::ImageCreateFlags {
        match self.0 {
            Size::ImageCube(..) => vk::ImageCreateFlags::CUBE_COMPATIBLE,
            _ => vk::ImageCreateFlags::empty(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImageDecl<'a> {
    size: ImageSize,
    format: vk::Format,
    mip_levels: usize,
    usage: vk::ImageUsageFlags,
    name: Option<&'a str>,
}

impl<'a> ImageDecl<'a> {
    #[must_use]
    pub fn new(format: vk::Format, size: ImageSize) -> Self {
        Self {
            size,
            format,
            mip_levels: 1,
            usage: vk::ImageUsageFlags::empty(),
            name: None,
        }
    }

    fn assert_valid(&self) {
        assert!(!self.usage.is_empty(), "image usage must not be empty");
        assert!(
            self.mip_levels > 0,
            "image mip level count must be more than 0"
        );
        let full_mip_levels = self.size.full_mip_levels();
        assert!(
            self.mip_levels <= full_mip_levels,
            "image mip level count {} exceeds the full mip chain of {full_mip_levels} levels",
            self.mip_levels
        );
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
    aspect: vk::ImageAspectFlags,
    base_mip_level: Option<usize>,
    level_count: Option<usize>,
}

impl ImageViewDecl {
    #[must_use]
    pub fn new(aspect: vk::ImageAspectFlags) -> Self {
        Self {
            aspect,
            base_mip_level: None,
            level_count: None,
        }
    }

    #[must_use]
    pub fn color() -> Self {
        Self::new(vk::ImageAspectFlags::COLOR)
    }

    #[must_use]
    pub fn depth() -> Self {
        Self::new(vk::ImageAspectFlags::DEPTH)
    }

    #[must_use]
    pub fn base_mip_level(mut self, level: usize) -> Self {
        self.base_mip_level = Some(level);
        self
    }

    #[must_use]
    pub fn level_count(mut self, count: usize) -> Self {
        self.level_count = Some(count);
        self
    }

    fn build<'a>(&'a self, image: &Image) -> vk::ImageViewCreateInfo<'a> {
        assert!(
            !self.aspect.is_empty(),
            "image view aspect must not be empty"
        );
        let base_mip_level = self.base_mip_level.unwrap_or(0);
        assert!(
            base_mip_level < image.mip_levels,
            "image view base mip level {base_mip_level} is out of the {} mip levels of the image",
            image.mip_levels
        );
        let level_count = self
            .level_count
            .unwrap_or(image.mip_levels - base_mip_level);
        assert!(
            level_count > 0,
            "image view mip level count must be more than 0"
        );
        assert!(
            base_mip_level + level_count <= image.mip_levels,
            "image view mip levels {base_mip_level}..{} exceed the {} mip levels of the image",
            base_mip_level + level_count,
            image.mip_levels
        );
        vk::ImageViewCreateInfo::default()
            .format(image.format)
            .view_type(image.size.view_type())
            .components(vk::ComponentMapping {
                r: vk::ComponentSwizzle::R,
                g: vk::ComponentSwizzle::G,
                b: vk::ComponentSwizzle::B,
                a: vk::ComponentSwizzle::A,
            })
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: self.aspect,
                base_mip_level: base_mip_level as _,
                level_count: level_count as _,
                base_array_layer: 0,
                layer_count: image.size.layers() as _,
            })
            .image(image.image)
    }
}

pub(crate) struct Image {
    pub image: vk::Image,
    memory: Option<GpuMemoryBlock>,
    pub size: ImageSize,
    pub mip_levels: usize,
    pub format: vk::Format,
    views: RwLock<HashMap<ImageViewDecl, vk::ImageView>>,
}

impl Image {
    pub(crate) fn view_or_create(
        &self,
        device: &ash::Device,
        decl: ImageViewDecl,
    ) -> Result<vk::ImageView, BackendError> {
        let views = self.views.upgradable_read();
        if let Some(view) = views.get(&decl) {
            Ok(*view)
        } else {
            let mut views = RwLockUpgradableReadGuard::upgrade(views);
            if let Some(view) = views.get(&decl) {
                Ok(*view)
            } else {
                let view = unsafe { device.create_image_view(&decl.build(self), None) }?;
                views.insert(decl, view);
                Ok(view)
            }
        }
    }

    pub(crate) fn dispose(mut self, drop_list: &mut DropList) {
        self.views
            .write()
            .drain()
            .for_each(|(_, view)| drop_list.add_view(view));
        if let Some(memory) = self.memory.take() {
            drop_list.add_memory(memory);
            drop_list.add_image(self.image);
        }
    }
}

impl Device {
    pub(crate) fn create_external_image(&self, decl: ImageDecl, image: vk::Image) -> ImageHandle {
        decl.assert_valid();
        if let Some(name) = decl.name {
            self.set_name(image, name);
        }
        self.images.write().insert(Image {
            image,
            memory: None,
            size: decl.size,
            mip_levels: decl.mip_levels,
            format: decl.format,
            views: Default::default(),
        })
    }

    pub fn create_image(&self, decl: ImageDecl) -> Result<ImageHandle, BackendError> {
        decl.assert_valid();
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

        Ok(self.images.write().insert(Image {
            image: image.take(),
            memory: Some(memory.take()),
            size: decl.size,
            mip_levels: decl.mip_levels,
            format: decl.format,
            views: Default::default(),
        }))
    }

    pub fn destroy_image(&self, handle: ImageHandle) {
        self.images_to_destroy.lock().insert(handle);
    }
}
