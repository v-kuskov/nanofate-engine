pub(crate) mod frame;
pub mod geometry;
mod gltf;
mod image;
pub(crate) mod names;
mod resources;
mod shader;

pub use geometry::*;
pub use gltf::GeometryImporter;
pub use image::*;
pub use shader::*;

/// Content that an importer reads from a source and a processor packs into an asset.
pub trait Content {}

/// Reads the source that [`Id`](ContentImporter::Id) names into content of type `C`.
pub trait ContentImporter<C: Content> {
    /// Names the source this importer reads.
    type Id;
    /// Names why the source could not be read.
    type Error: std::error::Error;
    /// Reads the content that `id` names.
    ///
    /// # Errors
    ///
    /// Returns [`Error`](ContentImporter::Error) when the source is missing,
    /// malformed, or names data it does not carry.
    fn import(&self, id: &Self::Id) -> Result<C, Self::Error>;
}
