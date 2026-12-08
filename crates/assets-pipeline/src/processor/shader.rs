//! Compiles shader content into shader assets.

use std::collections::BTreeMap;

use assets::{ShaderAsset, ShaderAssetType};

use crate::{AssetProcessingError, content::ShaderContent, slang};

use super::ContentProcessor;

/// Compiles shader content into the module its stage names.
pub struct ShaderProcessor {
    stage: ShaderAssetType,
    defines: BTreeMap<String, Option<String>>,
}

impl ShaderProcessor {
    /// Creates a processor that compiles for `stage` with no defines.
    #[must_use]
    pub fn new(stage: ShaderAssetType) -> Self {
        Self {
            stage,
            defines: BTreeMap::new(),
        }
    }

    /// Sets the defines that select one variant of the shader.
    #[must_use]
    pub fn with_defines(mut self, defines: BTreeMap<String, Option<String>>) -> Self {
        self.defines = defines;
        self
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
    fn process(&self, content: ShaderContent) -> Result<ShaderAsset, AssetProcessingError> {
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
