mod forest;
mod images;
mod materials;
mod primitives;
mod transform;

use gltf::{Gltf, UriResolver, buffer};
use vfs::{Vfs, VfsPath};

use crate::{
    ImportError,
    content::{
        ContentImporter, Geometry, GeometryContent, GeometryContentParts, Index, names::file_stem,
        resources::Resources,
    },
};

pub(crate) use self::images::embedded_image;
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
}

impl<'vfs> ContentImporter<GeometryContent> for GeometryImporter<'vfs> {
    type Id = VfsPath;
    type Error = ImportError;

    /// Reads the default scene of `source` into one content value.
    ///
    /// # Errors
    ///
    /// Returns an [`ImportError`] when the file cannot be read, has no scene,
    /// names a buffer or an accessor the file does not carry, holds a primitive
    /// that is not a triangle list, or carries image bytes it cannot read.
    fn import(&self, source: &VfsPath) -> Result<GeometryContent, ImportError> {
        let bytes = self.vfs.load_sync(source)?;
        let gltf = Gltf::from_slice(&bytes)?;
        let scene = gltf.default_scene().ok_or(ImportError::NoScene)?;
        let stem = file_stem(source);
        let resources = Resources::new(self.vfs, source.clone());
        let buffers = read_buffers(&gltf, &resources)?;
        let geometries = read_geometries(&gltf, &buffers)?;
        let materials = read_materials(&gltf, stem)?;
        let images = read_images(&gltf, source, &buffers)?;
        let (roots, nodes) = read_scene(&scene, stem)?;
        GeometryContent::assemble(
            source.clone(),
            GeometryContentParts {
                roots,
                nodes,
                geometries,
                materials,
                images,
            },
        )
        .map_err(ImportError::GeometryContent)
    }
}

fn read_geometries(gltf: &Gltf, buffers: &[Vec<u8>]) -> Result<Vec<Geometry>, ImportError> {
    gltf.meshes()
        .map(|mesh| read_geometry(&mesh, buffers))
        .collect()
}

fn read_buffers(gltf: &Gltf, resources: &Resources<'_>) -> Result<Vec<Vec<u8>>, ImportError> {
    gltf.buffers()
        .map(|buffer| read_buffer(gltf, resources, &buffer))
        .collect()
}

fn read_buffer(
    gltf: &Gltf,
    resources: &Resources<'_>,
    buffer: &buffer::Buffer<'_>,
) -> Result<Vec<u8>, ImportError> {
    let index = buffer.index();
    let data = match buffer.source() {
        buffer::Source::Bin => gltf
            .blob
            .clone()
            .ok_or(ImportError::BufferMissingData { buffer: index })?,
        buffer::Source::Uri(uri) => resources
            .resolve("", uri)
            .map_err(|_| ImportError::BufferMissingData { buffer: index })?,
    };
    if data.len() < buffer.length() {
        return Err(ImportError::BufferTooShort {
            buffer: index,
            length: data.len(),
            declared: buffer.length(),
        });
    }
    Ok(data)
}

pub(super) fn content_index<T>(value: usize) -> Result<Index<T>, ImportError> {
    u32::try_from(value)
        .map(Index::new)
        .map_err(|_| ImportError::IndexOverflow)
}
