mod hull;
mod mesh;
mod meshlet;
mod model;
mod pack;
mod payload;
mod rule;

use assets::GeometryAsset;
use std::hash::Hasher;
use xxhash_rust::xxh3;

use crate::{AssetProcessingError, content::GeometryContent, processor::ContentProcessor};

use self::rule::ProcessingRule;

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

/// Packs geometry content into one payload.
///
/// The processor builds the material table, then one model per root of the
/// content forest. It welds duplicate vertices, generates tangents, optimizes
/// the triangle order, and splits every detail level into meshlets of one
/// triangle strip. It trusts its input and reports content it cannot pack.
pub struct GeometryProcessor {
    settings: GeometryImportSettings,
}

impl GeometryProcessor {
    /// Creates a processor that packs with `settings`.
    #[must_use]
    pub fn new(settings: GeometryImportSettings) -> Self {
        Self { settings }
    }
}

impl ContentProcessor<GeometryContent, GeometryAsset> for GeometryProcessor {
    type Error = AssetProcessingError;

    /// Packs `content` into one payload.
    fn process(&self, content: GeometryContent) -> Result<GeometryAsset, AssetProcessingError> {
        let mut asset = payload::empty();
        let default_material = payload::push_materials(&mut asset, &content)?;
        let mut names: Vec<String> = Vec::with_capacity(content.roots().len());
        for &root in content.roots() {
            let name = model::name(&content, root);
            if names.contains(&name) {
                let reason = ProcessingRule::DuplicateModelName { name };
                log::error!("{reason}");
                return Err(AssetProcessingError::InvalidContent);
            }
            names.push(name);
            let model = model::plan(&content, root)?;
            payload::push_model(
                &mut asset,
                &content,
                &model,
                default_material,
                &self.settings,
            )?;
        }
        Ok(asset)
    }
}

pub(super) fn meshopt_error(error: meshopt::Error) -> AssetProcessingError {
    let reason = ProcessingRule::Meshopt(error.to_string());
    log::error!("{reason}");
    AssetProcessingError::InvalidContent
}

pub(super) fn stream_index(value: usize) -> Result<u32, AssetProcessingError> {
    match u32::try_from(value) {
        Ok(index) => Ok(index),
        Err(_) => {
            let reason = ProcessingRule::StreamOverflow { value };
            log::error!("{reason}");
            Err(AssetProcessingError::Overflow)
        }
    }
}
