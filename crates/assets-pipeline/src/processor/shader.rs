// SPDX-License-Identifier: GPL-3.0-or-later

//! Compiles shader content into shader assets.

use std::{collections::BTreeMap, sync::Arc};

use assets::{ShaderAsset, ShaderAssetType};

use crate::{AssetProcessingError, content::ShaderContent, dependency::DependencyContext, slang};

use super::ContentProcessor;
use super::settings::{
    FieldDescriptor, FieldKind, SettingField, SettingValue, SettingsError, choice_name, names_of,
    settings,
};

/// The names that a Root Declaration selects one [`ShaderAssetType`] by, with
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
    #[derive(Debug, Clone, PartialEq, Eq)]
    ShaderSettings("shader") {
        /// The stage that the processor compiles for.
        stage: choice { STAGE_NAMES } as ShaderAssetType,
        /// The named values that select one variant of the shader.
        defines: table,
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

/// Compiles shader content into the module its stage names.
#[derive(Debug, Clone)]
pub struct ShaderProcessor {
    stage: ShaderAssetType,
    defines: BTreeMap<String, Option<String>>,
}

impl ShaderProcessor {
    /// Creates a processor that compiles with `settings`.
    #[must_use]
    pub fn new(settings: ShaderSettings) -> Self {
        Self {
            stage: settings.stage,
            defines: settings.defines,
        }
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
