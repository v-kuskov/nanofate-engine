//! Compiles shader source into SPIR-V with Slang.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use assets::ShaderAssetType;
use thiserror::Error;

/// A reason the compiler produced no module.
#[derive(Debug, Error)]
#[error("{0}")]
pub struct SlangError(String);

fn arguments(
    source: &Path,
    stage: ShaderAssetType,
    defines: &BTreeMap<String, Option<String>>,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = [
        "-target",
        "spirv",
        "-profile",
        "spirv_1_5",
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
        arguments.push(OsString::from("-D"));
        arguments.push(match value {
            Some(value) => OsString::from(format!("{name}={value}")),
            None => OsString::from(name),
        });
    }

    arguments.push(source.as_os_str().to_owned());
    arguments
}

/// Compiles `source` for `stage` with `defines` into a SPIR-V module.
///
/// # Errors
///
/// Returns an error when a define has an empty name, when the compiler cannot
/// run, or when the compiler reports a diagnostic.
pub fn compile(
    source: &Path,
    stage: ShaderAssetType,
    defines: &BTreeMap<String, Option<String>>,
) -> Result<Vec<u8>, SlangError> {
    if defines.keys().any(String::is_empty) {
        return Err(SlangError("define name is empty".to_owned()));
    }

    let output = Command::new("slangc")
        .args(arguments(source, stage, defines))
        .output()
        .map_err(|error| SlangError(format!("failed to run slangc: {error}")))?;

    if output.status.success() {
        return Ok(output.stdout);
    }

    let diagnostic = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if diagnostic.is_empty() {
        return Err(SlangError(format!("slangc failed with {}", output.status)));
    }
    Err(SlangError(diagnostic))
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
    use std::ffi::OsString;
    use std::path::Path;

    use assets::ShaderAssetType;

    use super::arguments;

    #[test]
    fn compiler_arguments() {
        let defines: BTreeMap<String, Option<String>> = [
            ("A".to_owned(), None),
            ("B".to_owned(), Some("1".to_owned())),
        ]
        .into_iter()
        .collect();

        let arguments = arguments(
            Path::new("shaders/a.slang"),
            ShaderAssetType::Task,
            &defines,
        );

        let expected: Vec<OsString> = [
            "-target",
            "spirv",
            "-profile",
            "spirv_1_5",
            "-stage",
            "amplification",
            "-entry",
            "main",
            "-O2",
            "-warnings-as-errors",
            "all",
            "-D",
            "A",
            "-D",
            "B=1",
            "shaders/a.slang",
        ]
        .into_iter()
        .map(OsString::from)
        .collect();

        assert_eq!(arguments, expected);
    }
}
