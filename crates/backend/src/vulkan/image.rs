use std::collections::HashMap;

use ash::vk;
use containers::{SparsePool, decl_handle};
use parking_lot::{RwLock, RwLockUpgradableReadGuard};

use crate::{
    BackendError,
    vulkan::{
        DeferredDestruction, GpuMemoryBlock, GraphicsDevice,
        wrapper::{ImageWrapper, MemoryWrapper},
    },
};

decl_handle!(
    /// Names an Image living on the Gpu.
    ///
    /// The handle names a slot, so it cannot dangle: an Image destroyed through
    /// [`GraphicsDevice::destroy_image`] is freed by Deferred Destruction, and the handle names nothing
    /// once the slot is reused.
    pub struct ImageHandle
);
pub(crate) type ImagePool = SparsePool<ImageHandle, Image>;

/// The shape of an Image: its extents, and how many array layers or cube faces it has.
///
/// The shape decides the Vulkan image and view type, so a 1D, 2D, 3D, array, and cube Image differ
/// only in which constructor built the size.
///
/// # Panics
///
/// Every constructor panics on a zero extent, and a cube Image panics when its width and height
/// differ.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::ImageSize;
///
/// let albedo = ImageSize::image2d(1024, 1024);
/// let cubemap = ImageSize::image_cube(256, 256);
/// let volume = ImageSize::image3d(128, 128, 64);
/// # let _ = (albedo, cubemap, volume);
/// ```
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
    /// Declares a 1D Image `size` texels wide.
    ///
    /// # Panics
    ///
    /// When `size` is zero.
    #[must_use]
    pub fn image1d(size: usize) -> Self {
        assert!(size > 0, "image width must be more than 0");
        Self(Size::Image1D(size))
    }

    /// Declares a 1D Image `size` texels wide with `layers` array layers.
    ///
    /// # Panics
    ///
    /// When `size` or `layers` is zero.
    #[must_use]
    pub fn image1d_array(size: usize, layers: usize) -> Self {
        assert!(size > 0, "image width must be more than 0");
        assert!(layers > 0, "image array layer count must be more than 0");
        Self(Size::Image1DArray(size, layers))
    }

    /// Declares a 2D Image `width` by `height` texels.
    ///
    /// # Panics
    ///
    /// When `width` or `height` is zero.
    #[must_use]
    pub fn image2d(width: usize, height: usize) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert!(height > 0, "image height must be more than 0");
        Self(Size::Image2D(width, height))
    }

    /// Declares a 2D Image `width` by `height` texels with `layers` array layers.
    ///
    /// # Panics
    ///
    /// When `width`, `height`, or `layers` is zero.
    #[must_use]
    pub fn image2d_array(width: usize, height: usize, layers: usize) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert!(height > 0, "image height must be more than 0");
        assert!(layers > 0, "image array layer count must be more than 0");
        Self(Size::Image2DArray(width, height, layers))
    }

    /// Declares a cube Image of `width` by `height` texels: six faces of one square size.
    ///
    /// # Panics
    ///
    /// When `width` is zero, or when `width` and `height` differ.
    #[must_use]
    pub fn image_cube(width: usize, height: usize) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert_eq!(width, height, "cube image must have equal width and height");
        Self(Size::ImageCube(width, height))
    }

    /// Declares a 3D Image `width` by `height` by `depth` texels.
    ///
    /// # Panics
    ///
    /// When `width`, `height`, or `depth` is zero.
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

    /// Returns the number of array layers: the declared layer count, six for a cube Image, and one
    /// for a non-array Image.
    pub fn layers(&self) -> usize {
        match self.0 {
            Size::Image1DArray(_, layers) | Size::Image2DArray(_, _, layers) => layers,
            Size::ImageCube(..) => 6,
            _ => 1,
        }
    }

    /// Returns the extent of the Image; the dimensions its shape does not use are one.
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

/// What an Image is created from: its format, shape, mip count, and what it is used for.
///
/// Start from [`new`](ImageDecl::new) and chain the usages the Image needs. A declaration without a
/// usage is rejected, because no part of the Gpu could touch the Image.
///
/// # Examples
///
/// ```no_run
/// use backend::{vk, vulkan::{ImageDecl, ImageSize}};
///
/// let albedo = ImageDecl::new(vk::Format::R8G8B8A8_SRGB, ImageSize::image2d(1024, 1024))
///     .sampled()
///     .transfer_dst()
///     .mip_levels(11)
///     .name("albedo");
/// # let _ = albedo;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ImageDecl<'a> {
    size: ImageSize,
    format: vk::Format,
    mip_levels: usize,
    usage: vk::ImageUsageFlags,
    name: Option<&'a str>,
}

impl<'a> ImageDecl<'a> {
    /// Declares an Image of `size` with `format`, one mip level, and no usage yet.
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

