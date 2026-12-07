use assets::ImageAssetPath;
use image::DynamicImage;
use vfs::Vfs;

use crate::{AssetImportError, content::gltf::embedded_image};

/// The source pixels of one image.
#[derive(Debug)]
pub struct ImageContent {
    image: DynamicImage,
}

impl ImageContent {
    /// Wraps decoded pixels as image content.
    #[must_use]
    pub fn new(image: DynamicImage) -> Self {
        Self { image }
    }

    /// Returns the decoded pixels.
    #[must_use]
    pub fn image(&self) -> &DynamicImage {
        &self.image
    }

    /// Consumes the content and returns the decoded pixels.
    #[must_use]
    pub fn into_image(self) -> DynamicImage {
        self.image
    }
}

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
    pub async fn import(&self, source: &ImageAssetPath) -> Result<ImageContent, AssetImportError> {
        let bytes = match source {
            ImageAssetPath::File(path) => self.vfs.load(path).await?.to_vec(),
            ImageAssetPath::Embedded { source, image } => {
                embedded_image(self.vfs, source, image).await?
            }
        };
        Ok(ImageContent::new(image::load_from_memory(&bytes)?))
    }
}
