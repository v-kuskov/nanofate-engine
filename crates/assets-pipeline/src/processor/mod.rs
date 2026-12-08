mod geometry;
mod image;
mod shader;

use assets::Asset;
pub use geometry::*;
pub use image::*;
pub use shader::*;

use crate::content::Content;

/// Packs content of type `C` into the asset of type `A`.
pub trait ContentProcessor<C: Content, A: Asset> {
    /// Names why the content could not be packed.
    type Error: std::error::Error;
    /// Packs `content`.
    ///
    /// # Errors
    ///
    /// Returns [`Error`](ContentProcessor::Error) when the content does not
    /// satisfy the rules of the asset it becomes.
    fn process(&self, content: C) -> Result<A, Self::Error>;
}
