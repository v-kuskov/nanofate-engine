use assets::{ImageAsset, ImageAssetId, ImageAssetPurpose};
use ddsfile::{AlphaMode, D3D10ResourceDimension, Dds, DxgiFormat, NewDxgiParams};
use half::f16;
use image::{ColorType, DynamicImage, GenericImageView, imageops::FilterType};
use thiserror::Error;

use crate::AssetProcessingError;

use super::ContentProcessor;

#[derive(Debug, Error)]
enum ImageRule {
    #[error("image has a zero extent")]
    Empty,
    #[error(transparent)]
    Dds(#[from] ddsfile::Error),
}

/// Turns image content into a texture asset.
///
/// The processor chooses the texel format from the purpose and from the source
/// channels. Compression uses BC7 for color and linear data, BC5 for normals,
/// BC4 for single-channel data, and BC6H for HDR color. When a format cannot
/// carry the source, the processor stores uncompressed texels instead.
pub struct ImageProcessor {
    purpose: ImageAssetPurpose,
    need_mips: bool,
    need_compression: bool,
}

impl ImageProcessor {
    /// Creates a processor for `purpose`.
    ///
    /// Mip generation and compression are off.
    #[must_use]
    pub fn new(purpose: ImageAssetPurpose) -> Self {
        Self {
            purpose,
            need_mips: false,
            need_compression: false,
        }
    }

    /// Creates a processor with the settings of `id`.
    #[must_use]
    pub fn from_id(id: &ImageAssetId) -> Self {
        Self {
            purpose: id.purpose(),
            need_mips: id.need_mips(),
            need_compression: id.need_compression(),
        }
    }

    /// Sets whether the texture has a mip chain.
    #[must_use]
    pub fn with_mips(mut self, need_mips: bool) -> Self {
        self.need_mips = need_mips;
        self
    }

    /// Sets whether the texture is block-compressed.
    #[must_use]
    pub fn with_compression(mut self, need_compression: bool) -> Self {
        self.need_compression = need_compression;
        self
    }
}

impl ContentProcessor<DynamicImage, ImageAsset> for ImageProcessor {
    type Error = AssetProcessingError;

    /// Processes `content` into a texture asset.
    fn process(&self, mut image: DynamicImage) -> Result<ImageAsset, AssetProcessingError> {
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            let reason = ImageRule::Empty;
            log::error!("{reason}");
            return Err(AssetProcessingError::Empty);
        }

        let encoder = Encoder::new(&image, self.purpose, self.need_compression);
        let mip_count = if self.need_mips {
            mip_count(width, height)
        } else {
            1
        };
        let mut dds = match Dds::new_dxgi(NewDxgiParams {
            height,
            width,
            depth: None,
            format: encoder.format(),
            mipmap_levels: Some(mip_count),
            array_layers: Some(1),
            caps2: None,
            is_cubemap: false,
            resource_dimension: D3D10ResourceDimension::Texture2D,
            alpha_mode: encoder.alpha_mode(),
        }) {
            Ok(dds) => dds,
            Err(error) => {
                let reason = ImageRule::Dds(error);
                log::error!("{reason}");
                return Err(AssetProcessingError::Unwritable);
            }
        };

        let mut offset = 0usize;
        for level in 0..mip_count {
            let bytes = encoder.encode(&image);
            let end = offset + bytes.len();
            dds.data
                .get_mut(offset..end)
                .expect("encoded mip level exceeds the DDS data")
                .copy_from_slice(&bytes);
            offset = end;
            if level + 1 < mip_count {
                image = downsample(&image);
            }
        }
        assert_eq!(
            offset,
            dds.data.len(),
            "encoded mip chain does not fill the DDS data"
        );

        Ok(ImageAsset(dds))
    }
}

#[derive(Clone, Copy)]
enum Encoder {
    R8,
    Rg8,
    Rgba8 { srgb: bool, alpha: bool },
    Rgba16F { alpha: bool },
    Bc4,
    Bc5,
    Bc6h,
    Bc7 { srgb: bool, alpha: bool },
}

impl Encoder {
    fn new(image: &DynamicImage, purpose: ImageAssetPurpose, compress: bool) -> Self {
        let color = image.color();
        let hdr = matches!(color, ColorType::Rgb32F | ColorType::Rgba32F);
        let alpha = color.has_alpha();
        let gray = !color.has_color();

        match purpose {
            ImageAssetPurpose::Texture => {
                if hdr {
                    if compress && !alpha {
                        Self::Bc6h
                    } else {
                        Self::Rgba16F { alpha }
                    }
                } else if compress {
                    Self::Bc7 { srgb: true, alpha }
                } else {
                    Self::Rgba8 { srgb: true, alpha }
                }
            }
            ImageAssetPurpose::NonColor => {
                if hdr {
                    if compress && !alpha {
                        Self::Bc6h
                    } else {
                        Self::Rgba16F { alpha }
                    }
                } else if gray && !alpha {
                    if compress { Self::Bc4 } else { Self::R8 }
                } else if compress {
                    Self::Bc7 { srgb: false, alpha }
                } else {
                    Self::Rgba8 { srgb: false, alpha }
                }
            }
            ImageAssetPurpose::Normal => {
                if gray {
                    if compress { Self::Bc4 } else { Self::R8 }
                } else if compress {
                    Self::Bc5
                } else {
                    Self::Rg8
                }
            }
        }
    }

