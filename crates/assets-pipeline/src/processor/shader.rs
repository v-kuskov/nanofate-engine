//! Compiles shader content into shader assets.

use std::collections::BTreeMap;

use assets::{ShaderAsset, ShaderAssetType};

use crate::{AssetProcessingError, content::ShaderContent, dependency::DependencyContext, slang};

use super::ContentProcessor;
use super::settings::{FieldDefault, FieldDescriptor, FieldKind, SettingValue, SettingsError};

/// The names that a Content Config selects one [`ShaderAssetType`] by.
const STAGES: &[&str] = &[
    "vertex",
    "fragment",
    "task",
    "mesh",
    "compute",
    "ray_gen",
    "any_hit",
    "closest_hit",
    "miss",
    "intersection",
    "callable",
];

/// The Processor Settings of the shader processor.
///
/// The stage is required: the source does not carry it, so no default exists and
/// the settings of a shader that nothing gives a stage fail to build a processor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShaderSettings {
    /// The stage that the processor compiles for, or `None` when nothing set it.
    pub stage: Option<ShaderAssetType>,
    /// The named values that select one variant of the shader.
    pub defines: BTreeMap<String, Option<String>>,
}

impl ShaderSettings {
    /// The name that a Content Config selects the shader processor by.
    pub const NAME: &'static str = "shader";

    /// The key of the field that nothing defaults.
    pub(crate) const STAGE_KEY: &'static str = "stage";

    /// One descriptor per field, in the order that an editor draws them.
    pub const FIELDS: &'static [FieldDescriptor] = &[
        FieldDescriptor::new(Self::STAGE_KEY, FieldKind::Choice(STAGES), None),
        FieldDescriptor::new("defines", FieldKind::Table, Some(FieldDefault::Table)),
    ];

    /// Creates settings for `stage` with no defines.
    #[must_use]
    pub fn new(stage: ShaderAssetType) -> Self {
        Self {
            stage: Some(stage),
            defines: BTreeMap::new(),
        }
    }

    /// Applies one key of the Processor Settings.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::UnknownField`] when the settings hold no field
    /// of `key`, [`SettingsError::WrongKind`] when `value` is of another kind
    /// than the field holds, and [`SettingsError::UnknownChoice`] when a name is
    /// not one of the closed set of the field.
    pub fn apply(&mut self, key: &str, value: SettingValue) -> Result<(), SettingsError> {
        match key {
            "stage" => {
                self.stage = Some(match value.into_text(key)?.as_str() {
                    "vertex" => ShaderAssetType::Vertex,
                    "fragment" => ShaderAssetType::Fragment,
                    "task" => ShaderAssetType::Task,
                    "mesh" => ShaderAssetType::Mesh,
                    "compute" => ShaderAssetType::Compute,
                    "ray_gen" => ShaderAssetType::RayGen,
                    "any_hit" => ShaderAssetType::AnyHit,
                    "closest_hit" => ShaderAssetType::ClosestHit,
                    "miss" => ShaderAssetType::Miss,
                    "intersection" => ShaderAssetType::Intersection,
                    "callable" => ShaderAssetType::Callable,
                    other => {
                        return Err(SettingsError::unknown_choice(key, STAGES, other.to_owned()));
                    }
                });
            }
            "defines" => self.defines = value.into_table(key)?,
            _ => return Err(SettingsError::unknown(key)),
        }
        Ok(())
    }
}

/// Compiles shader content into the module its stage names.
#[derive(Debug)]
pub struct ShaderProcessor {
    stage: ShaderAssetType,
    defines: BTreeMap<String, Option<String>>,
}

impl ShaderProcessor {
    /// Creates a processor that compiles with `settings`.
    ///
    /// # Errors
    ///
    /// Returns [`SettingsError::MissingField`] when the settings name no stage.
    /// The source does not carry the stage, so no default exists for it.
    pub fn new(settings: ShaderSettings) -> Result<Self, SettingsError> {
        let stage = settings.stage.ok_or(SettingsError::MissingField {
            key: ShaderSettings::STAGE_KEY,
        })?;
        Ok(Self {
            stage,
            defines: settings.defines,
        })
    }
}

impl ContentProcessor<ShaderContent, ShaderAsset> for ShaderProcessor {
    /// Compiles `content` into a shader asset whose stage is the stage of this
    /// processor.
    ///
    /// # Errors
    ///
    /// Returns [`AssetProcessingError::Empty`] when the content is blank,
    /// [`AssetProcessingError::InvalidContent`] when the compiler rejects the
    /// shader, and [`AssetProcessingError::ToolNotPresent`] when the compiler
    /// cannot run.
    fn process(
        &self,
        content: ShaderContent,
        _dependencies: &mut DependencyContext,
    ) -> Result<ShaderAsset, AssetProcessingError> {
        let source = content.source();
        if source.trim().is_empty() {
            log::error!("the shader content is blank");
            return Err(AssetProcessingError::Empty);
        }

        Ok(ShaderAsset {
            stage: self.stage,
            bytecode: slang::compile(source, self.stage, &self.defines)?,
        })
    }
}
