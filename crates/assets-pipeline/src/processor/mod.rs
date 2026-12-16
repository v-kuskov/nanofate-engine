// SPDX-License-Identifier: GPL-3.0-or-later

//! Processors: what packs content into an asset, and the processor of each
//! asset type that the pipeline writes.

mod audio;
mod font;
mod image;
mod model;
mod registry;
mod settings;
mod shader;

use std::sync::Arc;

use assets::Asset;

pub use audio::*;
pub use font::*;
pub use image::*;
pub use model::*;
pub use registry::*;
pub use settings::*;
pub use shader::*;

use crate::{AssetProcessingError, content::Content, dependency::DependencyContext};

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
