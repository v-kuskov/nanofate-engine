// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use image::{DynamicImage, GenericImageView};
use vfs::{Vfs, VfsPath};

use crate::AssetImportError;

use super::{Content, ContentImporter, Reads, gltf::embedded_image};

/// The decoded pixels of one image, or of several images of one size and one
/// color type as array layers, before a texel format is chosen.
#[derive(Debug, Clone)]
pub struct ImageContent(Vec<DynamicImage>);

impl ImageContent {
    /// Decodes the image that `bytes` hold into one layer.
    ///
    /// Returns `None` when the bytes are not an image that decodes. That is the
    /// only way a decode fails, so each caller names the failure in its own
    /// error type.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        match image::load_from_memory(bytes) {
            Ok(image) => Some(Self::from(image)),
            Err(error) => {
                log::error!("image bytes do not decode: {error}");
                None
            }
        }
    }

    /// Creates content from its array layers.
    ///
    /// # Panics
    ///
    /// When `layers` is empty, or when a layer differs in size or color type
    /// from the first.
    #[must_use]
    pub fn with_layers(layers: Vec<DynamicImage>) -> Self {
        let first = layers
            .first()
            .expect("image content needs at least one layer");
        let (first_width, first_height) = first.dimensions();
        let first_color = first.color();
        for layer in &layers[1..] {
            let (width, height) = layer.dimensions();
            let color = layer.color();
            assert_eq!(
                (width, height),
                (first_width, first_height),
                "image layer size {width}x{height} differs from the first layer size {first_width}x{first_height}"
            );
            assert_eq!(
                color, first_color,
                "image layer color type {color:?} differs from the first layer color type {first_color:?}"
            );
        }
        Self(layers)
    }

    /// Returns the array layers of this content.
    #[must_use]
    pub fn layers(&self) -> &[DynamicImage] {
        &self.0
    }

    /// Returns the number of array layers of this content.
    #[must_use]
    pub fn layer_count(&self) -> u32 {
        u32::try_from(self.0.len()).expect("an image has at most u32::MAX layers")
    }

    /// Returns the pixels of the first layer: the whole image when the content
    /// holds one layer.
    #[must_use]
    pub fn image(&self) -> &DynamicImage {
        &self.0[0]
    }
}

/// Converts the pixels of an image that did not come from bytes.
///
/// [`ImageContent::decode`] reads the bytes of a source, so it cannot produce a
/// format that no encoder round-trips: an encoder that stores `Rgb32F` pixels as
/// eight-bit channels loses the precision that makes the format worth holding. A
/// caller that holds pixels of such a format converts them with this impl.
impl From<DynamicImage> for ImageContent {
    fn from(image: DynamicImage) -> Self {
        Self(vec![image])
    }
}

impl Content for ImageContent {}

/// Loads image content from a direct image file through a [`Vfs`].
pub struct ImageImporter<'vfs> {
    vfs: &'vfs Vfs,
}

impl<'vfs> fmt::Debug for ImageImporter<'vfs> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ImageImporter")
            .finish_non_exhaustive()
    }
}

impl<'vfs> ImageImporter<'vfs> {
    /// Creates an importer that reads through `vfs`.
    #[must_use]
    pub fn new(vfs: &'vfs Vfs) -> Self {
        Self { vfs }
    }
}

/// Loads image content from one image inside a glTF file through a [`Vfs`].
///
/// The importer holds the image name, so the source it imports is the glTF file
/// that carries the image.
///
/// This is a tooling importer: the cook never builds it, because a Root
/// Declaration names files and an image inside a file is not a file. An image
/// that lies inside a glTF therefore becomes a Member that no Root Declaration
/// names.
pub struct EmbeddedImageImporter<'vfs> {
    vfs: &'vfs Vfs,
    name: String,
}

impl<'vfs> fmt::Debug for EmbeddedImageImporter<'vfs> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EmbeddedImageImporter")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl<'vfs> EmbeddedImageImporter<'vfs> {
    /// Creates an importer that reads the image named `name` through `vfs`.
    #[must_use]
    pub fn new(vfs: &'vfs Vfs, name: impl Into<String>) -> Self {
        Self {
            vfs,
            name: name.into(),
        }
    }
}

impl ContentImporter<ImageContent> for ImageImporter<'_> {
    fn import(&self, source: &VfsPath, reads: &Reads) -> Result<ImageContent, AssetImportError> {
        let bytes = self.vfs.load(source)?;
        reads.record(source);
        ImageContent::decode(&bytes).ok_or(AssetImportError::Unreadable)
    }
}

impl ContentImporter<ImageContent> for EmbeddedImageImporter<'_> {
    fn import(&self, source: &VfsPath, reads: &Reads) -> Result<ImageContent, AssetImportError> {
        let bytes = embedded_image(self.vfs, source, &self.name, reads)?;
        ImageContent::decode(&bytes).ok_or(AssetImportError::Unreadable)
    }
}
