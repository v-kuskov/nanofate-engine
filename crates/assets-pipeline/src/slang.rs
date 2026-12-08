//! Compiles shader content into SPIR-V with Slang.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

use assets::ShaderAssetType;

use crate::AssetProcessingError;

/// Compiles `text` for `stage` with `defines` into a SPIR-V module.
///
/// # Errors
///
/// Returns [`AssetProcessingError::ToolNotPresent`] when the compiler cannot
/// run, and [`AssetProcessingError::InvalidContent`] when the compiler rejects
/// the text.
pub(crate) fn compile(
    text: &str,
    stage: ShaderAssetType,
    defines: &BTreeMap<String, Option<String>>,
) -> Result<Vec<u8>, AssetProcessingError> {
    compile_with("slangc", text, stage, defines)
}

fn compile_with(
    compiler: &str,
    text: &str,
    stage: ShaderAssetType,
    defines: &BTreeMap<String, Option<String>>,
) -> Result<Vec<u8>, AssetProcessingError> {
    let mut child = Command::new(compiler)
        .args(arguments(stage, defines))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| AssetProcessingError::ToolNotPresent)?;

    let mut stdin = child
        .stdin
        .take()
        .expect("the child standard input is piped");
    let source = text.to_owned();
    let writer = thread::spawn(move || stdin.write_all(source.as_bytes()));

    let output = child
        .wait_with_output()
        .map_err(|_| AssetProcessingError::ToolNotPresent)?;
    let _ = writer.join();

    if !output.status.success() {
        log::error!("{}", String::from_utf8_lossy(&output.stderr));
        return Err(AssetProcessingError::InvalidContent);
    }

    Ok(output.stdout)
}

fn arguments(stage: ShaderAssetType, defines: &BTreeMap<String, Option<String>>) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = [
        "-target",
        "spirv",
        "-profile",
        "spirv_1_5",
        "-lang",
        "slang",
        "-stage",
        slang_stage(stage),
        "-entry",
        "main",
        "-O2",
        "-warnings-as-errors",
        "all",
    ]
    .map(OsString::from)
    .to_vec();

    for (name, value) in defines {
        arguments.push(match value {
            Some(value) => OsString::from(format!("-D{name}={value}")),
            None => OsString::from(format!("-D{name}")),
        });
    }

    arguments.push(OsString::from("--"));
    arguments.push(OsString::from("-"));
    arguments
}

fn slang_stage(stage: ShaderAssetType) -> &'static str {
    match stage {
        ShaderAssetType::Vertex => "vertex",
        ShaderAssetType::Fragment => "fragment",
        ShaderAssetType::Task => "amplification",
        ShaderAssetType::Mesh => "mesh",
        ShaderAssetType::Compute => "compute",
        ShaderAssetType::RayGen => "raygeneration",
        ShaderAssetType::AnyHit => "anyhit",
        ShaderAssetType::ClosestHit => "closesthit",
        ShaderAssetType::Miss => "miss",
        ShaderAssetType::Intersection => "intersection",
        ShaderAssetType::Callable => "callable",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use assets::ShaderAssetType;

    use crate::AssetProcessingError;

    use super::compile_with;

    #[test]
    fn a_compiler_that_cannot_start_reports_a_missing_tool() {
        let error = compile_with(
            "slangc-that-cannot-exist",
            "float4 main() : SV_Target { return float4(1.0); }\n",
            ShaderAssetType::Fragment,
            &BTreeMap::new(),
        )
        .unwrap_err();

        assert!(matches!(error, AssetProcessingError::ToolNotPresent));
    }
}
