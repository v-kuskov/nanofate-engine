//! Reads the image table of a glTF source.

use gltf::{
    Gltf, buffer,
    image::{Image as SourceImage, Source},
};
use vfs::VfsPath;

use crate::{
    ImportError,
    content::{Image, ImageData, uri::relative_path},
};

use super::file_stem;

pub(super) fn read_images(
    gltf: &Gltf,
    source: &VfsPath,
    buffers: &[Vec<u8>],
) -> Result<Vec<Image>, ImportError> {
    let stem = file_stem(source);
    gltf.images()
        .enumerate()
        .map(|(index, image)| read_image(&image, source, buffers, stem, index))
        .collect()
}

fn read_image(
    image: &SourceImage<'_>,
    source: &VfsPath,
    buffers: &[Vec<u8>],
    stem: &str,
    index: usize,
) -> Result<Image, ImportError> {
    let data = match image.source() {
        Source::View { view, .. } => ImageData::Embedded(embedded(&view, buffers)?),
        Source::Uri { uri, .. } => match uri.strip_prefix("data:") {
            Some(payload) => ImageData::Embedded(decode_data_uri(payload)?),
            None => ImageData::File(relative_path(source, uri)?),
        },
    };
    Ok(Image {
        name: image_name(image, stem, index),
        data,
    })
}

fn embedded(view: &buffer::View<'_>, buffers: &[Vec<u8>]) -> Result<Vec<u8>, ImportError> {
    let buffer = view.buffer().index();
    let data = buffers
        .get(buffer)
        .ok_or(ImportError::BufferMissingData { buffer })?;
    let end = view.offset().saturating_add(view.length());
    data.get(view.offset()..end)
        .map(<[u8]>::to_vec)
        .ok_or(ImportError::BufferTooShort {
            buffer,
            length: data.len(),
            declared: end,
        })
}

fn decode_data_uri(payload: &str) -> Result<Vec<u8>, ImportError> {
    let data = payload.split_once(',').map_or(payload, |(_, data)| data);
    base64::decode(data).map_err(|error| ImportError::Glb(gltf::Error::Base64(error)))
}

fn image_name(image: &SourceImage<'_>, stem: &str, index: usize) -> String {
    match image.name() {
        Some(name) if !name.is_empty() => name.to_owned(),
        _ => format!("{stem}_image_{index}"),
    }
}
