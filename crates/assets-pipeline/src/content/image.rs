use std::borrow::Cow;

use assets::{GlbImageSelector, ImageAssetPath};
use gltf::{Gltf, buffer, image::Source};
use image::DynamicImage;
use vfs::{Vfs, VfsPath};

use crate::{AssetImportError, content::uri::load_uri};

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
            ImageAssetPath::Glb { glb, image } => self.load_glb_image(glb, image).await?,
        };
        Ok(ImageContent::new(image::load_from_memory(&bytes)?))
    }

    async fn load_glb_image(
        &self,
        glb_path: &VfsPath,
        selector: &GlbImageSelector,
    ) -> Result<Vec<u8>, AssetImportError> {
        let data = self.vfs.load(glb_path).await?;
        let gltf = Gltf::from_slice(&data)?;
        let image = select_image(&gltf, selector)?;
        let name = image
            .name()
            .map_or_else(|| format!("at index {}", image.index()), str::to_owned);
        match image.source() {
            Source::View { view, .. } => {
                let buffer = match view.buffer().source() {
                    buffer::Source::Bin => Cow::Borrowed(
                        gltf.blob
                            .as_deref()
                            .ok_or_else(|| AssetImportError::ImageDataMissing(name.clone()))?,
                    ),
                    buffer::Source::Uri(uri) => {
                        Cow::Owned(load_uri(self.vfs, glb_path, uri).await?)
                    }
                };
                let start = view.offset();
                let end = start
                    .checked_add(view.length())
                    .ok_or(AssetImportError::DataOutOfBounds)?;
                buffer
                    .get(start..end)
                    .map(<[u8]>::to_vec)
                    .ok_or(AssetImportError::DataOutOfBounds)
            }
            Source::Uri { uri, .. } => load_uri(self.vfs, glb_path, uri).await,
        }
    }
}

fn select_image<'a>(
    gltf: &'a Gltf,
    selector: &GlbImageSelector,
) -> Result<gltf::Image<'a>, AssetImportError> {
    match selector {
        GlbImageSelector::Index(index) => gltf
            .images()
            .nth(*index)
            .ok_or_else(|| AssetImportError::ImageNotFound(format!("at index {index}"))),
        GlbImageSelector::Name(name) => gltf
            .images()
            .find(|image| image.name() == Some(name.as_str()))
            .ok_or_else(|| AssetImportError::ImageNotFound(name.clone())),
    }
}
