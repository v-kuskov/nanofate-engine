// SPDX-License-Identifier: GPL-3.0-or-later

//! Content: what an importer reads from a source file, and the importer of
//! each source format that the pipeline reads.

mod audio;
pub(crate) mod frame;
pub mod geometry;
mod gltf;
mod image;
mod include;
pub(crate) mod names;
mod resources;
mod shader;

pub use audio::*;
pub use geometry::*;
pub use gltf::GeometryImporter;
pub use image::*;
pub use shader::*;

use vfs::VfsPath;

use crate::AssetImportError;

/// Content that an importer reads from a source and a processor packs into an asset.
pub trait Content {}

/// Reads the source file that a caller names into content of type `C`.
pub trait ContentImporter<C: Content> {
    /// Reads the content of `source`.
    ///
    /// # Errors
    ///
    /// Returns [`AssetImportError`] when the source is missing, malformed, or
    /// names data it does not carry.
    fn import(&self, source: &VfsPath) -> Result<C, AssetImportError>;
}
