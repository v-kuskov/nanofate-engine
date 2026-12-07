use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use assets::{AssetId, ShaderAssetId, ShaderAssetType};
use assets_pipeline::slang;
use vfs::{PathError, VfsPath};

fn id(source: &str, stage: ShaderAssetType, defines: &[(&str, Option<&str>)]) -> ShaderAssetId {
    let defines: BTreeMap<String, Option<String>> = defines
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.map(str::to_owned)))
        .collect();
    ShaderAssetId::new(VfsPath::new(source).unwrap(), stage, defines)
}

#[test]
fn identity_covers_name_stage_and_defines() {
    let plain = id("/shaders/a.slang", ShaderAssetType::Vertex, &[]);
    let other_source = id("/shaders/b.slang", ShaderAssetType::Vertex, &[]);
    let other_stage = id("/shaders/a.slang", ShaderAssetType::Fragment, &[]);
    let defined = id(
        "/shaders/a.slang",
        ShaderAssetType::Vertex,
        &[("A", Some("1"))],
    );

    assert_ne!(plain, other_source);
    assert_ne!(plain, other_stage);
    assert_ne!(plain, defined);

    let cache_ids: HashSet<_> = [
        plain.cache_id(),
        other_source.cache_id(),
        other_stage.cache_id(),
        defined.cache_id(),
    ]
    .into_iter()
    .collect();

    assert_eq!(cache_ids.len(), 4);
}

#[test]
fn source_name_rejects_host_paths() {
    let cases = [
        ("C:/a", PathError::NotAbsolute),
        ("\\a", PathError::NotAbsolute),
        ("/a/../b", PathError::ParentComponent),
        ("/a/./b", PathError::DotComponent),
        ("/a//b", PathError::EmptyComponent),
    ];

    for (path, expected) in cases {
        assert_eq!(VfsPath::new(path).unwrap_err(), expected, "{path}");
    }
}

#[test]
fn define_order_does_not_matter() {
    let forward = id(
        "/shaders/a.slang",
        ShaderAssetType::Compute,
        &[("A", Some("1")), ("B", None)],
    );
    let backward = id(
        "/shaders/a.slang",
        ShaderAssetType::Compute,
        &[("B", None), ("A", Some("1"))],
    );

    assert_eq!(forward, backward);
    assert_eq!(forward.cache_id(), backward.cache_id());
}

#[test]
fn compiler_arguments() {
    let defines: BTreeMap<String, Option<String>> = [
        ("A".to_owned(), None),
        ("B".to_owned(), Some("1".to_owned())),
    ]
    .into_iter()
    .collect();

    let arguments = slang::arguments(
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

#[test]
fn module_comes_from_stdout() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("main.slang");
    fs::write(
        &source,
        "[shader(\"fragment\")]\nfloat4 main() : SV_Target { return float4(0, 0, 0, 1); }\n",
    )
    .unwrap();

    let bytecode = slang::compile(&source, ShaderAssetType::Fragment, &BTreeMap::new()).unwrap();

    assert!(!bytecode.is_empty());
    assert!(!dir.path().join("-").exists());
}

#[test]
fn compile_error_reports_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("bad.slang");
    fs::write(
        &source,
        "[shader(\"compute\")] [numthreads(1,1,1)] void main() { float x = undefined_thing; }",
    )
    .unwrap();

    let error = slang::compile(&source, ShaderAssetType::Compute, &BTreeMap::new()).unwrap_err();

    assert!(error.to_string().contains("undefined_thing"), "{error}");
    assert!(!dir.path().join("bad.spv").exists());
}

#[test]
fn empty_define_is_rejected() {
    let defines: BTreeMap<String, Option<String>> = [(String::new(), Some("1".to_owned()))]
        .into_iter()
        .collect();

    let error = slang::compile(
        Path::new("shaders/missing.slang"),
        ShaderAssetType::Vertex,
        &defines,
    )
    .unwrap_err();

    assert!(
        error.to_string().contains("define name is empty"),
        "{error}"
    );
}
