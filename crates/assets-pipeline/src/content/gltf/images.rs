use std::collections::HashSet;

use gltf::{
    Gltf, buffer,
    image::{Image as SourceImage, Source},
};
use vfs::{Vfs, VfsPath};

use assets::ImageReference;

use crate::{
    AssetImportError, ImportError,
    content::{
        Image, ImageData,
        names::{self, file_stem, image_name, unique},
        uri::{decode_data_uri, load_uri, relative_path},
    },
};

use super::read_buffer_source;

pub(super) fn read_images(
    gltf: &Gltf,
    source: &VfsPath,
    buffers: &[Vec<u8>],
) -> Result<Vec<Image>, ImportError> {
    let stem = file_stem(source);
    let mut taken = names::taken(gltf.images().map(|image| image.name()));
    gltf.images()
        .enumerate()
        .map(|(index, image)| read_image(&image, source, buffers, stem, index, &mut taken))
        .collect()
}

fn read_image(
    image: &SourceImage<'_>,
    source: &VfsPath,
    buffers: &[Vec<u8>],
    stem: &str,
    index: usize,
    taken: &mut HashSet<String>,
) -> Result<Image, ImportError> {
    let data = match embedded(image) {
        Embedded::View(view) => {
            let buffer = view.buffer().index();
            let data = buffers
                .get(buffer)
                .ok_or(ImportError::BufferMissingData { buffer })?;
            ImageData::Embedded(view_bytes(&view, data)?)
        }
        Embedded::DataUri(uri) => ImageData::Embedded(data_uri_bytes(uri)?),
        Embedded::File(uri) => ImageData::File(relative_path(source, uri)?),
    };
    let mut name = image_name(stem, index, image.name());
    if image.name().is_none_or(str::is_empty) {
        name = unique(name, taken);
    }
    Ok(Image { name, data })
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
    match embedded(&image) {
        Embedded::View(view) => {
            let buffer = read_buffer_source(vfs, source, &gltf, &view.buffer())
                .await
                .map_err(fail)?;
            view_bytes(&view, &buffer).map_err(fail)
        }
        Embedded::DataUri(uri) => data_uri_bytes(uri).map_err(fail),
        Embedded::File(uri) => load_uri(vfs, source, uri).await,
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

/// Where one image source carries its bytes.
enum Embedded<'a> {
    /// Bytes in a buffer view of the source file.
    View(buffer::View<'a>),
    /// Bytes in a data URI.
    DataUri(&'a str),
    /// A path to a separate file the source references.
    File(&'a str),
}

fn embedded<'a>(image: &SourceImage<'a>) -> Embedded<'a> {
    match image.source() {
        Source::View { view, .. } => Embedded::View(view),
        Source::Uri { uri, .. } => match uri.strip_prefix("data:") {
            Some(_) => Embedded::DataUri(uri),
            None => Embedded::File(uri),
        },
    }
}

fn view_bytes(view: &buffer::View<'_>, data: &[u8]) -> Result<Vec<u8>, ImportError> {
    let end = view.offset().saturating_add(view.length());
    data.get(view.offset()..end)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| ImportError::BufferTooShort {
            buffer: view.buffer().index(),
            length: data.len(),
            declared: end,
        })
}

fn data_uri_bytes(uri: &str) -> Result<Vec<u8>, ImportError> {
    decode_data_uri(uri).map_err(data_uri_error)
}

fn data_uri_error(error: AssetImportError) -> ImportError {
    match error {
        AssetImportError::Base64(error) => gltf::Error::Base64(error).into(),
        _ => ImportError::InvalidDataUri,
    }
}
