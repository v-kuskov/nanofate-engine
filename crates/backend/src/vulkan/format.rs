// SPDX-License-Identifier: GPL-3.0-or-later

use ash::vk;

macro_rules! formats {
    ($($(#[$doc:meta])* $name:ident = $vk:ident,)*) => {
        /// The texel format of an Image or of an Attachment.
        ///
        /// The set is closed: it covers the basic color and depth formats and the desktop
        /// block-compressed families, so an Image or a Pipeline can only be declared in a format the
        /// renderer has work for.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Format {
            $(
                $(#[$doc])*
                $name,
            )*
        }

        impl Format {
            pub(crate) fn to_vk(self) -> vk::Format {
                match self {
                    $(Self::$name => vk::Format::$vk,)*
                }
            }

            pub(crate) fn from_vk(format: vk::Format) -> Option<Self> {
                match format {
                    $(vk::Format::$vk => Some(Self::$name),)*
                    _ => None,
                }
            }
        }
    };
}

formats! {
    /// One 8-bit channel, normalized.
    R8Unorm = R8_UNORM,
    /// One 8-bit channel, signed normalized.
    R8Snorm = R8_SNORM,
    /// One 8-bit channel, unsigned integer.
    R8Uint = R8_UINT,
    /// One 8-bit channel, signed integer.
    R8Sint = R8_SINT,
    /// Two 8-bit channels, normalized.
    R8G8Unorm = R8G8_UNORM,
    /// Two 8-bit channels, signed normalized.
    R8G8Snorm = R8G8_SNORM,
    /// Two 8-bit channels, unsigned integer.
    R8G8Uint = R8G8_UINT,
    /// Two 8-bit channels, signed integer.
    R8G8Sint = R8G8_SINT,
    /// Three 8-bit channels, normalized.
    R8G8B8Unorm = R8G8B8_UNORM,
    /// Three 8-bit channels, signed normalized.
    R8G8B8Snorm = R8G8B8_SNORM,
    /// Three 8-bit channels, unsigned integer.
    R8G8B8Uint = R8G8B8_UINT,
    /// Three 8-bit channels, signed integer.
    R8G8B8Sint = R8G8B8_SINT,
    /// Three 8-bit channels, normalized, with an sRGB transfer function.
    R8G8B8Srgb = R8G8B8_SRGB,
    /// Three 8-bit channels in BGR order, normalized.
    B8G8R8Unorm = B8G8R8_UNORM,
    /// Three 8-bit channels in BGR order, signed normalized.
    B8G8R8Snorm = B8G8R8_SNORM,
    /// Three 8-bit channels in BGR order, unsigned integer.
    B8G8R8Uint = B8G8R8_UINT,
    /// Three 8-bit channels in BGR order, signed integer.
    B8G8R8Sint = B8G8R8_SINT,
    /// Three 8-bit channels in BGR order, normalized, with an sRGB transfer function.
    B8G8R8Srgb = B8G8R8_SRGB,
    /// Four 8-bit channels in RGBA order, normalized.
    R8G8B8A8Unorm = R8G8B8A8_UNORM,
    /// Four 8-bit channels in RGBA order, signed normalized.
    R8G8B8A8Snorm = R8G8B8A8_SNORM,
    /// Four 8-bit channels in RGBA order, unsigned integer.
    R8G8B8A8Uint = R8G8B8A8_UINT,
    /// Four 8-bit channels in RGBA order, signed integer.
    R8G8B8A8Sint = R8G8B8A8_SINT,
    /// Four 8-bit channels in RGBA order, normalized, with an sRGB transfer function.
    R8G8B8A8Srgb = R8G8B8A8_SRGB,
    /// Four 8-bit channels in BGRA order, normalized.
    B8G8R8A8Unorm = B8G8R8A8_UNORM,
    /// Four 8-bit channels in BGRA order, signed normalized.
    B8G8R8A8Snorm = B8G8R8A8_SNORM,
    /// Four 8-bit channels in BGRA order, unsigned integer.
    B8G8R8A8Uint = B8G8R8A8_UINT,
    /// Four 8-bit channels in BGRA order, signed integer.
    B8G8R8A8Sint = B8G8R8A8_SINT,
    /// Four 8-bit channels in BGRA order, normalized, with an sRGB transfer function.
    B8G8R8A8Srgb = B8G8R8A8_SRGB,
    /// Four 8-bit channels in ABGR order, normalized.
    A8B8G8R8Unorm = A8B8G8R8_UNORM_PACK32,
    /// Four 8-bit channels in ABGR order, signed normalized.
    A8B8G8R8Snorm = A8B8G8R8_SNORM_PACK32,
    /// Four 8-bit channels in ABGR order, unsigned integer.
    A8B8G8R8Uint = A8B8G8R8_UINT_PACK32,
    /// Four 8-bit channels in ABGR order, signed integer.
    A8B8G8R8Sint = A8B8G8R8_SINT_PACK32,
    /// Four 8-bit channels in ABGR order, normalized, with an sRGB transfer function.
    A8B8G8R8Srgb = A8B8G8R8_SRGB_PACK32,
    /// One 16-bit channel, normalized.
    R16Unorm = R16_UNORM,
    /// One 16-bit channel, signed normalized.
    R16Snorm = R16_SNORM,
    /// One 16-bit channel, unsigned integer.
    R16Uint = R16_UINT,
    /// One 16-bit channel, signed integer.
    R16Sint = R16_SINT,
    /// One 16-bit float channel.
    R16Sfloat = R16_SFLOAT,
    /// Two 16-bit channels, normalized.
    R16G16Unorm = R16G16_UNORM,
    /// Two 16-bit channels, signed normalized.
    R16G16Snorm = R16G16_SNORM,
    /// Two 16-bit channels, unsigned integer.
    R16G16Uint = R16G16_UINT,
    /// Two 16-bit channels, signed integer.
    R16G16Sint = R16G16_SINT,
    /// Two 16-bit float channels.
    R16G16Sfloat = R16G16_SFLOAT,
    /// Three 16-bit channels, normalized.
    R16G16B16Unorm = R16G16B16_UNORM,
    /// Three 16-bit channels, signed normalized.
    R16G16B16Snorm = R16G16B16_SNORM,
    /// Three 16-bit channels, unsigned integer.
    R16G16B16Uint = R16G16B16_UINT,
    /// Three 16-bit channels, signed integer.
    R16G16B16Sint = R16G16B16_SINT,
    /// Three 16-bit float channels.
    R16G16B16Sfloat = R16G16B16_SFLOAT,
    /// Four 16-bit channels, normalized.
    R16G16B16A16Unorm = R16G16B16A16_UNORM,
    /// Four 16-bit channels, signed normalized.
    R16G16B16A16Snorm = R16G16B16A16_SNORM,
    /// Four 16-bit channels, unsigned integer.
    R16G16B16A16Uint = R16G16B16A16_UINT,
    /// Four 16-bit channels, signed integer.
    R16G16B16A16Sint = R16G16B16A16_SINT,
    /// Four 16-bit float channels.
    R16G16B16A16Sfloat = R16G16B16A16_SFLOAT,
    /// One 32-bit channel, unsigned integer.
    R32Uint = R32_UINT,
    /// One 32-bit channel, signed integer.
    R32Sint = R32_SINT,
    /// One 32-bit float channel.
    R32Sfloat = R32_SFLOAT,
    /// Two 32-bit channels, unsigned integer.
    R32G32Uint = R32G32_UINT,
    /// Two 32-bit channels, signed integer.
    R32G32Sint = R32G32_SINT,
    /// Two 32-bit float channels.
    R32G32Sfloat = R32G32_SFLOAT,
    /// Three 32-bit channels, unsigned integer.
    R32G32B32Uint = R32G32B32_UINT,
    /// Three 32-bit channels, signed integer.
    R32G32B32Sint = R32G32B32_SINT,
    /// Three 32-bit float channels.
    R32G32B32Sfloat = R32G32B32_SFLOAT,
    /// Four 32-bit channels, unsigned integer.
    R32G32B32A32Uint = R32G32B32A32_UINT,
    /// Four 32-bit channels, signed integer.
    R32G32B32A32Sint = R32G32B32A32_SINT,
    /// Four 32-bit float channels.
    R32G32B32A32Sfloat = R32G32B32A32_SFLOAT,
    /// One 16-bit normalized depth channel.
    Depth16Unorm = D16_UNORM,
    /// One 32-bit float depth channel.
    Depth32Float = D32_SFLOAT,
    /// A 24-bit normalized depth channel and an 8-bit unsigned integer stencil channel.
    Depth24UnormStencil8 = D24_UNORM_S8_UINT,
    /// A 32-bit float depth channel and an 8-bit unsigned integer stencil channel.
    Depth32FloatStencil8 = D32_SFLOAT_S8_UINT,
    /// One 8-bit unsigned integer stencil channel.
    Stencil8 = S8_UINT,
    /// RGB in 4x4 blocks, BC1 compressed, normalized.
    Bc1RgbUnorm = BC1_RGB_UNORM_BLOCK,
    /// RGB in 4x4 blocks, BC1 compressed, normalized, with an sRGB transfer function.
    Bc1RgbUnormSrgb = BC1_RGB_SRGB_BLOCK,
    /// RGBA in 4x4 blocks, BC1 compressed, normalized.
    Bc1RgbaUnorm = BC1_RGBA_UNORM_BLOCK,
    /// RGBA in 4x4 blocks, BC1 compressed, normalized, with an sRGB transfer function.
    Bc1RgbaUnormSrgb = BC1_RGBA_SRGB_BLOCK,
    /// RGBA in 4x4 blocks, BC2 compressed, normalized.
    Bc2RgbaUnorm = BC2_UNORM_BLOCK,
    /// RGBA in 4x4 blocks, BC2 compressed, normalized, with an sRGB transfer function.
    Bc2RgbaUnormSrgb = BC2_SRGB_BLOCK,
    /// RGBA in 4x4 blocks, BC3 compressed, normalized.
    Bc3RgbaUnorm = BC3_UNORM_BLOCK,
    /// RGBA in 4x4 blocks, BC3 compressed, normalized, with an sRGB transfer function.
    Bc3RgbaUnormSrgb = BC3_SRGB_BLOCK,
    /// One channel in 4x4 blocks, BC4 compressed, normalized.
    Bc4RUnorm = BC4_UNORM_BLOCK,
    /// One channel in 4x4 blocks, BC4 compressed, signed normalized.
    Bc4RSnorm = BC4_SNORM_BLOCK,
    /// Two channels in 4x4 blocks, BC5 compressed, normalized.
    Bc5RgUnorm = BC5_UNORM_BLOCK,
    /// Two channels in 4x4 blocks, BC5 compressed, signed normalized.
    Bc5RgSnorm = BC5_SNORM_BLOCK,
    /// HDR RGB in 4x4 blocks, BC6H compressed, unsigned float.
    Bc6hRgbUfloat = BC6H_UFLOAT_BLOCK,
    /// HDR RGB in 4x4 blocks, BC6H compressed, signed float.
    Bc6hRgbFloat = BC6H_SFLOAT_BLOCK,
    /// RGBA in 4x4 blocks, BC7 compressed, normalized.
    Bc7RgbaUnorm = BC7_UNORM_BLOCK,
    /// RGBA in 4x4 blocks, BC7 compressed, normalized, with an sRGB transfer function.
    Bc7RgbaUnormSrgb = BC7_SRGB_BLOCK,
}
