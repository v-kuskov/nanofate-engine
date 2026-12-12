// SPDX-License-Identifier: GPL-3.0-or-later

mod images;
mod materials;
mod primitives;
mod scene;
mod transform;

use std::fmt;

use gltf::{Gltf, UriResolver, buffer};
use vfs::{Vfs, VfsPath};

use crate::{
    AssetImportError,
    content::{
        ContentImporter, Geometry, GeometryContent, GeometryContentParts, Index, Reads,
        names::file_stem, resources::Resources,
    },
};

pub(crate) use self::images::embedded_image;
use self::{
    images::read_images, materials::read_materials, primitives::read_geometry, scene::read_scene,
};
/// Reads geometry content from a glTF source through a [`Vfs`].
pub struct GeometryImporter<'vfs> {
    vfs: &'vfs Vfs,
}

impl<'vfs> fmt::Debug for GeometryImporter<'vfs> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GeometryImporter")
            .finish_non_exhaustive()
    }
}

impl<'vfs> GeometryImporter<'vfs> {
    /// Creates a reader that loads through `vfs`.
    #[must_use]
    pub fn new(vfs: &'vfs Vfs) -> Self {
        Self { vfs }
    }
}

impl<'vfs> ContentImporter<GeometryContent> for GeometryImporter<'vfs> {
    /// Reads the default scene of `source` into one content value.
    ///
    /// # Errors
    ///
    /// Returns an [`AssetImportError`] when the file cannot be read, has no
    /// scene, names a buffer or an accessor the file does not carry, holds a
    /// primitive that is not a triangle list, carries a node named
    /// [`crate::content::ROOT_NAME`], or carries image bytes it cannot read.
    fn import_recording(
        &self,
        source: &VfsPath,
        reads: &Reads,
    ) -> Result<GeometryContent, AssetImportError> {
        let bytes = self.vfs.load(source)?;
        reads.record(source);
        let gltf = match Gltf::from_slice(&bytes) {
            Ok(gltf) => gltf,
            Err(error) => {
                log::error!("glb does not parse: {error}");
                return Err(AssetImportError::Unreadable);
            }
        };
        let Some(scene) = gltf.default_scene() else {
            log::error!("glb has no scene");
            return Err(AssetImportError::MissingData);
        };
        let stem = file_stem(source);
        let resources = Resources::new(self.vfs, source.clone(), reads);
        let buffers = read_buffers(&gltf, &resources)?;
        let geometries = read_geometries(&gltf, &buffers)?;
        let materials = read_materials(&gltf, stem)?;
        let images = read_images(&gltf, source, &buffers)?;
        let nodes = read_scene(&scene, stem)?;
        GeometryContent::assemble(
            source.clone(),
            GeometryContentParts {
                nodes,
                geometries,
                materials,
                images,
            },
        )
    }
}

fn read_geometries(gltf: &Gltf, buffers: &[Vec<u8>]) -> Result<Vec<Geometry>, AssetImportError> {
    gltf.meshes()
        .map(|mesh| read_geometry(&mesh, buffers))
        .collect()
}

fn read_buffers(gltf: &Gltf, resources: &Resources<'_>) -> Result<Vec<Vec<u8>>, AssetImportError> {
    gltf.buffers()
        .map(|buffer| read_buffer(gltf, resources, &buffer))
        .collect()
}

fn read_buffer(
    gltf: &Gltf,
    resources: &Resources<'_>,
    buffer: &buffer::Buffer<'_>,
) -> Result<Vec<u8>, AssetImportError> {
    let index = buffer.index();
    let data = match buffer.source() {
        buffer::Source::Bin => match gltf.blob.clone() {
            Some(data) => data,
            None => {
                log::error!("buffer {index} has no data");
                return Err(AssetImportError::MissingData);
            }
        },
        buffer::Source::Uri(uri) => match resources.resolve("", uri) {
            Ok(data) => data,
            Err(_) => {
                log::error!("buffer {index} has no data");
                return Err(AssetImportError::MissingData);
            }
        },
    };
    if data.len() < buffer.length() {
        log::error!(
            "buffer {index} has {} bytes and declares {}",
            data.len(),
            buffer.length()
        );
        return Err(AssetImportError::OutOfBounds);
    }
    Ok(data)
}

pub(super) fn content_index<T>(value: usize) -> Result<Index<T>, AssetImportError> {
    match u32::try_from(value) {
        Ok(position) => Ok(Index::new(position)),
        Err(_) => {
            log::error!("content has more than u32::MAX items");
            Err(AssetImportError::Overflow)
        }
    }
}
