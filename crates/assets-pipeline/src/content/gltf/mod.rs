mod forest;
mod images;
mod materials;
mod primitives;
mod transform;

use gltf::{Gltf, buffer};
use vfs::{Vfs, VfsPath};

use assets::ImageReference;

use crate::{
    AssetImportError, ImportError,
    content::{Content, ContentParts, Geometry, Index, names::file_stem, uri::load_uri},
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
        Content::assemble(
            source.clone(),
            ContentParts {
                roots,
                nodes,
                geometries,
                materials,
                images,
            },
        )
        .map_err(ImportError::Content)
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
        buffers.push(read_buffer_source(vfs, source, gltf, &buffer).await?);
    }
    Ok(buffers)
}

async fn read_buffer_at(
    vfs: &Vfs,
    source: &VfsPath,
    gltf: &Gltf,
    index: usize,
) -> Result<Vec<u8>, ImportError> {
    let buffer = gltf
        .buffers()
        .nth(index)
        .ok_or(ImportError::BufferMissingData { buffer: index })?;
    read_buffer_source(vfs, source, gltf, &buffer).await
}

async fn read_buffer_source(
    vfs: &Vfs,
    source: &VfsPath,
    gltf: &Gltf,
    buffer: &buffer::Buffer<'_>,
) -> Result<Vec<u8>, ImportError> {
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
    Ok(data)
}

async fn read_buffer(
    vfs: &Vfs,
    base: &VfsPath,
    uri: &str,
    index: usize,
) -> Result<Vec<u8>, ImportError> {
    load_uri(vfs, base, uri)
        .await
        .map_err(|_| ImportError::BufferMissingData { buffer: index })
}

pub(crate) async fn embedded_image(
    vfs: &Vfs,
    source: &VfsPath,
    selector: &ImageReference,
) -> Result<Vec<u8>, AssetImportError> {
    let data = vfs.load(source).await?;
    let gltf = Gltf::from_slice(&data)?;
    let image = select_image(&gltf, selector)?;
    let fail = |error| image_error(error, &image);
    match images::carriage(&image) {
        images::Carriage::Embedded(embedded) => match embedded.buffer() {
            Some(index) => {
                let buffer = read_buffer_at(vfs, source, &gltf, index)
                    .await
                    .map_err(fail)?;
                images::image_bytes(
                    embedded,
                    images::Buffers::One {
                        index,
                        bytes: &buffer,
                    },
                )
                .map_err(fail)
            }
            None => images::image_bytes(embedded, images::Buffers::All(&[])).map_err(fail),
        },
        images::Carriage::File(uri) => load_uri(vfs, source, uri).await,
    }
}

fn select_image<'a>(
    gltf: &'a Gltf,
    selector: &ImageReference,
) -> Result<gltf::Image<'a>, AssetImportError> {
    match selector {
        ImageReference::Index(index) => gltf
            .images()
            .nth(*index as usize)
            .ok_or_else(|| AssetImportError::ImageNotFound(format!("at index {index}"))),
        ImageReference::Name(name) => gltf
            .images()
            .find(|image| image.name() == Some(name.as_str()))
            .ok_or_else(|| AssetImportError::ImageNotFound(name.clone())),
    }
}

fn image_error(error: ImportError, image: &gltf::Image<'_>) -> AssetImportError {
    let name = image
        .name()
        .map_or_else(|| format!("at index {}", image.index()), str::to_owned);
    match error {
        ImportError::Vfs(error) => AssetImportError::Vfs(error),
        ImportError::Path(error) => AssetImportError::Path(error),
        ImportError::Glb(error) => AssetImportError::Glb(error),
        ImportError::InvalidDataUri => AssetImportError::InvalidDataUri,
        ImportError::BufferTooShort { .. } => AssetImportError::DataOutOfBounds,
        _ => AssetImportError::ImageDataMissing(name),
    }
}

pub(super) fn content_index<T>(value: usize) -> Result<Index<T>, ImportError> {
    u32::try_from(value)
        .map(Index::new)
        .map_err(|_| ImportError::IndexOverflow)
}
