use gltf::UriResolver;
use vfs::{Vfs, VfsPath};

use crate::{AssetImportError, content::rule::ImportRule};

pub(crate) struct Resources<'vfs> {
    vfs: &'vfs Vfs,
    document: VfsPath,
}

impl<'vfs> Resources<'vfs> {
    pub(crate) fn new(vfs: &'vfs Vfs, document: VfsPath) -> Self {
        Self { vfs, document }
    }
}

impl UriResolver for Resources<'_> {
    fn resolve(&self, _document: &str, uri: &str) -> gltf::Result<Vec<u8>> {
        if let Some(bytes) = gltf::decode_data_uri(uri) {
            return bytes;
        }
        let path = relative_path(&self.document, uri).map_err(io_error)?;
        self.vfs
            .load_sync(&path)
            .map(|bytes| bytes.to_vec())
            .map_err(io_error)
    }
}

fn io_error<E>(error: E) -> gltf::Error
where
    E: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    gltf::Error::Io(std::io::Error::other(error))
}

pub(crate) fn load_uri(vfs: &Vfs, base: &VfsPath, uri: &str) -> Result<Vec<u8>, AssetImportError> {
    if uri.starts_with("data:") {
        let Some(bytes) = gltf::decode_data_uri(uri) else {
            let reason = ImportRule::InvalidDataUri;
            log::error!("{reason}");
            return Err(AssetImportError::Unreadable);
        };
        return match bytes {
            Ok(bytes) => Ok(bytes),
            Err(error) => {
                let reason = ImportRule::Glb(error);
                log::error!("{reason}");
                Err(AssetImportError::Unreadable)
            }
        };
    }
    let path = relative_path(base, uri)?;
    Ok(vfs.load_sync(&path)?.to_vec())
}

pub(crate) fn decode_data_uri(uri: &str) -> Result<Vec<u8>, AssetImportError> {
    let Some(bytes) = gltf::decode_data_uri(uri) else {
        let reason = ImportRule::InvalidDataUri;
        log::error!("{reason}");
        return Err(AssetImportError::Unreadable);
    };
    match bytes {
        Ok(bytes) => Ok(bytes),
        Err(error) => {
            let reason = ImportRule::Glb(error);
            log::error!("{reason}");
            Err(AssetImportError::Unreadable)
        }
    }
}

pub(crate) fn relative_path(base: &VfsPath, uri: &str) -> Result<VfsPath, vfs::PathError> {
    let uri = urlencoding::decode(uri).map_err(|_| vfs::PathError::InvalidByte)?;
    let parent = if uri.starts_with('/') {
        ""
    } else {
        base.rsplit_once('/').map_or("", |(parent, _)| parent)
    };
    VfsPath::new(normalize_path(&format!("{parent}/{uri}")))
}

fn normalize_path(path: &str) -> String {
    let mut segments = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            segment => segments.push(segment),
        }
    }
    format!("/{}", segments.join("/"))
}
