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
    let mut child = Command::new("slangc")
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
    let written = writer
        .join()
        .expect("the writer thread does not panic")
        .is_ok();

    if !output.status.success() {
        log::error!("{}", String::from_utf8_lossy(&output.stderr));
        return Err(AssetProcessingError::InvalidContent);
    }

    if !written {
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
    use std::ffi::OsString;

    use assets::ShaderAssetType;

    use super::{arguments, slang_stage};

    #[test]
    fn stage_names_match_slang() {
        let names = [
            (ShaderAssetType::Vertex, "vertex"),
            (ShaderAssetType::Fragment, "fragment"),
            (ShaderAssetType::Task, "amplification"),
            (ShaderAssetType::Mesh, "mesh"),
            (ShaderAssetType::Compute, "compute"),
            (ShaderAssetType::RayGen, "raygeneration"),
            (ShaderAssetType::AnyHit, "anyhit"),
            (ShaderAssetType::ClosestHit, "closesthit"),
            (ShaderAssetType::Miss, "miss"),
            (ShaderAssetType::Intersection, "intersection"),
            (ShaderAssetType::Callable, "callable"),
        ];
        assert_eq!(names.len(), 11);

        for (stage, name) in names {
            assert_eq!(slang_stage(stage), name);
        }
    }

    #[test]
    fn arguments_name_the_stage_the_defines_and_standard_input() {
        let arguments = arguments(
            ShaderAssetType::Task,
            &BTreeMap::from([
                ("A".to_owned(), None),
                ("B".to_owned(), Some("1".to_owned())),
            ]),
        );

        assert_eq!(
            arguments,
            [
                "-target",
                "spirv",
                "-profile",
                "spirv_1_5",
                "-lang",
                "slang",
                "-stage",
                "amplification",
                "-entry",
                "main",
                "-O2",
                "-warnings-as-errors",
                "all",
                "-DA",
                "-DB=1",
                "--",
                "-",
            ]
            .map(OsString::from)
        );
    }
}
