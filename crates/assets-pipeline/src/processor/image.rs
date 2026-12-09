use assets::{ImageAsset, ImageAssetFormat, ImageAssetPurpose};
use half::f16;
use image::{ColorType, DynamicImage, GenericImageView, imageops::FilterType};

use crate::{AssetProcessingError, content::ImageContent, dependency::DependencyContext};

use super::ContentProcessor;
use super::settings::{
    FieldDefault, FieldDescriptor, FieldKind, SettingValue, SettingsError, names_of,
};

/// The names that a Content Config selects one [`ImageAssetPurpose`] by, with
/// the purpose that each name selects.
const PURPOSES: [(&str, ImageAssetPurpose); 3] = [
    (
        ImageAssetPurpose::Texture.name(),
        ImageAssetPurpose::Texture,
    ),
    (
        ImageAssetPurpose::NonColor.name(),
        ImageAssetPurpose::NonColor,
    ),
    (ImageAssetPurpose::Normal.name(), ImageAssetPurpose::Normal),
];

/// The names of [`PURPOSES`], in their order.
const PURPOSE_NAMES: [&str; 3] = names_of(&PURPOSES);

/// The Processor Settings of the image processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSettings {
    /// The Image Asset Purpose that the processor chooses the texel format by.
    pub purpose: ImageAssetPurpose,
    /// Whether the processor builds the Mip Levels.
    pub mips: bool,
    /// Whether the processor block-compresses the Texel Data.
    pub compression: bool,
}

impl ImageSettings {
    /// The name that a Content Config selects the image processor by.
    pub const NAME: &'static str = "image";

    /// One descriptor per field, in the order that an editor draws them.
    pub const FIELDS: &'static [FieldDescriptor] = &[
        FieldDescriptor::new(
            "purpose",
            FieldKind::Choice(&PURPOSE_NAMES),
            Some(FieldDefault::Choice("texture")),
        ),
        FieldDescriptor::new("mips", FieldKind::Bool, Some(FieldDefault::Bool(false))),
        FieldDescriptor::new(
            "compression",
            FieldKind::Bool,
            Some(FieldDefault::Bool(false)),
        ),
    ];

    /// Applies one key of the Processor Settings.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::UnknownField`] when the settings hold no field
    /// of `key`, [`SettingsError::WrongKind`] when `value` is of another kind
    /// than the field holds, and [`SettingsError::UnknownChoice`] when a name is
    /// not one of the closed set of the field.
    pub fn apply(&mut self, key: &str, value: SettingValue) -> Result<(), SettingsError> {
        let field = FieldDescriptor::of(Self::FIELDS, key)?;
        match key {
            "purpose" => self.purpose = field.choice(value, &PURPOSES)?,
            "mips" => self.mips = field.bool(value)?,
            "compression" => self.compression = field.bool(value)?,
            _ => return Err(SettingsError::unknown(key)),
        }
        Ok(())
    }

    /// Returns the canonical text of these settings.
    ///
    /// The Asset Cooker deduplicates a request for a Subasset on this text, so
    /// two requests with equal settings share one Subasset and two requests with
    /// different settings do not.
    #[must_use]
    pub fn canonical(&self) -> String {
        format!(
            "purpose={};mips={};compression={}",
            self.purpose.name(),
            self.mips,
            self.compression
        )
    }
}

impl Default for ImageSettings {
    /// Creates the default settings: a texture with no Mip Levels and no
    /// compression.
    fn default() -> Self {
        Self {
            purpose: ImageAssetPurpose::Texture,
            mips: false,
            compression: false,
        }
    }
}

/// Turns image content into an Image Asset.
///
/// The processor chooses the texel format from the purpose and from the source
/// channels. Compression uses BC7 for color and linear data, BC5 for normals,
/// BC4 for single-channel data, and BC6H for HDR color. When a format cannot
/// carry the source, the processor stores uncompressed texels instead and warns.
/// A tangent-space normal map holds two eight-bit channels, so the processor
/// clamps a 32-bit float source to eight bits and warns.
#[derive(Debug)]
pub struct ImageProcessor {
    settings: ImageSettings,
}

