//! Texture payloads.

use backend::{Format, ImageSize};
use ddsfile::{Caps2, D3D10ResourceDimension, DataFormat, Dds, DxgiFormat, MiscFlag};
use speedy::{LittleEndian, Readable, Reader, Writable, Writer};
use uuid::uuid;
use vfs::VfsPath;

use crate::{Asset, AssetId};

/// A texture, stored as a DDS file.
///
/// [`Dds`] is a foreign type with no serialization support, so it is wrapped to
/// name the asset type. The payload is the length of the DDS file followed by
/// the file bytes.
///
/// A loaded asset is always one the renderer can take: its format is a
/// [`Format`], its extents are not zero, and its mip chains fit the stored data.
#[derive(Debug)]
pub struct ImageAsset(pub Dds);

impl Asset for ImageAsset {
    const EXTENSION: &'static str = "texture";

    const TYPE: uuid::Uuid = uuid!("9d74b524-aa3c-4bf4-9e2d-d3bb0d083b38");

    const VERSION: u32 = 1;
}

/// Where an image comes from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Readable, Writable)]
pub enum ImageAssetPath {
    /// A standalone image file.
    File(VfsPath),
    /// An image inside a source file.
    Embedded {
        /// The source file that carries the image.
        source: VfsPath,
        /// The image to take from it.
        image: ImageReference,
    },
}

/// Selects an image inside a source file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Readable, Writable)]
pub enum ImageReference {
    /// The image at this position in the source's image list.
    Index(u32),
    /// The image with this name.
    Name(String),
}

/// How the renderer reads an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Readable, Writable)]
pub enum ImageAssetPurpose {
    /// Color data, read as sRGB.
    Texture,
    /// Linear data, read without a transfer function.
    NonColor,
    /// A tangent-space normal map, read as two channels.
    ///
    /// The blue and alpha channels are ignored.
    Normal,
}

/// Identifies one processed image.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Readable, Writable)]
pub struct ImageAssetId {
    source: ImageAssetPath,
    purpose: ImageAssetPurpose,
    need_mips: bool,
    need_compression: bool,
}

impl ImageAssetId {
    /// Names the image `source` provides, processed for `purpose`.
    ///
    /// Mip generation and compression are off.
    #[must_use]
    pub fn new(source: ImageAssetPath, purpose: ImageAssetPurpose) -> Self {
        Self {
            source,
            purpose,
            need_mips: false,
            need_compression: false,
        }
    }

    /// Sets whether the processed image has a mip chain.
    #[must_use]
    pub fn with_mips(mut self, need_mips: bool) -> Self {
        self.need_mips = need_mips;
        self
    }

    /// Sets whether the processed image is block-compressed.
    #[must_use]
    pub fn with_compression(mut self, need_compression: bool) -> Self {
        self.need_compression = need_compression;
        self
    }

    /// Returns where the image comes from.
    #[must_use]
    pub fn source(&self) -> &ImageAssetPath {
        &self.source
    }

    /// Returns how the renderer reads the image.
    #[must_use]
    pub fn purpose(&self) -> ImageAssetPurpose {
        self.purpose
    }

    /// Returns whether the processed image has a mip chain.
    #[must_use]
    pub fn need_mips(&self) -> bool {
        self.need_mips
    }

    /// Returns whether the processed image is block-compressed.
    #[must_use]
    pub fn need_compression(&self) -> bool {
        self.need_compression
    }
}

impl AssetId<ImageAsset> for ImageAssetId {}

impl ImageAsset {
    /// Returns the shape of the Image the texture is uploaded into.
    ///
    /// # Panics
    ///
    /// When the asset was built from a [`Dds`] directly rather than loaded: on a
    /// zero extent, or on a cube whose width and height differ.
    #[must_use]
    pub fn size(&self) -> ImageSize {
        let width = self.0.get_width();
        let height = self.0.get_height();
        let depth = self.0.get_depth();
        let layers = self.0.get_num_array_layers();

        if self.resource_dimension() == D3D10ResourceDimension::Texture1D {
            return if layers > 1 {
                ImageSize::image1d_array(width, layers)
            } else {
                ImageSize::image1d(width)
            };
        }
        if depth > 1 {
            return ImageSize::image3d(width, height, depth);
        }
        if self.is_cube() && layers == 6 {
            return ImageSize::image_cube(width, height);
        }
        if layers > 1 {
            return ImageSize::image2d_array(width, height, layers);
        }
        ImageSize::image2d(width, height)
    }

    /// Returns the number of mip levels the texture has, the base level included.
    #[must_use]
    pub fn mip_count(&self) -> u32 {
        self.0.get_num_mipmap_levels()
    }

