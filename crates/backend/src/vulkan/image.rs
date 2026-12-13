// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

use ash::vk;
use containers::{SparsePool, decl_handle};
use parking_lot::{RwLock, RwLockUpgradableReadGuard};

use crate::{
    BackendError,
    vulkan::{
        DeferredDestruction, GpuMemoryBlock, GraphicsDevice,
        format::Format,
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
/// use backend::ImageSize;
///
/// let albedo = ImageSize::image2d(1024, 1024);
/// let cubemap = ImageSize::image_cube(256, 256);
/// let volume = ImageSize::image3d(128, 128, 64);
/// # let _ = (albedo, cubemap, volume);
/// ```
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageSize {
    /// A 1D Image `size` texels wide.
    Image1D(u32),
    /// A 1D Image `size` texels wide with `layers` array layers.
    Image1DArray(u32, u32),
    /// A 2D Image `width` by `height` texels.
    Image2D(u32, u32),
    /// A 2D Image `width` by `height` texels with `layers` array layers.
    Image2DArray(u32, u32, u32),
    /// A cube Image of `width` by `height` texels: six faces of one square size.
    ImageCube(u32, u32),
    /// A 3D Image `width` by `height` by `depth` texels.
    Image3D(u32, u32, u32),
}

impl ImageSize {
    /// Declares a 1D Image `size` texels wide.
    ///
    /// # Panics
    ///
    /// When `size` is zero.
    #[must_use]
    pub fn image1d(size: u32) -> Self {
        assert!(size > 0, "image width must be more than 0");
        Self::Image1D(size)
    }

    /// Declares a 1D Image `size` texels wide with `layers` array layers.
    ///
    /// # Panics
    ///
    /// When `size` or `layers` is zero.
    #[must_use]
    pub fn image1d_array(size: u32, layers: u32) -> Self {
        assert!(size > 0, "image width must be more than 0");
        assert!(layers > 0, "image array layer count must be more than 0");
        Self::Image1DArray(size, layers)
    }

    /// Declares a 2D Image `width` by `height` texels.
    ///
    /// # Panics
    ///
    /// When `width` or `height` is zero.
    #[must_use]
    pub fn image2d(width: u32, height: u32) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert!(height > 0, "image height must be more than 0");
        Self::Image2D(width, height)
    }

    /// Declares a 2D Image `width` by `height` texels with `layers` array layers.
    ///
    /// # Panics
    ///
    /// When `width`, `height`, or `layers` is zero.
    #[must_use]
    pub fn image2d_array(width: u32, height: u32, layers: u32) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert!(height > 0, "image height must be more than 0");
        assert!(layers > 0, "image array layer count must be more than 0");
        Self::Image2DArray(width, height, layers)
    }

    /// Declares a cube Image of `width` by `height` texels: six faces of one square size.
    ///
    /// # Panics
    ///
    /// When `width` is zero, or when `width` and `height` differ.
    #[must_use]
    pub fn image_cube(width: u32, height: u32) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert_eq!(width, height, "cube image must have equal width and height");
        Self::ImageCube(width, height)
    }

    /// Declares a 3D Image `width` by `height` by `depth` texels.
    ///
    /// # Panics
    ///
    /// When `width`, `height`, or `depth` is zero.
    #[must_use]
    pub fn image3d(width: u32, height: u32, depth: u32) -> Self {
        assert!(width > 0, "image width must be more than 0");
        assert!(height > 0, "image height must be more than 0");
        assert!(depth > 0, "image depth must be more than 0");
        Self::Image3D(width, height, depth)
    }

    fn full_mip_levels(&self) -> u32 {
        let [width, height, depth] = self.extent();
        width.max(height).max(depth).ilog2() + 1
    }

    /// Returns the number of array layers: the declared layer count, six for a cube Image, and one
    /// for a non-array Image.
    pub fn layers(&self) -> u32 {
        match self {
            Self::Image1DArray(_, layers) | Self::Image2DArray(_, _, layers) => *layers,
            Self::ImageCube(..) => 6,
            _ => 1,
        }
    }

    /// Returns the extent of the Image as its width, height, and depth; the dimensions its shape
    /// does not use are one.
    pub fn extent(&self) -> [u32; 3] {
        match self {
            Self::Image1D(size) | Self::Image1DArray(size, _) => [*size, 1, 1],
            Self::Image2D(width, height)
            | Self::Image2DArray(width, height, _)
            | Self::ImageCube(width, height) => [*width, *height, 1],
            Self::Image3D(width, height, depth) => [*width, *height, *depth],
        }
    }

    fn image_type(&self) -> vk::ImageType {
        match self {
            Self::Image1D(..) | Self::Image1DArray(_, _) => vk::ImageType::TYPE_1D,
            Self::Image2D(..) | Self::Image2DArray(..) | Self::ImageCube(..) => {
                vk::ImageType::TYPE_2D
            }
            Self::Image3D(..) => vk::ImageType::TYPE_3D,
        }
    }

    fn view_type(&self) -> vk::ImageViewType {
        match self {
            Self::Image1D(..) => vk::ImageViewType::TYPE_1D,
            Self::Image1DArray(..) => vk::ImageViewType::TYPE_1D_ARRAY,
            Self::Image2D(..) => vk::ImageViewType::TYPE_2D,
            Self::Image2DArray(..) => vk::ImageViewType::TYPE_2D_ARRAY,
            Self::ImageCube(..) => vk::ImageViewType::CUBE,
            Self::Image3D(..) => vk::ImageViewType::TYPE_3D,
        }
    }

    fn flags(&self) -> vk::ImageCreateFlags {
        match self {
            Self::ImageCube(..) => vk::ImageCreateFlags::CUBE_COMPATIBLE,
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
/// use backend::{Format, ImageDecl, ImageSize};
///
/// let albedo = ImageDecl::new(Format::R8G8B8A8Srgb, ImageSize::image2d(1024, 1024))
///     .sampled()
///     .transfer_dst()
///     .mip_levels(11)
///     .name("albedo");
/// # let _ = albedo;
/// ```
#[derive(Debug, Clone, Copy)]
pub struct ImageDecl<'a> {
    size: ImageSize,
    format: Format,
    mip_levels: u32,
    usage: vk::ImageUsageFlags,
    name: Option<&'a str>,
}

/// The aspect of an Image an area or a view covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageAspect {
    /// The color aspect.
    Color,
    /// The depth aspect.
    Depth,
}

