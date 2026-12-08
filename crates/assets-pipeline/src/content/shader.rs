use std::fs;
use std::path::{Path, PathBuf};

use assets::ShaderAssetId;

use crate::AssetImportError;

use super::{Content, ContentImporter};

/// Resolves shader source names against one source root on the real file
/// system.
#[derive(Debug, Clone)]
pub struct ShaderImporter {
    root: PathBuf,
}

impl ShaderImporter {
    /// Creates an importer that reads from `root`.
    ///
    /// # Panics
    ///
    /// Panics when `root` does not exist.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        let canonical = fs::canonicalize(&root).unwrap_or_else(|error| {
            panic!("shader source root {} is invalid: {error}", root.display())
        });
        Self { root: canonical }
    }
}

impl ContentImporter<ShaderSource> for ShaderImporter {
    type Id = ShaderAssetId;
    type Error = AssetImportError;

    /// Resolves the source that `id` names to a file inside the root.
    ///
    /// # Errors
    ///
    /// Returns [`AssetImportError::Shader`] when the source is missing, when it
    /// resolves outside the root, or when it is not a file.
    fn import(&self, id: &ShaderAssetId) -> Result<ShaderSource, AssetImportError> {
        let source = id.source().as_str();
        let relative = source.strip_prefix('/').unwrap_or(source);

        let path = fs::canonicalize(self.root.join(relative)).map_err(|error| {
            AssetImportError::Shader(format!("shader source {source} is missing: {error}"))
        })?;

        if !path.starts_with(&self.root) {
            return Err(AssetImportError::Shader(format!(
                "shader source {source} is outside the root {}",
                self.root.display()
            )));
        }

        if !path.is_file() {
            return Err(AssetImportError::Shader(format!(
                "shader source {source} is not a file"
            )));
        }

        Ok(ShaderSource {
            id: id.clone(),
            path,
        })
    }
}

/// One shader source file resolved inside the source root.
#[derive(Debug, Clone)]
pub struct ShaderSource {
    id: ShaderAssetId,
    path: PathBuf,
}

impl Content for ShaderSource {}

impl ShaderSource {
    /// Returns the identity of the module the source compiles into.
    #[must_use]
    pub fn id(&self) -> &ShaderAssetId {
        &self.id
    }

    /// Returns the resolved path of the source file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}
