//! Typed and versioned asset payloads, the asset file that holds them, and the
//! Asset Ref that a payload stores.

mod asset_ref;
mod audio;
pub mod file;
mod geometry;
mod image;
mod shader;

use speedy::{LittleEndian, Readable, Writable};
use uuid::Uuid;

pub use asset_ref::*;
pub use audio::*;
pub use geometry::*;
pub use image::*;
pub use shader::*;

/// A payload of the asset system.
///
/// The type identifier and the layout version name the payload, so a stored
/// file of another type or version is told apart from the payload it holds.
pub trait Asset: for<'a> Readable<'a, LittleEndian> + Writable<LittleEndian> {
    /// Unique identifier of the asset type.
    const TYPE: Uuid;
    /// Layout version of the stored payload.
    const VERSION: u32;
}
