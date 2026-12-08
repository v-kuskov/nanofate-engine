use gltf::{
    Gltf, buffer,
    image::{Image as SourceImage, Source},
};
use vfs::{Vfs, VfsPath};

use crate::{
    AssetImportError,
    content::{
        Image, ImageData,
        names::{self, file_stem, image_name, unique},
        resources::{Resources, decode_data_uri, load_uri, relative_path},
        rule::ImportRule,
    },
};

use super::read_buffer;

pub(super) fn read_images(
    gltf: &Gltf,
    source: &VfsPath,
    buffers: &[Vec<u8>],
) -> Result<Vec<Image>, AssetImportError> {
    image_table(gltf, source)
        .into_iter()
        .map(|(image, name)| read_image(&image, source, buffers, name))
        .collect()
}

fn read_image(
    image: &SourceImage<'_>,
    source: &VfsPath,
    buffers: &[Vec<u8>],
    name: String,
) -> Result<Image, AssetImportError> {
    let data = match embedded(image) {
        Embedded::View(view) => {
            let buffer = view.buffer().index();
            let data = match buffers.get(buffer) {
                Some(data) => data,
                None => {
                    let reason = ImportRule::BufferMissingData { buffer };
                    log::error!("{reason}");
                    return Err(AssetImportError::MissingData);
                }
            };
            ImageData::Embedded(view_bytes(&view, data)?)
        }
        Embedded::DataUri(uri) => ImageData::Embedded(decode_data_uri(uri)?),
        Embedded::File(uri) => ImageData::File(relative_path(source, uri)?),
    };
    Ok(Image { name, data })
}

fn image_table<'a>(gltf: &'a Gltf, source: &VfsPath) -> Vec<(SourceImage<'a>, String)> {
    let stem = file_stem(source);
    let mut taken = names::taken(gltf.images().map(|image| image.name()));
    gltf.images()
        .enumerate()
        .map(|(index, image)| {
            let mut name = image_name(stem, index, image.name());
            if image.name().is_none_or(str::is_empty) {
                name = unique(name, &mut taken);
            }
            (image, name)
        })
        .collect()
}

pub(crate) fn embedded_image(
    vfs: &Vfs,
    source: &VfsPath,
    name: &str,
) -> Result<Vec<u8>, AssetImportError> {
    let data = vfs.load_sync(source)?;
    let gltf = match Gltf::from_slice(&data) {
        Ok(gltf) => gltf,
        Err(error) => {
            let reason = ImportRule::Glb(error);
            log::error!("{reason}");
            return Err(AssetImportError::Unreadable);
        }
    };
    let image = select_image(&gltf, source, name)?;
    match embedded(&image) {
        Embedded::View(view) => {
            let resources = Resources::new(vfs, source.clone());
            let buffer = read_buffer(&gltf, &resources, &view.buffer())?;
            view_bytes(&view, &buffer)
        }
        Embedded::DataUri(uri) => decode_data_uri(uri),
        Embedded::File(uri) => load_uri(vfs, source, uri),
    }
}

fn select_image<'a>(
    gltf: &'a Gltf,
    source: &VfsPath,
    name: &str,
) -> Result<SourceImage<'a>, AssetImportError> {
    match image_table(gltf, source)
        .into_iter()
        .find(|(_, entry)| entry == name)
    {
        Some((image, _)) => Ok(image),
        None => {
            let reason = ImportRule::ImageNotFound {
                selector: name.to_owned(),
            };
            log::error!("{reason}");
            Err(AssetImportError::MissingData)
        }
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

fn view_bytes(view: &buffer::View<'_>, data: &[u8]) -> Result<Vec<u8>, AssetImportError> {
    let end = view.offset().saturating_add(view.length());
    match data.get(view.offset()..end) {
        Some(bytes) => Ok(bytes.to_vec()),
        None => {
            let reason = ImportRule::BufferTooShort {
                buffer: view.buffer().index(),
                length: data.len(),
                declared: end,
            };
            log::error!("{reason}");
            Err(AssetImportError::OutOfBounds)
        }
    }
}
