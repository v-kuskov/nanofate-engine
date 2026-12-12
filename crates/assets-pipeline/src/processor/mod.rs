// SPDX-License-Identifier: GPL-3.0-or-later

//! Processors: what packs content into an asset, and the processor of each
//! asset type that the pipeline writes.

mod audio;
mod image;
mod model;
mod registry;
mod settings;
mod shader;

use std::{fmt, sync::Arc};

use assets::Asset;
use assets::file::{PackError, Part};
use thiserror::Error;
use vfs::{Vfs, VfsPath};

pub use audio::*;
pub use image::*;
pub use model::*;
pub use registry::*;
pub use settings::*;
pub use shader::*;

use crate::{
    AssetImportError, AssetProcessingError,
    content::{Content, ContentImporter, Reads},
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
    /// The content arrives behind a shared handle, so a processor that hands the
    /// content to a later Task clones the handle and copies no payload.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError`] when no asset can be produced from the
    /// content, or when the settings of a dependency do not build its processor.
    fn process(
        &self,
        content: Arc<C>,
        dependencies: &mut DependencyContext,
    ) -> Result<A, AssetProcessingError>;
}

/// The version of the processors of this crate, which a Debug cook writes into the
/// Bundle Record.
///
/// A Debug cook packs every Member of a Bundle when the record names another
/// version, so a change to what a processor writes reaches every Debug Mode Asset
/// of the bundle. The version is a manual constant and not the version of the
/// crate, because the crate version of the whole workspace never moves.
pub const PROCESSOR_VERSION: u32 = 1;

/// What the pack of one Member of a Bundle produced.
#[derive(Debug)]
pub enum Outcome {
    /// The Member packed into this part of the Bundle.
    Packed(Part),
    /// The cook kept the Member, because the Bundle Record of its Bundle holds it
    /// as current, so the cook wrote no bytes for it.
    Kept,
}

/// A reason one source did not become a part of a Bundle.
#[derive(Debug, Error)]
pub enum PartError {
    /// The source does not import.
    #[error(transparent)]
    Import(#[from] AssetImportError),
    /// The content of the source does not process.
    #[error(transparent)]
    Process(#[from] AssetProcessingError),
    /// The asset that the source produced does not pack into a payload.
    #[error(transparent)]
    Pack(#[from] PackError),
}

/// What one source needs to become a part of a Bundle.
pub struct Pack<'a> {
    /// The VFS that the source is read through.
    pub vfs: &'a Vfs,
    /// The source file.
    pub source: &'a VfsPath,
    /// The set that the import of the source records every file it reads into.
    pub reads: Arc<Reads>,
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
/// importer reads into the part of a Bundle that holds it.
///
/// The import comes before the keep-or-pack decision, because the files that the
/// importer reads are the files that the Bundle Record keys the Member by.
pub(crate) fn pack_content<C: Content, A: Asset>(
    importer: &impl ContentImporter<C>,
    pack: Pack<'_>,
    process: impl FnOnce(Arc<C>, &mut DependencyContext) -> Result<A, AssetProcessingError>,
    dependencies: &mut DependencyContext,
) -> Result<Outcome, PartError> {
    let content = Arc::new(importer.import_recording(pack.source, &pack.reads)?);
    if dependencies.keeps() {
        return Ok(Outcome::Kept);
    }
    let asset = process(content, dependencies)?;
    Ok(Outcome::Packed(dependencies.mode().part(&asset)?))
}
