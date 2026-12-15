// SPDX-License-Identifier: GPL-3.0-or-later

//! The path helpers of a cook: the paths of a walk and the Bundle Artifact paths.

use assets::file::EXTENSION as ASSET_EXTENSION;
use vfs::VfsPath;

use crate::script::BundleName;

use super::CookError;

/// Returns the Bundle file path that the Bundle Name `name` reaches below
/// `output_root`.
///
/// The Debug Bundle of that Bundle lies at the mirror of this path without the
/// Bundle extension, which [debug_location] answers. One function builds the
/// location of every Bundle and every Debug Bundle of the Output Tree.
///
/// # Errors
///
/// Returns [CookError::Path] when the path does not hold a virtual path.
pub fn bundle_path(output_root: &VfsPath, name: &BundleName) -> Result<VfsPath, CookError> {
    let root = output_root.as_str().trim_end_matches('/');
    let text = format!("{root}/{}.{ASSET_EXTENSION}", name.as_str());
    VfsPath::new(&text).map_err(|source| CookError::Path { path: text, source })
}

/// Returns the path of the entry `name` in `directory`.
pub(super) fn child(directory: &VfsPath, name: &str) -> Result<VfsPath, CookError> {
    let path = if directory.as_str() == "/" {
        format!("/{name}")
    } else {
        format!("{}/{name}", directory.as_str())
    };
    VfsPath::new(&path).map_err(|source| CookError::Path {
        path: path.clone(),
        source,
    })
}

/// Returns the location of the Debug Bundle that lies beside the Bundle file at
/// `path`, or `None` when `path` does not name a Bundle file.
///
/// A Debug Bundle sits beside the Bundle of the same Bundle Name, so its location
/// is the path of that Bundle without its extension.
#[must_use]
pub fn debug_location(path: &VfsPath) -> Option<VfsPath> {
    let text = path.as_str().strip_suffix(ASSET_EXTENSION)?;
    let text = text.strip_suffix('.')?;
    VfsPath::new(text).ok()
}

/// Returns the extension of `path`, without the dot.
///
/// The extension of a path is what its final name holds after the last dot, so a
/// name that holds no dot, and a name that the dot starts, hold no extension.
#[must_use]
pub fn extension_of(path: &VfsPath) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    (!stem.is_empty() && !extension.is_empty()).then_some(extension)
}
