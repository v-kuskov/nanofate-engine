// SPDX-License-Identifier: GPL-3.0-or-later

//! Image payloads.

use backend::{ImageSize, vk};
use speedy::{LittleEndian, Readable, Reader, Writable, Writer};
use thiserror::Error;
use uuid::uuid;

use crate::{Asset, Compression};

/// The texel format an Image Asset stores.
///
/// The set is closed: it holds every format the image processor writes, and each
/// variant maps to a [`vk::Format`] the renderer has work for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Readable, Writable)]
#[speedy(tag_type = u8)]
pub enum ImageAssetFormat {
    /// One 8-bit channel.
    Gray8Unorm,
    /// Two 8-bit channels.
    GrayAlpha8Unorm,
    /// Four 8-bit channels in RGBA order.
    Rgba8Unorm,
    /// Four 8-bit channels in RGBA order, read through the sRGB transfer
    /// function.
    Rgba8UnormSrgb,
    /// Four 16-bit float channels in RGBA order.
    Rgba16Sfloat,
    /// A BC4 block of one 8-bit channel.
    Bc4GrayUnorm,
    /// A BC5 block of two 8-bit channels.
    Bc5GrayAlphaUnorm,
    /// A BC6H block of three 16-bit float channels.
    Bc6hRgbUfloat,
    /// A BC7 block of four 8-bit channels.
    Bc7RgbaUnorm,
    /// A BC7 block of four 8-bit channels, read through the sRGB transfer
    /// function.
    Bc7RgbaUnormSrgb,
}

#[derive(Clone, Copy)]
struct Extent {
    width: u32,
    height: u32,
}

impl Extent {
    fn halved(self) -> Self {
        Self {
            width: (self.width / 2).max(1),
            height: (self.height / 2).max(1),
        }
    }
}

#[derive(Clone, Copy)]
struct TexelBlock {
    width: u32,
    height: u32,
    bytes: u32,
}

impl TexelBlock {
    const fn texel(bytes: u32) -> Self {
        Self {
            width: 1,
            height: 1,
            bytes,
        }
    }

    const fn four_by_four(bytes: u32) -> Self {
        Self {
            width: 4,
            height: 4,
            bytes,
        }
    }
}

impl ImageAssetFormat {
    fn texel_block(self) -> TexelBlock {
        match self {
            Self::Gray8Unorm => TexelBlock::texel(1),
            Self::GrayAlpha8Unorm => TexelBlock::texel(2),
            Self::Rgba8Unorm | Self::Rgba8UnormSrgb => TexelBlock::texel(4),
            Self::Rgba16Sfloat => TexelBlock::texel(8),
            Self::Bc4GrayUnorm => TexelBlock::four_by_four(8),
            Self::Bc5GrayAlphaUnorm
            | Self::Bc6hRgbUfloat
            | Self::Bc7RgbaUnorm
            | Self::Bc7RgbaUnormSrgb => TexelBlock::four_by_four(16),
        }
    }

    fn mip_len(self, extent: Extent) -> u128 {
        let block = self.texel_block();
        let blocks = u128::from(extent.width.div_ceil(block.width))
            * u128::from(extent.height.div_ceil(block.height));
        blocks * u128::from(block.bytes)
    }

    fn backend_format(self) -> vk::Format {
        match self {
            Self::Gray8Unorm => vk::Format::R8_UNORM,
            Self::GrayAlpha8Unorm => vk::Format::R8G8_UNORM,
            Self::Rgba8Unorm => vk::Format::R8G8B8A8_UNORM,
            Self::Rgba8UnormSrgb => vk::Format::R8G8B8A8_SRGB,
            Self::Rgba16Sfloat => vk::Format::R16G16B16A16_SFLOAT,
            Self::Bc4GrayUnorm => vk::Format::BC4_UNORM_BLOCK,
            Self::Bc5GrayAlphaUnorm => vk::Format::BC5_UNORM_BLOCK,
            Self::Bc6hRgbUfloat => vk::Format::BC6H_UFLOAT_BLOCK,
            Self::Bc7RgbaUnorm => vk::Format::BC7_UNORM_BLOCK,
            Self::Bc7RgbaUnormSrgb => vk::Format::BC7_SRGB_BLOCK,
        }
    }
}

