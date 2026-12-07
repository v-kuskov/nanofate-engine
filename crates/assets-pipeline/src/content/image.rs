use assets::ImageAssetPath;
use image::DynamicImage;
use vfs::Vfs;

use crate::{AssetImportError, content::gltf::embedded_image};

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

    /// Loads the image that `source` names.
    pub async fn import(&self, source: &ImageAssetPath) -> Result<DynamicImage, AssetImportError> {
        let bytes = match source {
            ImageAssetPath::File(path) => self.vfs.load(path).await?.to_vec(),
            ImageAssetPath::Embedded { source, image } => {
                embedded_image(self.vfs, source, image).await?
            }
        };
        Ok(image::load_from_memory(&bytes)?)
    }
}
