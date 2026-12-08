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
    /// Returns [`AssetProcessingError`] when the content does not satisfy the
    /// rules of the asset it becomes.
    fn process(&self, content: C) -> Result<A, AssetProcessingError>;
}
