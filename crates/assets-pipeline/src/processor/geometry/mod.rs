mod hull;
mod mesh;
mod meshlet;
mod model;
mod pack;
mod payload;

use assets::GeometryAsset;

use crate::{
    AssetProcessingError, content::GeometryContent, dependency::DependencyContext,
    processor::ContentProcessor,
};

use super::settings::{FieldDefault, FieldDescriptor, FieldKind, SettingValue, SettingsError};

/// The Processor Settings of the geometry processor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeometrySettings {
    /// The cone weight of meshoptimizer, from 0 through 1.
    pub cone_weight: f32,
}

impl GeometrySettings {
    /// The name that a Content Config selects the geometry processor by.
    pub const NAME: &'static str = "geometry";

    /// One descriptor per field, in the order that an editor draws them.
    pub const FIELDS: &'static [FieldDescriptor] = &[FieldDescriptor::new(
        "cone_weight",
        FieldKind::Float { min: 0.0, max: 1.0 },
        Some(FieldDefault::Float(0.5)),
    )];

    /// Applies one key of the Processor Settings.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::UnknownField`] when the settings hold no field
    /// of `key`, [`SettingsError::WrongKind`] when `value` is of another kind
    /// than the field holds, and [`SettingsError::OutOfRange`] when the value
    /// lies outside the range of the field.
    pub fn apply(&mut self, key: &str, value: SettingValue) -> Result<(), SettingsError> {
        match key {
            "cone_weight" => self.cone_weight = value.into_float(key, 0.0, 1.0)? as f32,
            _ => return Err(SettingsError::unknown(key)),
        }
        Ok(())
    }
}

impl Default for GeometrySettings {
    /// Creates the default settings: a cone weight of 0.5, which balances cone
    /// tightness against meshlet count.
    fn default() -> Self {
        Self { cone_weight: 0.5 }
    }
}

/// Packs geometry content into one payload.
///
/// The processor builds the material table, then one model per root of the
/// content forest. It welds duplicate vertices, generates tangents, optimizes
/// the triangle order, and splits every detail level into meshlets of one
/// triangle strip. It trusts its input: content it cannot pack is skipped and
/// reported, and the rest of the content is packed.
#[derive(Debug)]
pub struct GeometryProcessor {
    settings: GeometrySettings,
}

impl GeometryProcessor {
    /// Creates a processor that packs Geometry Content with `settings`.
    ///
    /// A cone weight of 0.5 balances cone tightness against meshlet size: cull
    /// cones stay tight without splitting detail levels into more meshlets.
    #[must_use]
    pub fn new(settings: GeometrySettings) -> Self {
        Self { settings }
    }
}

impl ContentProcessor<GeometryContent, GeometryAsset> for GeometryProcessor {
    /// Packs `content` into one payload.
    ///
    /// Every image of a material is a dependency that the processor reads with
    /// the purpose that the slot of the material implies. An image inside the
    /// source file becomes a Subasset of this Asset File. A standalone image file
    /// becomes a ref to the Main Asset of its own file when its own settings hold
    /// that purpose, and a Subasset that this file packs otherwise, so a normal
    /// map is read as a normal map and not as the purpose that its config holds.
    fn process(
        &self,
        content: GeometryContent,
        dependencies: &mut DependencyContext,
    ) -> Result<GeometryAsset, AssetProcessingError> {
        let mut asset = payload::empty();
        let default_material = payload::push_materials(&mut asset, &content, dependencies)?;
        let mut names: Vec<String> = Vec::with_capacity(content.roots().len());
        for &root in content.roots() {
            let name = model::name(&content, root);
            if names.contains(&name) {
                log::warn!("a model named {name} is skipped as a duplicate");
                continue;
            }
            names.push(name);
            let model = model::plan(&content, root)?;
            payload::push_model(
                &mut asset,
                &content,
                &model,
                default_material,
                self.settings.cone_weight,
            )?;
        }
        Ok(asset)
    }
}

pub(super) enum LevelOutcome {
    Packed,
    Skipped,
}

pub(super) fn stream_index(value: usize) -> Result<u32, AssetProcessingError> {
    match u32::try_from(value) {
        Ok(index) => Ok(index),
        Err(_) => {
            log::error!("a stream index {value} does not fit in u32");
            Err(AssetProcessingError::Overflow)
        }
    }
}
