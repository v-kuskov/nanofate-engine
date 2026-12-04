//! GLSL sources and the shaderc call that turns them into SPIR-V.

pub mod compute;
pub mod copy;
pub mod mesh;
pub mod raytracing;
pub mod render;

use shaderc::{CompileOptions, Compiler, EnvVersion, ShaderKind, TargetEnv};

/// Compiles the GLSL `source` of `stage` into SPIR-V for Vulkan 1.3.
///
/// # Panics
///
/// When `source` does not compile; the message names `name` and the shader compiler's report.
pub fn compile(source: &str, stage: ShaderKind, name: &str) -> Vec<u8> {
    let compiler = Compiler::new().expect("a shader compiler is created");
    let mut options = CompileOptions::new().expect("shader compiler options are created");
    options.set_target_env(TargetEnv::Vulkan, EnvVersion::Vulkan1_3 as u32);
    let artifact = compiler
        .compile_into_spirv(source, stage, name, "main", Some(&options))
        .unwrap_or_else(|error| panic!("the shader '{name}' compiles: {error}"));
    artifact.as_binary_u8().to_vec()
}