impl ImageProcessor {
    /// Creates a processor that packs Image Content with `settings`.
    #[must_use]
    pub fn new(settings: ImageSettings) -> Self {
        Self { settings }
    }
}

impl ContentProcessor<ImageContent, ImageAsset> for ImageProcessor {
    /// Processes `content` into an Image Asset.
    fn process(
        &self,
        content: ImageContent,
        _dependencies: &mut DependencyContext,
    ) -> Result<ImageAsset, AssetProcessingError> {
        let image = content.image();
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            log::error!("image has a zero extent");
            return Err(AssetProcessingError::Empty);
        }

        let encoder = Encoder::new(image, self.settings.purpose, self.settings.compression);
        let mip_count = if self.settings.mips {
            ImageAsset::full_mip_count(width, height)
        } else {
            1
        };
        let mut texel_data = Vec::new();
        texel_data.extend_from_slice(&encoder.encode(image));
        if mip_count > 1 {
            let mut level = downsample(image);
            for mip in 1..mip_count {
                texel_data.extend_from_slice(&encoder.encode(&level));
                if mip + 1 < mip_count {
                    level = downsample(&level);
                }
            }
        }

        Ok(ImageAsset::new(
            encoder.format(),
            mip_count,
            width,
            height,
            texel_data,
        ))
    }
}

#[derive(Clone, Copy)]
enum Encoder {
    R8,
    Rg8,
    Rgba8 { srgb: bool },
    Rgba16F,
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
                    Self::hdr(color, compress, alpha)
                } else if compress {
                    Self::Bc7 { srgb: true, alpha }
                } else {
                    Self::Rgba8 { srgb: true }
                }
            }
            ImageAssetPurpose::NonColor => {
                if hdr {
                    Self::hdr(color, compress, alpha)
                } else if gray && !alpha {
                    if compress { Self::Bc4 } else { Self::R8 }
                } else if compress {
                    Self::Bc7 { srgb: false, alpha }
                } else {
                    Self::Rgba8 { srgb: false }
                }
            }
            ImageAssetPurpose::Normal => {
                if hdr {
                    log::warn!("a {purpose:?} map clamps the {color:?} source to eight bits");
                }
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

    fn hdr(color: ColorType, compress: bool, alpha: bool) -> Self {
        if compress && !alpha {
            return Self::Bc6h;
        }
        if compress {
            log::warn!("BC6H cannot carry alpha, so the {color:?} source stays uncompressed");
        }
        Self::Rgba16F
    }

    fn format(self) -> ImageAssetFormat {
        match self {
            Self::R8 => ImageAssetFormat::Gray8Unorm,
            Self::Rg8 => ImageAssetFormat::GrayAlpha8Unorm,
            Self::Rgba8 { srgb: true } => ImageAssetFormat::Rgba8UnormSrgb,
            Self::Rgba8 { srgb: false } => ImageAssetFormat::Rgba8Unorm,
            Self::Rgba16F => ImageAssetFormat::Rgba16Sfloat,
            Self::Bc4 => ImageAssetFormat::Bc4GrayUnorm,
            Self::Bc5 => ImageAssetFormat::Bc5GrayAlphaUnorm,
            Self::Bc6h => ImageAssetFormat::Bc6hRgbUfloat,
            Self::Bc7 { srgb: true, .. } => ImageAssetFormat::Bc7RgbaUnormSrgb,
            Self::Bc7 { srgb: false, .. } => ImageAssetFormat::Bc7RgbaUnorm,
        }
    }

    fn encode(self, image: &DynamicImage) -> Vec<u8> {
        match self {
            Self::R8 => image.to_luma8().into_raw(),
            Self::Rg8 => first_channels(image, 2),
            Self::Rgba8 { .. } => image.to_rgba8().into_raw(),
            Self::Rgba16F => encode_rgba16f(image),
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
