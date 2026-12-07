//! Reads a glTF source into the neutral geometry scene.

mod forest;
mod images;
mod materials;
mod primitives;
mod transform;

use gltf::{Gltf, buffer};
use vfs::{Vfs, VfsPath};

use crate::{
    ImportError,
    content::{Content, Geometry, uri::relative_path},
};

use self::{
    forest::read_scene, images::read_images, materials::read_materials, primitives::read_geometry,
};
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
    /// names a buffer or an accessor the file does not carry, holds a primitive
    /// that is not a triangle list, or carries image bytes it cannot read.
    pub async fn import(&self, source: &VfsPath) -> Result<Content, ImportError> {
        let bytes = self.vfs.load(source).await?;
        let gltf = Gltf::from_slice(&bytes)?;
        let scene = gltf.default_scene().ok_or(ImportError::NoScene)?;
        let stem = file_stem(source);
        let buffers = read_buffers(self.vfs, source, &gltf).await?;
        let geometries = read_geometries(&gltf, &buffers)?;
        let materials = read_materials(&gltf, stem)?;
        let images = read_images(&gltf, source, &buffers)?;
        let (roots, nodes) = read_scene(&scene, stem)?;
        Ok(Content {
            source: source.clone(),
            roots,
            nodes,
            geometries,
            materials,
            images,
        })
    }
}

fn read_geometries(gltf: &Gltf, buffers: &[Vec<u8>]) -> Result<Vec<Geometry>, ImportError> {
    gltf.meshes()
        .map(|mesh| read_geometry(&mesh, buffers))
        .collect()
}

async fn read_buffers(
    vfs: &Vfs,
    source: &VfsPath,
    gltf: &Gltf,
) -> Result<Vec<Vec<u8>>, ImportError> {
    let mut buffers = Vec::with_capacity(gltf.buffers().len());
    for buffer in gltf.buffers() {
        let index = buffer.index();
        let data = match buffer.source() {
            buffer::Source::Bin => gltf
                .blob
                .clone()
                .ok_or(ImportError::BufferMissingData { buffer: index })?,
            buffer::Source::Uri(uri) => read_buffer(vfs, source, uri, index).await?,
        };
        if data.len() < buffer.length() {
            return Err(ImportError::BufferTooShort {
                buffer: index,
                length: data.len(),
                declared: buffer.length(),
            });
        }
        buffers.push(data);
    }
    Ok(buffers)
}

async fn read_buffer(
    vfs: &Vfs,
    base: &VfsPath,
    uri: &str,
    index: usize,
) -> Result<Vec<u8>, ImportError> {
    let missing = || ImportError::BufferMissingData { buffer: index };
    if let Some(payload) = uri.strip_prefix("data:") {
        let (metadata, data) = payload.split_once(',').ok_or_else(missing)?;
        if !metadata.ends_with(";base64") {
            return Err(missing());
        }
        return base64::decode(data).map_err(|_| missing());
    }
    let path = relative_path(base, uri).map_err(|_| missing())?;
    vfs.load(&path).await.map(Vec::from).map_err(|_| missing())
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
