// SPDX-License-Identifier: GPL-3.0-or-later

//! Compiles shader content into SPIR-V with Slang.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};

use assets::ShaderAssetType;

use crate::{AssetProcessingError, tool};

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
    let outcome = tool::run(
        OsStr::new("slangc"),
        &arguments(stage, defines),
        text.as_bytes(),
    )
    .ok_or(AssetProcessingError::ToolNotPresent)?;

    if !outcome.success {
        log::error!("{}", String::from_utf8_lossy(&outcome.stderr));
        return Err(AssetProcessingError::InvalidContent);
    }

    Ok(outcome.stdout)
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
