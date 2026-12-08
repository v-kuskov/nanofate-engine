mod hull;
mod mesh;
mod meshlet;
mod model;
mod pack;
mod payload;
mod rule;

use assets::GeometryAsset;

use crate::{AssetProcessingError, content::GeometryContent, processor::ContentProcessor};

use self::rule::ProcessingRule;

/// Packs geometry content into one payload.
///
/// The processor builds the material table, then one model per root of the
/// content forest. It welds duplicate vertices, generates tangents, optimizes
/// the triangle order, and splits every detail level into meshlets of one
/// triangle strip. It trusts its input and reports content it cannot pack.
pub struct GeometryProcessor {
    cone_weight: f32,
}

impl GeometryProcessor {
    /// Creates a processor whose meshlet cone weight is 0.5.
    ///
    /// A weight of 0.5 balances cone tightness against meshlet size: cull cones
    /// stay tight without splitting detail levels into more meshlets.
    #[must_use]
    pub fn new() -> Self {
        Self { cone_weight: 0.5 }
    }

    /// Sets the meshlet cone weight of meshoptimizer.
    #[must_use]
    pub fn with_cone_weight(mut self, cone_weight: f32) -> Self {
        self.cone_weight = cone_weight;
        self
    }
}

impl Default for GeometryProcessor {
    fn default() -> Self {
        Self::new()
    }
}

impl ContentProcessor<GeometryContent, GeometryAsset> for GeometryProcessor {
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
                self.cone_weight,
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
