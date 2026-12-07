//! Shader payloads.

use std::collections::BTreeMap;

use speedy::{Readable, Writable};
use uuid::uuid;
use vfs::VfsPath;

use crate::{Asset, AssetId};

/// The stage a shader module runs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Readable, Writable)]
pub enum ShaderAssetType {
    /// Vertex stage.
    Vertex,
    /// Fragment stage.
    Fragment,
    /// Task stage of a mesh pipeline.
    Task,
    /// Mesh stage of a mesh pipeline.
    Mesh,
    /// Compute stage.
    Compute,
    /// Ray generation stage.
    RayGen,
    /// Any-hit stage.
    AnyHit,
    /// Closest-hit stage.
    ClosestHit,
    /// Miss stage.
    Miss,
    /// Intersection stage.
    Intersection,
    /// Callable stage.
    Callable,
}

/// One compiled shader module.
#[derive(Debug, Readable, Writable)]
pub struct ShaderAsset {
    /// Stage the module runs in.
    pub stage: ShaderAssetType,
    /// SPIR-V module.
    pub bytecode: Vec<u8>,
}

impl Asset for ShaderAsset {
    const EXTENSION: &'static str = "shader";

    const TYPE: uuid::Uuid = uuid!("0f4c026f-e30b-420a-a0de-eec1cf64e698");

    const VERSION: u32 = 1;
}

/// Identifies one compiled shader module.
///
/// The source is relative to the source root, and the defines are ordered by
/// name, so the same source, stage, and defines always name one module.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShaderAssetId {
    source: VfsPath,
    stage: ShaderAssetType,
    defines: BTreeMap<String, Option<String>>,
}

impl ShaderAssetId {
    /// Names the module that `source` compiled for `stage` with `defines`
    /// produces.
    #[must_use]
    pub fn new(
        source: VfsPath,
        stage: ShaderAssetType,
        defines: BTreeMap<String, Option<String>>,
    ) -> Self {
        Self {
            source,
            stage,
            defines,
        }
    }

    /// Returns the source file, relative to the source root.
    #[must_use]
    pub fn source(&self) -> &VfsPath {
        &self.source
    }

    /// Returns the stage the module runs in.
    #[must_use]
    pub fn stage(&self) -> ShaderAssetType {
        self.stage
    }

    /// Returns the defines the compiler receives, ordered by name.
    ///
    /// A define with no value is defined with the value `1`.
    #[must_use]
    pub fn defines(&self) -> &BTreeMap<String, Option<String>> {
        &self.defines
    }
}

impl AssetId<ShaderAsset> for ShaderAssetId {}