    fn format(self) -> DxgiFormat {
        match self {
            Self::R8 => DxgiFormat::R8_UNorm,
            Self::Rg8 => DxgiFormat::R8G8_UNorm,
            Self::Rgba8 { srgb: true, .. } => DxgiFormat::R8G8B8A8_UNorm_sRGB,
            Self::Rgba8 { srgb: false, .. } => DxgiFormat::R8G8B8A8_UNorm,
            Self::Rgba16F { .. } => DxgiFormat::R16G16B16A16_Float,
            Self::Bc4 => DxgiFormat::BC4_UNorm,
            Self::Bc5 => DxgiFormat::BC5_UNorm,
            Self::Bc6h => DxgiFormat::BC6H_UF16,
            Self::Bc7 { srgb: true, .. } => DxgiFormat::BC7_UNorm_sRGB,
            Self::Bc7 { srgb: false, .. } => DxgiFormat::BC7_UNorm,
        }
    }

    fn alpha_mode(self) -> AlphaMode {
        match self {
            Self::Rgba8 { alpha: true, .. }
            | Self::Rgba16F { alpha: true }
            | Self::Bc7 { alpha: true, .. } => AlphaMode::Straight,
            _ => AlphaMode::Opaque,
        }
    }

    fn encode(self, image: &DynamicImage) -> Vec<u8> {
        match self {
            Self::R8 => image.to_luma8().into_raw(),
            Self::Rg8 => first_channels(image, 2),
            Self::Rgba8 { .. } => image.to_rgba8().into_raw(),
            Self::Rgba16F { .. } => encode_rgba16f(image),
            Self::Bc4 => compress_bc4(image),
            Self::Bc5 => compress_bc5(image),
            Self::Bc6h => compress_bc6h(image),
            Self::Bc7 { alpha, .. } => compress_bc7(image, alpha),
        }
    }
}

fn first_channels(image: &DynamicImage, channels: usize) -> Vec<u8> {
    let rgba = image.to_rgba8();
    let mut data = Vec::with_capacity((rgba.width() * rgba.height()) as usize * channels);
    for pixel in rgba.pixels() {
        data.extend_from_slice(&pixel.0[..channels]);
    }
    data
}

fn encode_rgba16f(image: &DynamicImage) -> Vec<u8> {
    let rgba = image.to_rgba32f();
    let mut data = Vec::with_capacity((rgba.width() * rgba.height()) as usize * 8);
    for pixel in rgba.pixels() {
        for channel in pixel.0 {
            data.extend_from_slice(&f16::from_f32(channel).to_le_bytes());
        }
    }
    data
}

fn compress_bc4(image: &DynamicImage) -> Vec<u8> {
    let luma = image.to_luma8();
    let (width, height) = luma.dimensions();
    let (data, width, height) = pad_to_blocks(luma.into_raw(), width, height, 1);
    intel_tex_2::bc4::compress_blocks(&intel_tex_2::RSurface {
        data: &data,
        width,
        height,
        stride: width,
    })
}

fn compress_bc5(image: &DynamicImage) -> Vec<u8> {
    let data = first_channels(image, 2);
    let (width, height) = image.dimensions();
    let (data, width, height) = pad_to_blocks(data, width, height, 2);
    intel_tex_2::bc5::compress_blocks(&intel_tex_2::RgSurface {
        data: &data,
        width,
        height,
        stride: width * 2,
    })
}

fn compress_bc6h(image: &DynamicImage) -> Vec<u8> {
    let data = encode_rgba16f(image);
    let (width, height) = image.dimensions();
    let (data, width, height) = pad_to_blocks(data, width, height, 8);
    intel_tex_2::bc6h::compress_blocks(
        &intel_tex_2::bc6h::fast_settings(),
        &intel_tex_2::RgbaSurface {
            data: &data,
            width,
            height,
            stride: width * 8,
        },
    )
}

fn compress_bc7(image: &DynamicImage, alpha: bool) -> Vec<u8> {
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let (data, width, height) = pad_to_blocks(rgba.into_raw(), width, height, 4);
    let settings = if alpha {
        intel_tex_2::bc7::alpha_fast_settings()
    } else {
        intel_tex_2::bc7::opaque_fast_settings()
    };
    intel_tex_2::bc7::compress_blocks(
        &settings,
        &intel_tex_2::RgbaSurface {
            data: &data,
            width,
            height,
            stride: width * 4,
        },
    )
}

fn pad_to_blocks<T: Copy + Default>(
    pixels: Vec<T>,
    width: u32,
    height: u32,
    channels: usize,
) -> (Vec<T>, u32, u32) {
    let padded_width = width.div_ceil(4) * 4;
    let padded_height = height.div_ceil(4) * 4;
    if padded_width == width && padded_height == height {
        return (pixels, width, height);
    }

    let mut padded = vec![T::default(); (padded_width * padded_height) as usize * channels];
    for y in 0..padded_height {
        let source_y = y.min(height - 1);
        for x in 0..padded_width {
            let source_x = x.min(width - 1);
            let source = ((source_y * width + source_x) as usize) * channels;
            let target = ((y * padded_width + x) as usize) * channels;
            padded[target..target + channels].copy_from_slice(&pixels[source..source + channels]);
        }
    }
    (padded, padded_width, padded_height)
}

fn downsample(image: &DynamicImage) -> DynamicImage {
    let (width, height) = image.dimensions();
    image.resize_exact(
        (width / 2).max(1),
        (height / 2).max(1),
        FilterType::Triangle,
    )
}

fn mip_count(width: u32, height: u32) -> u32 {
    u32::BITS - width.max(height).leading_zeros()
}
