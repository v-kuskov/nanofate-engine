//! Reads a glTF source into the neutral geometry scene.

mod forest;
mod transform;

use gltf::Gltf;
use vfs::{Vfs, VfsPath};

use crate::{ImportError, content::Content};

use self::forest::read_scene;
/// Reads geometry content from a glTF source through a [`Vfs`].
pub struct GeometryImporter<'vfs> {
    vfs: &'vfs Vfs,
}

impl<'vfs> GeometryImporter<'vfs> {
    /// Creates a reader that loads through `vfs`.
    #[must_use]
    pub fn new(vfs: &'vfs Vfs) -> Self {
        Self { vfs }
    }

    /// Reads the default scene of `source` into one content value.
    ///
    /// # Errors
    ///
    /// Returns an [`ImportError`] when the file cannot be read, has no scene,
    /// names a buffer or an accessor the file does not carry, or holds a
    /// primitive that is not a triangle list.
    pub async fn import(&self, source: &VfsPath) -> Result<Content, ImportError> {
        let bytes = self.vfs.load(source).await?;
        let gltf = Gltf::from_slice(&bytes)?;
        let scene = gltf.default_scene().ok_or(ImportError::NoScene)?;
        let (roots, nodes) = read_scene(&scene, file_stem(source))?;
        Ok(Content {
            source: source.clone(),
            roots,
            nodes,
            geometries: Vec::new(),
            materials: Vec::new(),
            images: Vec::new(),
        })
    }
}

pub(super) fn content_index(value: usize) -> Result<u32, ImportError> {
    u32::try_from(value).map_err(|_| ImportError::IndexOverflow)
}

pub(super) fn file_stem(source: &VfsPath) -> &str {
    let name = source
        .rsplit_once('/')
        .map_or(source.as_str(), |(_, name)| name);
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}
