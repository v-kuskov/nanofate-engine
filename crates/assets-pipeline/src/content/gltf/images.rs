use gltf::{
    Gltf, buffer,
    image::{Image as SourceImage, Source},
};
use vfs::VfsPath;

use crate::{
    AssetImportError, ImportError,
    content::{
        Image, ImageData, file_stem,
        uri::{decode_data_uri, relative_path},
    },
};

use super::name_or;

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
            Some(_) => ImageData::Embedded(decode_data_uri(uri).map_err(data_uri_error)?),
            None => ImageData::File(relative_path(source, uri)?),
        },
    };
    Ok(Image {
        name: name_or(image.name(), || format!("{stem}_image_{index}")),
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

fn data_uri_error(error: AssetImportError) -> ImportError {
    match error {
        AssetImportError::Base64(error) => gltf::Error::Base64(error).into(),
        _ => ImportError::InvalidDataUri,
    }
}
