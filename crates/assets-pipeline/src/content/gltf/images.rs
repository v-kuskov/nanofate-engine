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
    let data = match carriage(image) {
        Carriage::Embedded(embedded) => {
            ImageData::Embedded(image_bytes(embedded, Buffers::All(buffers))?)
        }
        Carriage::File(uri) => ImageData::File(relative_path(source, uri)?),
    };
    let mut name = image_name(stem, index, image.name());
    if image.name().is_none_or(str::is_empty) {
        name = unique(name, taken);
    }
    Ok(Image { name, data })
}

/// How the source carries the bytes of one image.
pub(crate) enum Carriage<'a> {
    /// Bytes the source file holds.
    Embedded(Embedded<'a>),
    /// A path to a separate file the source references.
    File(&'a str),
}

/// The bytes of an image that the source file holds.
pub(crate) enum Embedded<'a> {
    /// Bytes in a buffer view.
    View(buffer::View<'a>),
    /// Bytes in a data URI.
    DataUri(&'a str),
}

impl Embedded<'_> {
    /// Returns the buffer the view reads, or `None` for a data URI.
    pub(crate) fn buffer(&self) -> Option<usize> {
        match self {
            Self::View(view) => Some(view.buffer().index()),
            Self::DataUri(_) => None,
        }
    }
}

pub(crate) fn carriage<'a>(image: &SourceImage<'a>) -> Carriage<'a> {
    match image.source() {
        Source::View { view, .. } => Carriage::Embedded(Embedded::View(view)),
        Source::Uri { uri, .. } => match uri.strip_prefix("data:") {
            Some(_) => Carriage::Embedded(Embedded::DataUri(uri)),
            None => Carriage::File(uri),
        },
    }
}

/// The buffers an embedded image reads its bytes from.
pub(crate) enum Buffers<'a> {
    /// Every buffer of the source, by buffer index.
    All(&'a [Vec<u8>]),
    /// The one buffer the image names.
    One {
        /// Index the buffer has in the source.
        index: usize,
        /// Bytes of the buffer.
        bytes: &'a [u8],
    },
}

impl<'a> Buffers<'a> {
    fn get(&self, index: usize) -> Option<&'a [u8]> {
        match self {
            Self::All(buffers) => buffers.get(index).map(Vec::as_slice),
            Self::One { index: only, bytes } => (*only == index).then_some(*bytes),
        }
    }
}

pub(crate) fn image_bytes(
    embedded: Embedded<'_>,
    buffers: Buffers<'_>,
) -> Result<Vec<u8>, ImportError> {
    match embedded {
        Embedded::View(view) => view_bytes(&view, buffers),
        Embedded::DataUri(uri) => decode_data_uri(uri).map_err(data_uri_error),
    }
}

fn view_bytes(view: &buffer::View<'_>, buffers: Buffers<'_>) -> Result<Vec<u8>, ImportError> {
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