/// The part of an Image a barrier covers: its aspect, array layers, and mip levels.
///
/// An unset bound means the whole Image: every array layer, and every mip level from the base.
#[derive(Debug, Clone, Copy)]
pub struct ImageArea {
    /// The aspect of the Image the area covers.
    pub aspect: ImageAspect,
    /// The first array layer the area covers; the default is layer zero.
    pub base_array_layer: Option<u32>,
    /// The first mip level the area covers; the default is level zero.
    pub base_mip_level: Option<u32>,
    /// The number of array layers the area covers; the default is every layer.
    pub layer_count: Option<u32>,
    /// The number of mip levels the area covers; the default is every level from the base.
    pub level_count: Option<u32>,
}

impl ImageAspect {
    pub(crate) fn to_vk(self) -> vk::ImageAspectFlags {
        match self {
            Self::Color => vk::ImageAspectFlags::COLOR,
            Self::Depth => vk::ImageAspectFlags::DEPTH,
        }
    }
}

impl ImageArea {
    /// The whole of `aspect`: every array layer and every mip level.
    #[must_use]
    pub fn whole(aspect: ImageAspect) -> Self {
        Self {
            aspect,
            base_array_layer: None,
            base_mip_level: None,
            layer_count: None,
            level_count: None,
        }
    }

    /// Sets the first array layer the area covers.
    #[must_use]
    pub fn base_array_layer(mut self, layer: u32) -> Self {
        self.base_array_layer = Some(layer);
        self
    }

    /// Sets the first mip level the area covers.
    #[must_use]
    pub fn base_mip_level(mut self, level: u32) -> Self {
        self.base_mip_level = Some(level);
        self
    }

    /// Sets the number of array layers the area covers.
    #[must_use]
    pub fn layer_count(mut self, count: u32) -> Self {
        self.layer_count = Some(count);
        self
    }

    /// Sets the number of mip levels the area covers.
    #[must_use]
    pub fn level_count(mut self, count: u32) -> Self {
        self.level_count = Some(count);
        self
    }