    /// Returns the texel format of the texture.
    ///
    /// # Panics
    ///
    /// When the asset was built from a [`Dds`] directly with a format the
    /// renderer has no work for.
    #[must_use]
    pub fn format(&self) -> Format {
        self.0
            .get_dxgi_format()
            .and_then(format_of)
            .expect("DDS format must be one the renderer supports")
    }

    /// Returns the texels of mip `mip` of array layer `level`, or `None` when
    /// either index is out of range or the stored data does not cover them.
    #[must_use]
    pub fn get(&self, level: u32, mip: u32) -> Option<&[u8]> {
        let format = self.0.get_dxgi_format()?;
        if level >= self.0.get_num_array_layers() || mip >= self.0.get_num_mipmap_levels() {
            return None;
        }
        let (offset, size) = self.mip_range(&format, mip)?;
        let stride = usize::try_from(self.0.get_array_stride().ok()?).ok()?;
        let start = usize::try_from(level)
            .ok()?
            .checked_mul(stride)?
            .checked_add(offset)?;
        self.0.data.get(start..start.checked_add(size)?)
    }

    fn resource_dimension(&self) -> D3D10ResourceDimension {
        match &self.0.header10 {
            Some(header10) => header10.resource_dimension,
            None => D3D10ResourceDimension::Unknown,
        }
    }

    fn is_cube(&self) -> bool {
        match &self.0.header10 {
            Some(header10) => header10.misc_flag.contains(MiscFlag::TEXTURECUBE),
            None => self.0.header.caps2.contains(Caps2::CUBEMAP),
        }
    }

    fn mip_range(&self, format: &DxgiFormat, mip: u32) -> Option<(usize, usize)> {
        let pitch_height = format.get_pitch_height();
        let mut width = self.0.get_width();
        let mut height = self.0.get_height();
        let mut depth = self.0.get_depth();
        let mut offset = 0;

        for level in 0..self.0.get_num_mipmap_levels() {
            let pitch = u64::from(format.get_pitch(width)?);
            let rows = u64::from(height.div_ceil(pitch_height));
            let size = usize::try_from(pitch * rows * u64::from(depth)).ok()?;
            if level == mip {
                return Some((offset, size));
            }
            offset = offset.checked_add(size)?;
            width = (width / 2).max(1);
            height = (height / 2).max(1);
            depth = (depth / 2).max(1);
        }
        None
    }

    fn validate(&self) -> Result<(), &'static str> {
        if self.0.get_dxgi_format().and_then(format_of).is_none() {
            return Err("DDS format is not one the renderer supports");
        }
        if self.0.get_width() == 0 || self.0.get_height() == 0 || self.0.get_depth() == 0 {
            return Err("DDS extents must not be zero");
        }
        if self.is_cube() && self.0.get_width() != self.0.get_height() {
            return Err("DDS cube faces must be square");
        }
        let stride = self
            .0
            .get_array_stride()
            .map_err(|_| "DDS mip chain is not addressable")?;
        let covered = u64::from(stride) * u64::from(self.0.get_num_array_layers());
        if covered > self.0.data.len() as u64 {
            return Err("DDS data is shorter than its mip chains");
        }
        Ok(())
    }
}

impl<'a> Readable<'a, LittleEndian> for ImageAsset {
    fn read_from<R: Reader<'a, LittleEndian>>(reader: &mut R) -> Result<Self, speedy::Error> {
        let len = usize::try_from(reader.read_u64()?)
            .map_err(|_| speedy::Error::custom("image payload length does not fit in memory"))?;
        if reader.can_read_at_least(len) == Some(false) {
            return Err(speedy::Error::custom(
                "image payload is shorter than its length",
            ));
        }
        let mut data = vec![0; len];
        reader.read_bytes(&mut data)?;
        let mut data = data.as_slice();
        let image = ImageAsset(Dds::read(&mut data).map_err(speedy::Error::custom)?);
        image.validate().map_err(speedy::Error::custom)?;
        Ok(image)
    }
}

impl Writable<LittleEndian> for ImageAsset {
    fn write_to<W: ?Sized + Writer<LittleEndian>>(
        &self,
        writer: &mut W,
    ) -> Result<(), speedy::Error> {
        let mut data = Vec::new();
        self.0.write(&mut data).map_err(speedy::Error::custom)?;
        writer.write_u64(data.len() as u64)?;
        writer.write_bytes(&data)
    }
}

