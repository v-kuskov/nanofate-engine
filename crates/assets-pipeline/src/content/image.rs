use image::DynamicImage;
use vfs::{Vfs, VfsPath};

use crate::AssetImportError;

use super::{Content, ContentImporter, gltf::embedded_image};

/// The decoded pixels of one image, before a texel format is chosen.
#[derive(Debug, Clone)]
pub struct ImageContent(DynamicImage);

impl ImageContent {
    /// Decodes the image that `bytes` hold.
    ///
    /// Returns `None` when the bytes are not an image that decodes. That is the
    /// only way a decode fails, so each caller names the failure in its own
    /// error type.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        match image::load_from_memory(bytes) {
            Ok(image) => Some(Self(image)),
            Err(error) => {
                log::error!("image bytes do not decode: {error}");
                None
            }
        }
    }

    /// Returns the pixels of this image.
    #[must_use]
    pub fn image(&self) -> &DynamicImage {
        &self.0
    }
}

impl From<DynamicImage> for ImageContent {
    fn from(image: DynamicImage) -> Self {
        Self(image)
    }
}

impl Content for ImageContent {}

/// Loads image content from a direct image file through a [`Vfs`].
pub struct ImageImporter<'vfs> {
    vfs: &'vfs Vfs,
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
pub struct EmbeddedImageImporter<'vfs> {
    vfs: &'vfs Vfs,
    name: String,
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
    fn import(&self, source: &VfsPath) -> Result<ImageContent, AssetImportError> {
        let bytes = self.vfs.load(source)?;
        ImageContent::decode(&bytes).ok_or(AssetImportError::Unreadable)
    }
}

impl ContentImporter<ImageContent> for EmbeddedImageImporter<'_> {
    fn import(&self, source: &VfsPath) -> Result<ImageContent, AssetImportError> {
        let bytes = embedded_image(self.vfs, source, &self.name)?;
        ImageContent::decode(&bytes).ok_or(AssetImportError::Unreadable)
    }
}