    pub(crate) fn to_vk(self, image: &Image) -> vk::ImageSubresourceRange {
        vk::ImageSubresourceRange::default()
            .aspect_mask(self.aspect.to_vk())
            .base_array_layer(self.base_array_layer.unwrap_or(0))
            .base_mip_level(self.base_mip_level.unwrap_or(0))
            .layer_count(self.layer_count.unwrap_or(image.size.layers()))
            .level_count(self.level_count.unwrap_or(image.mip_levels))
    }
}

// FIXME: move to format
impl Format {
    /// Whether the format carries a color aspect a slot of the Resource Table can read.
    pub(crate) fn has_color_aspect(self) -> bool {
        !matches!(
            self,
            Self::Depth16Unorm
                | Self::Depth32Float
                | Self::Depth24UnormStencil8
                | Self::Depth32FloatStencil8
                | Self::Stencil8
        )
    }

    /// The bytes an Image of `extent` holds in this format, tightly packed.
    ///
    /// A block-compressed format rounds each dimension up to a whole 4x4 block, so its Image is 2D.
    ///
    /// # Panics
    ///
    /// When a block-compressed format covers an Image with a depth other than one.
    #[must_use]
    pub fn bytes(self, extent: [u32; 3]) -> u64 {
        let [width, height, depth] = extent;
        let texels = u64::from(width) * u64::from(height) * u64::from(depth);
        let blocks = |bytes: u64| {
            assert_eq!(depth, 1, "a block-compressed Image is 2D");
            u64::from(width.div_ceil(4)) * u64::from(height.div_ceil(4)) * bytes
        };
        match self {
            Self::R8Unorm | Self::R8Snorm | Self::R8Uint | Self::R8Sint | Self::Stencil8 => texels,
            Self::R8G8Unorm
            | Self::R8G8Snorm
            | Self::R8G8Uint
            | Self::R8G8Sint
            | Self::R16Unorm
            | Self::R16Snorm
            | Self::R16Uint
            | Self::R16Sint
            | Self::R16Sfloat
            | Self::Depth16Unorm => texels * 2,
            Self::R8G8B8Unorm
            | Self::R8G8B8Snorm
            | Self::R8G8B8Uint
            | Self::R8G8B8Sint
            | Self::R8G8B8Srgb
            | Self::B8G8R8Unorm
            | Self::B8G8R8Snorm
            | Self::B8G8R8Uint
            | Self::B8G8R8Sint
            | Self::B8G8R8Srgb => texels * 3,
            Self::R8G8B8A8Unorm
            | Self::R8G8B8A8Snorm
            | Self::R8G8B8A8Uint
            | Self::R8G8B8A8Sint
            | Self::R8G8B8A8Srgb
            | Self::B8G8R8A8Unorm
            | Self::B8G8R8A8Snorm
            | Self::B8G8R8A8Uint
            | Self::B8G8R8A8Sint
            | Self::B8G8R8A8Srgb
            | Self::A8B8G8R8Unorm
            | Self::A8B8G8R8Snorm
            | Self::A8B8G8R8Uint
            | Self::A8B8G8R8Sint
            | Self::A8B8G8R8Srgb
            | Self::R16G16Unorm
            | Self::R16G16Snorm
            | Self::R16G16Uint
            | Self::R16G16Sint
            | Self::R16G16Sfloat
            | Self::R32Uint
            | Self::R32Sint
            | Self::R32Sfloat
            | Self::Depth32Float
            | Self::Depth24UnormStencil8 => texels * 4,
            Self::R16G16B16Unorm
            | Self::R16G16B16Snorm
            | Self::R16G16B16Uint
            | Self::R16G16B16Sint
            | Self::R16G16B16Sfloat => texels * 6,
            Self::R16G16B16A16Unorm
            | Self::R16G16B16A16Snorm
            | Self::R16G16B16A16Uint
            | Self::R16G16B16A16Sint
            | Self::R16G16B16A16Sfloat
            | Self::R32G32Uint
            | Self::R32G32Sint
            | Self::R32G32Sfloat
            | Self::Depth32FloatStencil8 => texels * 8,
            Self::R32G32B32Uint | Self::R32G32B32Sint | Self::R32G32B32Sfloat => texels * 12,
            Self::R32G32B32A32Uint | Self::R32G32B32A32Sint | Self::R32G32B32A32Sfloat => {
                texels * 16
            }
            Self::Bc1RgbUnorm
            | Self::Bc1RgbUnormSrgb
            | Self::Bc1RgbaUnorm
            | Self::Bc1RgbaUnormSrgb
            | Self::Bc4RUnorm
            | Self::Bc4RSnorm => blocks(8),
            Self::Bc2RgbaUnorm
            | Self::Bc2RgbaUnormSrgb
            | Self::Bc3RgbaUnorm
            | Self::Bc3RgbaUnormSrgb
            | Self::Bc5RgUnorm
            | Self::Bc5RgSnorm
            | Self::Bc6hRgbUfloat
            | Self::Bc6hRgbFloat
            | Self::Bc7RgbaUnorm
            | Self::Bc7RgbaUnormSrgb => blocks(16),
        }
    }
}

