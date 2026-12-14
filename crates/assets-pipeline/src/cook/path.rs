// SPDX-License-Identifier: GPL-3.0-or-later

//! The path algebra of a cook: where the Bundle and the Debug Bundle of a config
//! land, and how the paths of a walk are built.

use assets::file::EXTENSION as ASSET_EXTENSION;
use thiserror::Error;
use vfs::VfsPath;

use super::CookError;

/// Returns the path of the Bundle that mirrors `config`.
///
/// # Errors
///
/// Returns an [AssetPathError] when `config` does not lie under `config_root`,
/// when it holds no extension to replace, or when the mirrored path does not name
/// a virtual path.
pub fn mirrored_path(
    config_root: &VfsPath,
    output_root: &VfsPath,
    config: &VfsPath,
) -> Result<VfsPath, AssetPathError> {
    mirrored(config_root, output_root, config, Some(ASSET_EXTENSION))
}

/// Returns the path of the Debug Bundle that mirrors `config`.
///
/// A Debug Bundle sits beside the Bundle of the same config, so it takes the
/// mirrored path of that config without the extension.
///
/// # Errors
///
/// Returns an [AssetPathError] when `config` does not lie under `config_root`,
/// when it holds no extension to drop, or when the mirrored path does not name a
/// virtual path.
pub fn debug_bundle_path(
    config_root: &VfsPath,
    output_root: &VfsPath,
    config: &VfsPath,
) -> Result<VfsPath, AssetPathError> {
    mirrored(config_root, output_root, config, None)
}

/// Returns the path that mirrors `config` under `output_root`, with the
/// extension of `config` replaced by `extension`, or dropped when it names
/// none.
///
/// # Errors
///
/// Returns an [AssetPathError] when `config` does not lie under `config_root`,
/// when it holds no extension to replace or to drop, or when the mirrored path
/// does not name a virtual path.
fn mirrored(
    config_root: &VfsPath,
    output_root: &VfsPath,
    config: &VfsPath,
    extension: Option<&str>,
) -> Result<VfsPath, AssetPathError> {
    let path =
        relative(config_root.as_str(), config.as_str()).ok_or_else(|| AssetPathError::Outside {
            file: config.clone(),
            root: config_root.clone(),
        })?;
    let path = renamed(path, extension).ok_or_else(|| AssetPathError::NoExtension {
        file: config.clone(),
    })?;
    let root = output_root.as_str();
    let root = root.strip_suffix('/').unwrap_or(root);
    let path = format!("{root}/{path}");
    VfsPath::new(&path).map_err(|source| AssetPathError::Path { path, source })
}

/// A reason the Bundle path of a config does not follow from its config path.
#[derive(Debug, Error)]
pub enum AssetPathError {
    /// A config does not lie under the config root.
    #[error("the config {file} does not lie under the config root {root}")]
    Outside {
        /// The config file.
        file: VfsPath,
        /// The config root.
        root: VfsPath,
    },
    /// A config file holds no extension, so its Bundle path does not follow.
    #[error("the config {file} holds no extension to replace")]
    NoExtension {
        /// The config file.
        file: VfsPath,
    },
    /// The mirrored path does not name a virtual path.
    #[error("{path} does not name a virtual path: {source}")]
    Path {
        /// The path that does not hold.
        path: String,
        /// The reason the path does not hold.
        #[source]
        source: vfs::PathError,
    },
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

/// Returns `relative` with its extension replaced by `extension`, or dropped
/// when `extension` names none.
fn renamed(relative: &str, extension: Option<&str>) -> Option<String> {
    let (directory, stem) = split(relative)?;
    Some(match extension {
        Some(extension) => join(directory, &format!("{stem}.{extension}")),
        None => join(directory, stem),
    })
}

/// Returns the directory of `relative` and its file name without the extension.
fn split(relative: &str) -> Option<(&str, &str)> {
    let (directory, name) = relative
        .rsplit_once('/')
        .map_or(("", relative), |(directory, name)| (directory, name));
    let (stem, _) = name.rsplit_once('.')?;
    Some((directory, stem))
}

/// Returns the path that `name` takes in `directory`.
fn join(directory: &str, name: &str) -> String {
    if directory.is_empty() {
        String::from(name)
    } else {
        format!("{directory}/{name}")
    }
}

/// Returns `path` relative to `directory`, or `None` when it does not lie under
/// it.
fn relative<'a>(directory: &str, path: &'a str) -> Option<&'a str> {
    if directory.is_empty() {
        return path.strip_prefix('/');
    }
    path.strip_prefix(directory)?.strip_prefix('/')
}

/// Returns the location of the Debug Bundle that lies beside the Bundle file at
/// `path`, or `None` when `path` does not name a Bundle file.
///
/// A Debug Bundle sits beside the Bundle of the same config, so its location is
/// the path of that Bundle without its extension.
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
