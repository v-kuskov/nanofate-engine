use assets::ImageAssetPath;
use image::DynamicImage;
use vfs::Vfs;

use crate::{AssetImportError, content::rule::ImportRule};

use super::{Content, ContentImporter, gltf::embedded_image};

/// Loads image content through a [`Vfs`].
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

impl Content for DynamicImage {}

impl<'vfs> ContentImporter<DynamicImage> for ImageImporter<'vfs> {
    type Id = ImageAssetPath;
    type Error = AssetImportError;

    /// Loads the image that `source` names.
    fn import(&self, source: &ImageAssetPath) -> Result<DynamicImage, AssetImportError> {
        let bytes = match source {
            ImageAssetPath::File(path) => self.vfs.load_sync(path)?.to_vec(),
            ImageAssetPath::Embedded { source, image } => embedded_image(self.vfs, source, image)?,
        };
        match image::load_from_memory(&bytes) {
            Ok(image) => Ok(image),
            Err(error) => {
                let reason = ImportRule::Decode(error);
                log::error!("{reason}");
                Err(AssetImportError::Unreadable)
            }
        }
    }
}
