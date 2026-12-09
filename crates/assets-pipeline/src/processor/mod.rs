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

use crate::{AssetProcessingError, content::Content, dependency::DependencyContext};

/// Packs content of type `C` into the asset of type `A`.
pub trait ContentProcessor<C: Content, A: Asset> {
    /// Packs `content`.
    ///
    /// The processor requests every asset that it depends on from
    /// `dependencies`, which returns the Asset Ref of the asset and records the
    /// request for the Asset Builder.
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
