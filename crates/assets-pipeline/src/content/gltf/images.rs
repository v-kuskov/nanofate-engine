use std::collections::HashSet;

use gltf::{
    Gltf, buffer,
    image::{Image as SourceImage, Source},
};
use vfs::VfsPath;

use crate::{
    AssetImportError, ImportError,
    content::{
        Image, ImageData,
        names::{file_stem, image_name, unique},
        uri::{decode_data_uri, relative_path},
    },
};

pub(super) fn read_images(
    gltf: &Gltf,
    source: &VfsPath,
    buffers: &[Vec<u8>],
) -> Result<Vec<Image>, ImportError> {
    let stem = file_stem(source);
    let mut taken: HashSet<String> = gltf
        .images()
        .filter_map(|image| image.name())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect();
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
    let data = match image.source() {
        Source::View { .. } => ImageData::Embedded(image_bytes(image, buffers)?),
        Source::Uri { uri, .. } => match uri.strip_prefix("data:") {
            Some(_) => ImageData::Embedded(image_bytes(image, buffers)?),
            None => ImageData::File(relative_path(source, uri)?),
        },
    };
    let mut name = image_name(stem, index, image.name());
    if image.name().is_none_or(str::is_empty) {
        name = unique(name, taken);
    }
    Ok(Image { name, data })
}

pub(crate) fn image_bytes(
    image: &SourceImage<'_>,
    buffers: &[Vec<u8>],
) -> Result<Vec<u8>, ImportError> {
    match image.source() {
        Source::View { view, .. } => embedded(&view, buffers),
        Source::Uri { uri, .. } => decode_data_uri(uri).map_err(data_uri_error),
    }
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

fn data_uri_error(error: AssetImportError) -> ImportError {
    match error {
        AssetImportError::Base64(error) => gltf::Error::Base64(error).into(),
        _ => ImportError::InvalidDataUri,
    }
}
