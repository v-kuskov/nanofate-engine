use image::DynamicImage;
use vfs::{Vfs, VfsPath};

use crate::{AssetImportError, content::rule::ImportRule};

use super::{Content, ContentImporter, gltf::embedded_image};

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

impl Content for DynamicImage {}

impl ContentImporter<DynamicImage> for ImageImporter<'_> {
    fn import(&self, source: &VfsPath) -> Result<DynamicImage, AssetImportError> {
        let bytes = self.vfs.load_sync(source)?;
        decode(&bytes)
    }
}

impl ContentImporter<DynamicImage> for EmbeddedImageImporter<'_> {
    fn import(&self, source: &VfsPath) -> Result<DynamicImage, AssetImportError> {
        let bytes = embedded_image(self.vfs, source, &self.name)?;
        decode(&bytes)
    }
}

fn decode(bytes: &[u8]) -> Result<DynamicImage, AssetImportError> {
    match image::load_from_memory(bytes) {
        Ok(image) => Ok(image),
        Err(error) => {
            let reason = ImportRule::Decode(error);
            log::error!("{reason}");
            Err(AssetImportError::Unreadable)
        }
    }
}
