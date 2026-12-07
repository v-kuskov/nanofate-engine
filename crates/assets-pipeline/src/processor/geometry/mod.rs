//! Turns geometry content into the packed geometry payload.

mod hull;
mod legacy;

pub use legacy::LegacyProcessor;

use std::hash::Hasher;
use xxhash_rust::xxh3;

/// Settings that shape the packed geometry payload.
#[derive(Debug, Clone, PartialEq)]
pub struct GeometryImportSettings {
    /// Overdraw threshold of meshoptimizer.
    pub overdraw_threshold: f32,
    /// Cone weight of meshoptimizer.
    pub cone_weight: f32,
}

impl GeometryImportSettings {
    /// Returns the fingerprint that identifies this settings value.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = xxh3::Xxh3Default::new();
        hasher.write(&self.overdraw_threshold.to_bits().to_le_bytes());
        hasher.write(&self.cone_weight.to_bits().to_le_bytes());
        hasher.finish()
    }
}

impl Default for GeometryImportSettings {
    fn default() -> Self {
        Self {
            overdraw_threshold: 1.05,
            cone_weight: 0.5,
        }
    }
}
