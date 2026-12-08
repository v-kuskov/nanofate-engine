//! Compiles shader sources into shader assets.

use assets::ShaderAsset;

use crate::{AssetPipelineError, content::ShaderSource, slang};

use super::ContentProcessor;

/// Processes one shader source into the module its identity names.
pub struct ShaderProcessor;

impl ContentProcessor<ShaderSource, ShaderAsset> for ShaderProcessor {
    type Error = AssetPipelineError;

    /// Compiles `source` into a shader asset whose stage equals the stage of
    /// the source identity.
    ///
    /// # Errors
    ///
    /// Returns [`AssetPipelineError::Slang`] when the compiler reports a
    /// diagnostic.
    fn process(&self, source: ShaderSource) -> Result<ShaderAsset, AssetPipelineError> {
        let bytecode = slang::compile(source.path(), source.id().stage(), source.id().defines())?;
        Ok(ShaderAsset {
            stage: source.id().stage(),
            bytecode,
        })
    }
}
