use std::collections::{BTreeMap, HashSet};

use assets::{AssetId, ShaderAssetId, ShaderAssetType};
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
