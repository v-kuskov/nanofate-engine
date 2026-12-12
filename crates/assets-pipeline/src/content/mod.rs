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
mod reads;
mod resources;
mod shader;

pub use audio::*;
pub use geometry::*;
pub use gltf::GeometryImporter;
pub use image::*;
pub use reads::Reads;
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
    fn import(&self, source: &VfsPath) -> Result<C, AssetImportError> {
        self.import_recording(source, &Reads::new())
    }

    /// Reads the content of `source`, and records every file that it reads into
    /// `reads`.
    ///
    /// A cook keys the Member of `source` by every file of `reads`, so an
    /// include, a buffer, or an image that lies beside `source` packs the Member
    /// again when it changes.
    ///
    /// # Errors
    ///
    /// Returns [`AssetImportError`] when the source is missing, malformed, or
    /// names data it does not carry.
    fn import_recording(&self, source: &VfsPath, reads: &Reads) -> Result<C, AssetImportError>;
}
