mod geometry;
mod image;

use assets::Asset;
pub use geometry::*;
pub use image::*;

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