/// A reason the metadata of an Image Asset does not describe an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
enum UnfitError {
    /// An extent is zero.
    #[error("an extent is zero")]
    ZeroExtent,
    /// The mip count is zero.
    #[error("the mip count is zero")]
    ZeroMipCount,
    /// The mip count is longer than the extents allow.
    #[error("the mip count is longer than the extents allow")]
    MipCountTooLong,
    /// The layer count is zero.
    #[error("the layer count is zero")]
    ZeroLayerCount,
    /// The texel data is not the length of the mip chain.
    #[error("the texel data is not the length of the mip chain")]
    TexelDataLength,
}

/// An Image the renderer uploads: its texel format, its extents, its layer
/// count, its mip chain, and the texel data of that chain.
///
/// The payload is the metadata, then the Texel Data. The Texel Data is
/// layer-major and, within one layer, mip-major: layer 0 with mip 0, mip 1, and
/// so on, then layer 1 with its whole chain, with no byte between them. One mip
/// of one layer is one contiguous slice, and it starts at a multiple of the
/// texel block size.
///
/// An asset is always one the renderer can take: its extents are not zero, its
/// layer count is not zero, its mip count fits its extents, and its texel data
/// is exactly as long as the chains need.
///
/// An Image Asset carries no name, so no name reaches it: a reader reaches it by
/// the Asset Ref that a payload of its Bundle stores.
#[derive(Debug)]
pub struct ImageAsset {
    format: ImageAssetFormat,
    mip_count: u8,
    width: u32,
    height: u32,
    layer_count: u32,
    texel_data: Vec<u8>,
}

impl Asset for ImageAsset {
    const TYPE: uuid::Uuid = uuid!("9d74b524-aa3c-4bf4-9e2d-d3bb0d083b38");

    const VERSION: u32 = 3;

    // Textures, especially block compressed, compressed good
    const COMPRESSION: Compression = Compression::Zstd { level: 20 };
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

impl ImageAssetPurpose {
    /// Returns the name of this purpose.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Texture => "texture",
            Self::NonColor => "non_color",
            Self::Normal => "normal",
        }
    }
}

impl ImageAsset {
    /// Creates an asset from its parts.
    ///
    /// # Panics
    ///
    /// When the parts do not describe an Image the renderer can take: an extent
    /// of zero, a layer count of zero, a mip count of zero or one the extents do
    /// not allow, or texel data whose length is not the length of the layer
    /// chains.
    #[must_use]
    pub fn new(
        format: ImageAssetFormat,
        mip_count: u8,
        width: u32,
        height: u32,
        layer_count: u32,
        texel_data: Vec<u8>,
    ) -> Self {
        match Self::checked(format, mip_count, width, height, layer_count, texel_data) {
            Ok(image) => image,
            Err(reason) => panic!("the image asset is not one the renderer can take: {reason}"),
        }
    }

    /// Returns the number of mip levels that a full chain of these extents
    /// holds, the base level included.
    #[must_use]
    pub fn full_mip_count(width: u32, height: u32) -> u8 {
        u8::try_from(u32::BITS - width.max(height).leading_zeros())
            .expect("a chain of a u32 extent has at most 32 levels")
    }

    /// Returns the shape of the Image the asset is uploaded into.
    ///
    /// A single layer reports a 2D Image and a layer count above one reports a
    /// 2D array Image.
    #[must_use]
    pub fn size(&self) -> ImageSize {
        if self.layer_count > 1 {
            ImageSize::image2d_array(self.width, self.height, self.layer_count)
        } else {
            ImageSize::image2d(self.width, self.height)
        }
    }

    /// Returns the number of array layers of the Image.
    #[must_use]
    pub fn layer_count(&self) -> u32 {
        self.layer_count
    }