impl<'a> ImageDecl<'a> {
    /// Declares an Image of `size` with `format`, one mip level, and no usage yet.
    #[must_use]
    pub fn new(format: Format, size: ImageSize) -> Self {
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
    pub fn mip_levels(mut self, mip_levels: u32) -> Self {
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
        let [width, height, depth] = self.size.extent();
        vk::ImageCreateInfo::default()
            .array_layers(self.size.layers())
            .extent(vk::Extent3D {
                width,
                height,
                depth,
            })
            .usage(self.usage)
            .image_type(self.size.image_type())
            .flags(self.size.flags())
            .format(self.format.to_vk())
            .samples(vk::SampleCountFlags::TYPE_1)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .tiling(vk::ImageTiling::OPTIMAL)
            .mip_levels(self.mip_levels)
    }
}

pub(crate) struct Image {
    pub image: vk::Image,
    memory: Option<GpuMemoryBlock>,
    pub size: ImageSize,
    pub mip_levels: u32,
    pub format: Format,
    pub usage: vk::ImageUsageFlags,
    views: RwLock<HashMap<ImageViewDecl, vk::ImageView>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageViewDecl {
    pub format: Option<Format>,
    pub aspect: ImageAspect,
    pub base_array_level: Option<u32>,
    pub layer_count: Option<u32>,
    pub base_mip_level: Option<u32>,
    pub level_count: Option<u32>,
}

impl Image {
    pub(crate) fn get_or_create_view(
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
                let create_info = vk::ImageViewCreateInfo::default()
                    .format(self.format.to_vk())
                    .view_type(self.size.view_type())
                    .components(vk::ComponentMapping {
                        r: vk::ComponentSwizzle::R,
                        g: vk::ComponentSwizzle::G,
                        b: vk::ComponentSwizzle::B,
                        a: vk::ComponentSwizzle::A,
                    })
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: decl.aspect.to_vk(),
                        base_mip_level: decl.base_mip_level.unwrap_or(0),
                        level_count: decl.level_count.unwrap_or(self.mip_levels),
                        base_array_layer: decl.base_array_level.unwrap_or(0),
                        layer_count: decl.level_count.unwrap_or(self.size.layers()),
                    })
                    .image(self.image);
                // SAFETY: `create_info` names `self.image`, an Image that `device` created
                // and that lives in the `images` pool behind the caller's guard, and its format,
                // view type and subresource range come from that Image's own declaration, so the
                // view is compatible with it. The create info outlives the call and `None` matches
                // the default allocation callbacks the Image was created with.
                let view = unsafe { device.create_image_view(&create_info, None) }?;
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
        self.pools.write().images.insert(Image {
            image,
            memory: None,
            size: decl.size,
            mip_levels: decl.mip_levels,
            format: decl.format,
            usage: decl.usage,
            views: Default::default(),
        })
    }

    /// Creates an Image from its declaration and allocates its memory.
    ///
    /// The Image is device-local and optimally tiled; a view per aspect is created on demand.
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
        // SAFETY: `image` is an `ImageWrapper` that `ImageWrapper::new` created on
        // `self.raw()` and that has not been taken yet, so it holds a live handle of this device.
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
        // SAFETY: `image` is still held by its wrapper, so its handle is live, and `memory` is
        // a block `MemoryWrapper::new` allocated on this device for the size and memory type bits
        // of `memory_req`, so the binding satisfies the requirements the driver reported.
        unsafe {
            self.raw()
                .bind_image_memory(*image, *memory.memory(), memory.offset())
        }?;

        Ok(self.pools.write().images.insert(Image {
            image: image.take(),
            memory: Some(memory.take()),
            size: decl.size,
            mip_levels: decl.mip_levels,
            format: decl.format,
            usage: decl.usage,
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
