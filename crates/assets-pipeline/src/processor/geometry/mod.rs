mod build;
mod collision;
mod detail;
mod hull;
mod material;
mod mesh;
mod meshlet;
mod model;
mod pack;

use assets::GeometryAsset;
use std::hash::Hasher;
use xxhash_rust::xxh3;

use crate::{Rejection, content::Content};

pub use build::{
    CollisionWriter, DetailRecord, DetailWriter, GeometryAssetBuilder, HullRecord, LodWriter,
    MaterialRecord, MeshRecord, MeshWriter, MeshletRecord, ModelRecord, ModelWriter,
};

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

    /// Packs `content` into one payload.
    pub fn process(&self, content: Content) -> Result<GeometryAsset, Rejection> {
        let (records, default_material) = material::build(&content);
        let mut builder = GeometryAssetBuilder::new();
        for record in records {
            builder.push_material(record);
        }
        let mut names: Vec<&str> = Vec::with_capacity(content.roots().len());
        for &root in content.roots() {
            let name = model::model_name(&content, root);
            if names.contains(&name) {
                return Err(Rejection::DuplicateModelName {
                    name: name.to_owned(),
                });
            }
            names.push(name);
            model::push(
                &mut builder,
                &content,
                root,
                default_material,
                &self.settings,
            )?;
        }
        Ok(builder.finish())
    }
}

pub(super) fn meshopt_error(error: meshopt::Error) -> Rejection {
    Rejection::Meshopt(error.to_string())
}

pub(super) fn stream_index(value: usize) -> u32 {
    u32::try_from(value).expect("a geometry stream fits in u32")
}