    /// Returns the number of mip levels, the base level included.
    #[must_use]
    pub fn mip_count(&self) -> u32 {
        u32::from(self.mip_count)
    }

    /// Returns the texel format of the Image.
    #[must_use]
    pub fn format(&self) -> vk::Format {
        self.format.backend_format()
    }

    /// Returns the texels of mip `mip` of array layer `layer`, or `None` when
    /// either index is out of range.
    #[must_use]
    pub fn get(&self, layer: u32, mip: u32) -> Option<&[u8]> {
        if layer >= self.layer_count || mip >= u32::from(self.mip_count) {
            return None;
        }
        let layer_start = self
            .texel_len(u32::from(self.mip_count))
            .checked_mul(u128::from(layer))?;
        let start = usize::try_from(layer_start + self.texel_len(mip)).ok()?;
        let len = usize::try_from(self.format.mip_len(self.mip_extent(mip))).ok()?;
        self.texel_data.get(start..start.checked_add(len)?)
    }

    fn checked(
        format: ImageAssetFormat,
        mip_count: u8,
        width: u32,
        height: u32,
        layer_count: u32,
        texel_data: Vec<u8>,
    ) -> Result<Self, UnfitError> {
        if width == 0 || height == 0 {
            return Err(UnfitError::ZeroExtent);
        }
        if layer_count == 0 {
            return Err(UnfitError::ZeroLayerCount);
        }
        if mip_count == 0 {
            return Err(UnfitError::ZeroMipCount);
        }
        if mip_count > Self::full_mip_count(width, height) {
            return Err(UnfitError::MipCountTooLong);
        }
        let asset = Self {
            format,
            mip_count,
            width,
            height,
            layer_count,
            texel_data,
        };
        if asset
            .texel_len(u32::from(mip_count))
            .checked_mul(u128::from(layer_count))
            != Some(asset.texel_data.len() as u128)
        {
            return Err(UnfitError::TexelDataLength);
        }
        Ok(asset)
    }

    fn extent(&self) -> Extent {
        Extent {
            width: self.width,
            height: self.height,
        }
    }

    fn mip_extent(&self, mip: u32) -> Extent {
        (0..mip).fold(self.extent(), |extent, _| extent.halved())
    }

    fn texel_len(&self, mip_count: u32) -> u128 {
        let mut total = 0;
        let mut extent = self.extent();
        for _ in 0..mip_count {
            total += self.format.mip_len(extent);
            extent = extent.halved();
        }
        total
    }
}

impl<'a> Readable<'a, LittleEndian> for ImageAsset {
    fn read_from<R: Reader<'a, LittleEndian>>(reader: &mut R) -> Result<Self, speedy::Error> {
        let format = ImageAssetFormat::read_from(reader)?;
        let mip_count = u8::read_from(reader)?;
        let width = u32::read_from(reader)?;
        let height = u32::read_from(reader)?;
        let layer_count = u32::read_from(reader)?;
        let len = usize::try_from(reader.read_u64()?)
            .map_err(|_| speedy::Error::custom("image texel data length does not fit in memory"))?;
        if reader.can_read_at_least(len) == Some(false) {
            return Err(speedy::Error::custom(
                "image texel data is shorter than its length",
            ));
        }
        let mut texel_data = vec![0; len];
        reader.read_bytes(&mut texel_data)?;
        Self::checked(format, mip_count, width, height, layer_count, texel_data)
            .map_err(speedy::Error::custom)
    }
}

impl Writable<LittleEndian> for ImageAsset {
    fn write_to<W: ?Sized + Writer<LittleEndian>>(
        &self,
        writer: &mut W,
    ) -> Result<(), speedy::Error> {
        self.format.write_to(writer)?;
        self.mip_count.write_to(writer)?;
        self.width.write_to(writer)?;
        self.height.write_to(writer)?;
        self.layer_count.write_to(writer)?;
        writer.write_u64(self.texel_data.len() as u64)?;
        writer.write_bytes(&self.texel_data)
    }
}
