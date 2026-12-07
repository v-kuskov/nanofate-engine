use vfs::{Vfs, VfsPath};

use crate::AssetImportError;

pub(crate) async fn load_uri(
    vfs: &Vfs,
    base: &VfsPath,
    uri: &str,
) -> Result<Vec<u8>, AssetImportError> {
    if uri.starts_with("data:") {
        return decode_data_uri(uri);
    }
    let path = relative_path(base, uri)?;
    Ok(vfs.load(&path).await?.to_vec())
}

pub(crate) fn decode_data_uri(uri: &str) -> Result<Vec<u8>, AssetImportError> {
    let payload = uri
        .strip_prefix("data:")
        .ok_or(AssetImportError::InvalidDataUri)?;
    let (metadata, data) = payload
        .split_once(',')
        .ok_or(AssetImportError::InvalidDataUri)?;
    if !metadata.ends_with(";base64") {
        return Err(AssetImportError::InvalidDataUri);
    }
    Ok(base64::decode(data)?)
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
