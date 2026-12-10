//! Processors: what packs content into an asset, and the processor of each
//! asset type that the pipeline writes.

mod audio;
mod geometry;
mod image;
mod registry;
mod settings;
mod shader;

use std::fmt;

use assets::Asset;
use assets::file::Part;
use thiserror::Error;
use vfs::{Vfs, VfsPath};

pub use audio::*;
pub use geometry::*;
pub use image::*;
pub use registry::*;
pub use settings::*;
pub use shader::*;

use crate::{
    AssetImportError, AssetProcessingError,
    content::{Content, ContentImporter},
    dependency::DependencyContext,
};

/// Packs content of type `C` into the asset of type `A`.
pub trait ContentProcessor<C: Content, A: Asset> {
    /// Packs `content`.
    ///
    /// The processor requests every asset that it depends on from
    /// `dependencies`, which returns the Asset Ref of the asset and records the
    /// request for the Asset Cooker.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError`] when no asset can be produced from the
    /// content, or when a dependency that the processor requested does not hold.
    fn process(
        &self,
        content: C,
        dependencies: &mut DependencyContext,
    ) -> Result<A, AssetProcessingError>;
}

/// A reason one source did not become a part of an Asset File.
#[derive(Debug, Error)]
pub enum PartError {
    /// The source does not import.
    #[error(transparent)]
    Import(#[from] AssetImportError),
    /// The content of the source does not process.
    #[error(transparent)]
    Process(#[from] AssetProcessingError),
}

/// What one source needs to become a part of an Asset File.
pub struct Pack<'a> {
    /// The VFS that the source is read through.
    pub vfs: &'a Vfs,
    /// The source file.
    pub source: &'a VfsPath,
}

impl fmt::Debug for Pack<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Pack")
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

/// Imports the source that `pack` names, and packs the content that the
/// importer reads into the part of an Asset File that holds it.
pub(crate) fn pack_content<C: Content, A: Asset>(
    importer: &impl ContentImporter<C>,
    pack: Pack<'_>,
    process: impl FnOnce(C, &mut DependencyContext) -> Result<A, AssetProcessingError>,
    dependencies: &mut DependencyContext,
) -> Result<Part, PartError> {
    let content = importer.import(pack.source)?;
    let asset = process(content, dependencies)?;
    Ok(Part::new(&asset))
}