fn format_of(format: DxgiFormat) -> Option<Format> {
    Some(match format {
        DxgiFormat::R8_UNorm => Format::R8Unorm,
        DxgiFormat::R8_SNorm => Format::R8Snorm,
        DxgiFormat::R8_UInt => Format::R8Uint,
        DxgiFormat::R8_SInt => Format::R8Sint,
        DxgiFormat::R8G8_UNorm => Format::R8G8Unorm,
        DxgiFormat::R8G8_SNorm => Format::R8G8Snorm,
        DxgiFormat::R8G8_UInt => Format::R8G8Uint,
        DxgiFormat::R8G8_SInt => Format::R8G8Sint,
        DxgiFormat::R8G8B8A8_UNorm => Format::R8G8B8A8Unorm,
        DxgiFormat::R8G8B8A8_SNorm => Format::R8G8B8A8Snorm,
        DxgiFormat::R8G8B8A8_UInt => Format::R8G8B8A8Uint,
        DxgiFormat::R8G8B8A8_SInt => Format::R8G8B8A8Sint,
        DxgiFormat::R8G8B8A8_UNorm_sRGB => Format::R8G8B8A8Srgb,
        DxgiFormat::B8G8R8A8_UNorm => Format::B8G8R8A8Unorm,
        DxgiFormat::B8G8R8A8_UNorm_sRGB => Format::B8G8R8A8Srgb,
        DxgiFormat::R16_UNorm => Format::R16Unorm,
        DxgiFormat::R16_SNorm => Format::R16Snorm,
        DxgiFormat::R16_UInt => Format::R16Uint,
        DxgiFormat::R16_SInt => Format::R16Sint,
        DxgiFormat::R16_Float => Format::R16Sfloat,
        DxgiFormat::R16G16_UNorm => Format::R16G16Unorm,
        DxgiFormat::R16G16_SNorm => Format::R16G16Snorm,
        DxgiFormat::R16G16_UInt => Format::R16G16Uint,
        DxgiFormat::R16G16_SInt => Format::R16G16Sint,
        DxgiFormat::R16G16_Float => Format::R16G16Sfloat,
        DxgiFormat::R16G16B16A16_UNorm => Format::R16G16B16A16Unorm,
        DxgiFormat::R16G16B16A16_SNorm => Format::R16G16B16A16Snorm,
        DxgiFormat::R16G16B16A16_UInt => Format::R16G16B16A16Uint,
        DxgiFormat::R16G16B16A16_SInt => Format::R16G16B16A16Sint,
        DxgiFormat::R16G16B16A16_Float => Format::R16G16B16A16Sfloat,
        DxgiFormat::R32_UInt => Format::R32Uint,
        DxgiFormat::R32_SInt => Format::R32Sint,
        DxgiFormat::R32_Float => Format::R32Sfloat,
        DxgiFormat::R32G32_UInt => Format::R32G32Uint,
        DxgiFormat::R32G32_SInt => Format::R32G32Sint,
        DxgiFormat::R32G32_Float => Format::R32G32Sfloat,
        DxgiFormat::R32G32B32_UInt => Format::R32G32B32Uint,
        DxgiFormat::R32G32B32_SInt => Format::R32G32B32Sint,
        DxgiFormat::R32G32B32_Float => Format::R32G32B32Sfloat,
        DxgiFormat::R32G32B32A32_UInt => Format::R32G32B32A32Uint,
        DxgiFormat::R32G32B32A32_SInt => Format::R32G32B32A32Sint,
        DxgiFormat::R32G32B32A32_Float => Format::R32G32B32A32Sfloat,
        DxgiFormat::BC1_UNorm => Format::Bc1RgbUnorm,
        DxgiFormat::BC1_UNorm_sRGB => Format::Bc1RgbUnormSrgb,
        DxgiFormat::BC2_UNorm => Format::Bc2RgbaUnorm,
        DxgiFormat::BC2_UNorm_sRGB => Format::Bc2RgbaUnormSrgb,
        DxgiFormat::BC3_UNorm => Format::Bc3RgbaUnorm,
        DxgiFormat::BC3_UNorm_sRGB => Format::Bc3RgbaUnormSrgb,
        DxgiFormat::BC4_UNorm => Format::Bc4RUnorm,
        DxgiFormat::BC4_SNorm => Format::Bc4RSnorm,
        DxgiFormat::BC5_UNorm => Format::Bc5RgUnorm,
        DxgiFormat::BC5_SNorm => Format::Bc5RgSnorm,
        DxgiFormat::BC6H_UF16 => Format::Bc6hRgbUfloat,
        DxgiFormat::BC6H_SF16 => Format::Bc6hRgbFloat,
        DxgiFormat::BC7_UNorm => Format::Bc7RgbaUnorm,
        DxgiFormat::BC7_UNorm_sRGB => Format::Bc7RgbaUnormSrgb,
        _ => return None,
    })
}
