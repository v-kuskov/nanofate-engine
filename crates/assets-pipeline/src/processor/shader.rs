//! Compiles shader sources into shader assets.

use assets::ShaderAsset;

use crate::{AssetPipelineError, content::ShaderSource, slang};

/// Processes one shader source into the module its identity names.
pub struct ShaderProcessor;

impl ShaderProcessor {
    /// Compiles `source` into a shader asset whose stage equals the stage of
    /// the source identity.
    ///
    /// # Errors
    ///
    /// Returns [`AssetPipelineError::Slang`] when the compiler reports a
    /// diagnostic.
    pub fn process(source: &ShaderSource) -> Result<ShaderAsset, AssetPipelineError> {
        let bytecode = slang::compile(source.path(), source.id().stage(), source.id().defines())?;
        Ok(ShaderAsset {
            stage: source.id().stage(),
            bytecode,
        })
    }
}
