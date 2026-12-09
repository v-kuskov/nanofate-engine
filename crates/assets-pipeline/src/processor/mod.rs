mod audio;
mod geometry;
mod image;
mod registry;
mod settings;
mod shader;

use assets::Asset;
pub use audio::*;
pub use geometry::*;
pub use image::*;
pub use registry::*;
pub use settings::*;
pub use shader::*;

use crate::{AssetProcessingError, content::Content};

/// Packs content of type `C` into the asset of type `A`.
pub trait ContentProcessor<C: Content, A: Asset> {
    /// Packs `content`.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError`] when no asset can be produced from the
    /// content.
    fn process(&self, content: C) -> Result<A, AssetProcessingError>;
}
