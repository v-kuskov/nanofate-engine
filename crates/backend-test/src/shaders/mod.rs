// SPDX-License-Identifier: GPL-3.0-or-later

//! Slang sources and the compiler call that turns them into SPIR-V.

pub mod compute;
pub mod copy;
pub mod mesh;
pub mod raytracing;
pub mod render;
pub mod texture;

use std::io::Write as _;
use std::process::{Command, Stdio};

/// The shader stage a source is compiled for.
#[derive(Clone, Copy)]
pub enum Stage {
    /// Vertex shading.
    Vertex,
    /// Fragment shading.
    Fragment,
    /// Compute shading.
    Compute,
    /// Task shading.
    Task,
    /// Mesh shading.
    Mesh,
    /// The entry point of a ray generation group.
    RayGeneration,
    /// A ray that found no hit.
    Miss,
    /// A ray that hit a triangle.
    ClosestHit,
    /// A ray that hit an axis aligned bounding box.
    Intersection,
}

impl Stage {
    fn name(self) -> &'static str {
        match self {
            Self::Vertex => "vertex",
            Self::Fragment => "fragment",
            Self::Compute => "compute",
            Self::Task => "amplification",
            Self::Mesh => "mesh",
            Self::RayGeneration => "raygeneration",
            Self::Miss => "miss",
            Self::ClosestHit => "closesthit",
            Self::Intersection => "intersection",
        }
    }
}

/// The Vulkan version the shader compiler targets, and with it the SPIR-V version it emits.
#[derive(Clone, Copy)]
pub enum Target {
    /// Vulkan 1.3, SPIR-V 1.6.
    Vulkan13,
    /// Vulkan 1.2, SPIR-V 1.5.
    ///
    /// Mesh and task shaders need it: SPIR-V 1.6 lets a compiler state their
    /// workgroup size as `OpExecutionModeId LocalSizeId`, which the reflection
    /// library cannot read.
    Vulkan12,
}

impl Target {
    fn profile(self) -> &'static str {
        match self {
            Self::Vulkan13 => "spirv_1_6",
            Self::Vulkan12 => "spirv_1_5",
        }
    }
}

/// Compiles the Slang `source` of `stage` into SPIR-V for Vulkan 1.3.
///
/// # Panics
///
/// When `source` does not compile; the message names `name` and the shader compiler's report.
pub fn compile(source: &str, stage: Stage, name: &str) -> Vec<u8> {
    compile_for(source, stage, name, Target::Vulkan13)
}

/// Compiles the Slang `source` of `stage` into SPIR-V for `target`.
///
/// Bindings are preserved as declared: a binding the shader does not read still reaches the
/// module, so the Resource Table the shader declares at set 0 is reflected even when the
/// shader never samples it.
///
/// # Panics
///
/// When `source` does not compile; the message names `name` and the shader compiler's report.
pub fn compile_for(source: &str, stage: Stage, name: &str, target: Target) -> Vec<u8> {
    let mut child = Command::new("slangc")
        .args([
            "-target",
            "spirv",
            "-profile",
            target.profile(),
            "-lang",
            "slang",
            "-stage",
            stage.name(),
            "-entry",
            "main",
            "-O0",
            "-preserve-params",
            "-o",
            "-",
            "--",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the shader compiler runs");
    let mut stdin = child
        .stdin
        .take()
        .expect("the shader compiler reads its source");
    stdin
        .write_all(source.as_bytes())
        .expect("the shader source is written");
    drop(stdin);
    let output = child
        .wait_with_output()
        .expect("the shader compiler finishes");
    assert!(
        output.status.success(),
        "the shader '{name}' compiles: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}
