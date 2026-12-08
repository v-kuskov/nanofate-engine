//! Shader payloads.

use speedy::{Readable, Writable};
use uuid::uuid;

use crate::Asset;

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