    /// Names the Image, so debugging tools and captures show it by name.
    #[must_use]
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }

    /// Sets the number of mip levels the Image is allocated with.
    ///
    /// One level is the default; the whole chain the shape allows is the most an Image can have.
    #[must_use]
    pub fn mip_levels(mut self, mip_levels: usize) -> Self {
        self.mip_levels = mip_levels;
        self
    }

    /// Adds sampled usage, so a shader reads the Image through a Sampler.
    #[must_use]
    pub fn sampled(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::SAMPLED;
        self
    }

    /// Adds storage usage, so a shader reads or writes the Image through a Descriptor.
    #[must_use]
    pub fn storage(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::STORAGE;
        self
    }

    /// Adds color Attachment usage, so a Render Pass can write the Image as color.
    #[must_use]
    pub fn color_attachment(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
        self
    }

    /// Adds depth Attachment usage, so a Render Pass can write the Image as depth.
    #[must_use]
    pub fn depth_attachment(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
        self
    }

    /// Adds transfer source usage, so a copy reads the Image.
    #[must_use]
    pub fn transfer_src(mut self) -> Self {
        self.usage |= vk::ImageUsageFlags::TRANSFER_SRC;
        self
    }

    /// Adds transfer destination usage, so a copy writes the Image.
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

/// Which part of an Image a view exposes: the aspect it reads, and the mip range it covers.
///
/// Start from [`color`](ImageViewDecl::color) or [`depth`](ImageViewDecl::depth) and narrow the mip
/// range if needed; the default covers every mip level from zero.
///
/// The mip range is checked against the Image when the view is created: an empty aspect, a base
/// level past the last mip, or a range that runs past the mip chain panics.
///
/// # Examples
///
/// ```no_run
/// use backend::vulkan::ImageViewDecl;
///
/// let whole = ImageViewDecl::color();
/// let tail = ImageViewDecl::color().base_mip_level(2).level_count(3);
/// # let _ = (whole, tail);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageViewDecl {
    aspect: vk::ImageAspectFlags,
    base_mip_level: Option<usize>,
    level_count: Option<usize>,
}

impl ImageViewDecl {
    /// Declares a view of `aspect` covering every mip level of the Image.
    #[must_use]
    pub fn new(aspect: vk::ImageAspectFlags) -> Self {
        Self {
            aspect,
            base_mip_level: None,
            level_count: None,
        }
    }

    /// Declares a color view.
    #[must_use]
    pub fn color() -> Self {
        Self::new(vk::ImageAspectFlags::COLOR)
    }

    /// Declares a depth view.
    #[must_use]
    pub fn depth() -> Self {
        Self::new(vk::ImageAspectFlags::DEPTH)
    }

    /// Sets the first mip level the view exposes.
    #[must_use]
    pub fn base_mip_level(mut self, level: usize) -> Self {
        self.base_mip_level = Some(level);
        self
    }

    /// Sets how many mip levels from the base the view exposes.
    ///
    /// The default is every level from the base to the last mip of the Image.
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

    pub(crate) fn dispose(mut self, deferred: &mut DeferredDestruction) {
        self.views
            .write()
            .drain()
            .for_each(|(_, view)| deferred.add_view(view));
        if let Some(memory) = self.memory.take() {
            deferred.add_memory(memory);
            deferred.add_image(self.image);
        }
    }
}

impl GraphicsDevice {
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

    /// Creates an Image from its declaration and allocates its memory.
    ///
    /// The Image is device-local and optimally tiled; its views are created on demand per
    /// [`ImageViewDecl`].
    ///
    /// # Errors
    ///
    /// [`BackendError::OutOfDeviceMemory`] when the Gpu has no memory left,
    /// [`BackendError::NoCompatibleMemory`] when no memory type suits the Image, and
    /// [`BackendError::TooManyObjects`] when the Gpu refuses another Image.
    ///
    /// # Panics
    ///
    /// When no usage was chained, when the mip count is zero, or when it exceeds the full mip chain
    /// of the declared shape.
    pub fn create_image(&self, decl: ImageDecl) -> Result<ImageHandle, BackendError> {
        decl.assert_valid();
        let image = ImageWrapper::new(self.raw(), &decl.build())?;
        if let Some(name) = decl.name {
            self.set_name(*image, name);
        }
        let memory_req = unsafe { self.raw().get_image_memory_requirements(*image) };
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
            self.raw()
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

    /// Destroys an Image through Deferred Destruction.
    ///
    /// The Image, its views, and its memory are freed once the Gpu has finished the work that could
    /// use them. An invalid handle is ignored.
    pub fn destroy_image(&self, handle: ImageHandle) {
        self.images_to_destroy.lock().insert(handle);
    }
}
