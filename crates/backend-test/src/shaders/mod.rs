//! GLSL sources and the shaderc call that turns them into SPIR-V.

pub mod compute;
pub mod copy;
pub mod mesh;
pub mod raytracing;
pub mod render;

use shaderc::{CompileOptions, Compiler, EnvVersion, ShaderKind, TargetEnv};

/// The Vulkan version the shader compiler targets, and with it the SPIR-V version it emits.
#[derive(Clone, Copy)]
pub enum Target {
    /// Vulkan 1.3, SPIR-V 1.6.
    Vulkan13,
    /// Vulkan 1.2, SPIR-V 1.5.
    ///
    /// Mesh and task shaders need it: SPIR-V 1.6 states their workgroup size as
    /// `OpExecutionModeId LocalSizeId`, which the reflection library cannot read.
    Vulkan12,
}

impl Target {
    fn env(self) -> EnvVersion {
        match self {
            Self::Vulkan13 => EnvVersion::Vulkan1_3,
            Self::Vulkan12 => EnvVersion::Vulkan1_2,
        }
    }
}

/// Compiles the GLSL `source` of `stage` into SPIR-V for Vulkan 1.3.
///
/// # Panics
///
/// When `source` does not compile; the message names `name` and the shader compiler's report.
pub fn compile(source: &str, stage: ShaderKind, name: &str) -> Vec<u8> {
    compile_for(source, stage, name, Target::Vulkan13)
}

/// Compiles the GLSL `source` of `stage` into SPIR-V for `target`.
///
/// # Panics
///
/// When `source` does not compile; the message names `name` and the shader compiler's report.
pub fn compile_for(source: &str, stage: ShaderKind, name: &str, target: Target) -> Vec<u8> {
    let compiler = Compiler::new().expect("a shader compiler is created");
    let mut options = CompileOptions::new().expect("shader compiler options are created");
    options.set_target_env(TargetEnv::Vulkan, target.env() as u32);
    let artifact = compiler
        .compile_into_spirv(source, stage, name, "main", Some(&options))
        .unwrap_or_else(|error| panic!("the shader '{name}' compiles: {error}"));
    artifact.as_binary_u8().to_vec()
}
