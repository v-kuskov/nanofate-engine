// SPDX-License-Identifier: GPL-3.0-or-later

//! Compiles shader content into shader assets.

use std::{collections::BTreeMap, sync::Arc};

use assets::file::Part;
use assets::{ShaderAsset, ShaderAssetType};

use crate::{
    AssetProcessingError,
    content::{ShaderContent, ShaderImporter},
    dependency::DependencyContext,
    slang,
};

use super::ContentProcessor;
use super::settings::{
    FieldDefault, FieldDescriptor, FieldKind, SettingField, SettingValue, SettingsError,
    choice_name, default_of, names_of, settings,
};
use super::{Pack, PartError, Processor, pack_content};

/// The names that a Bundle Config selects one [`ShaderAssetType`] by, with
/// the stage that each name selects.
const STAGES: [(&str, ShaderAssetType); 11] = [
    ("vertex", ShaderAssetType::Vertex),
    ("fragment", ShaderAssetType::Fragment),
    ("task", ShaderAssetType::Task),
    ("mesh", ShaderAssetType::Mesh),
    ("compute", ShaderAssetType::Compute),
    ("ray_gen", ShaderAssetType::RayGen),
    ("any_hit", ShaderAssetType::AnyHit),
    ("closest_hit", ShaderAssetType::ClosestHit),
    ("miss", ShaderAssetType::Miss),
    ("intersection", ShaderAssetType::Intersection),
    ("callable", ShaderAssetType::Callable),
];

/// The names of [`STAGES`], in their order.
const STAGE_NAMES: [&str; 11] = names_of(&STAGES);

settings! {
    /// The Processor Settings of the shader processor.
    ///
    /// The stage is required: the source does not carry it, so no default exists
    /// and the settings of a shader that nothing gives a stage fail to build a
    /// processor.
    #[derive(Debug, Clone, PartialEq, Eq)]
    ShaderSettings("shader") {
        /// The stage that the processor compiles for, or `None` when nothing set it.
        stage: choice { STAGE_NAMES } as ShaderAssetType = required,
        /// The named values that select one variant of the shader.
        defines: table = {},
    }
}

impl SettingField for ShaderAssetType {
    fn from_value(field: &FieldDescriptor, value: SettingValue) -> Result<Self, SettingsError> {
        field.choice(value, &STAGES)
    }

    fn canonical(&self) -> String {
        choice_name(&STAGES, self)
    }
}

impl ShaderSettings {
    /// The key of the field that nothing defaults.
    pub(crate) const STAGE_KEY: &'static str = "stage";

    /// Creates settings for `stage` with no defines.
    #[must_use]
    pub fn new(stage: ShaderAssetType) -> Self {
        Self {
            stage: Some(stage),
            defines: BTreeMap::new(),
        }
    }
}

/// Imports the source that `pack` names, and compiles its Shader Content into
/// the part of a Bundle that holds it.
pub(crate) fn part(
    processor: &Processor,
    pack: Pack<'_>,
    dependencies: &mut DependencyContext,
) -> Result<Part, PartError> {
    let Processor::Shader(processor) = processor else {
        unreachable!("the shader entry holds a shader processor")
    };
    pack_content(
        &ShaderImporter::new(pack.vfs),
        pack,
        |content, dependencies| processor.process(content, dependencies),
        dependencies,
    )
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
        content: Arc<ShaderContent>,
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
