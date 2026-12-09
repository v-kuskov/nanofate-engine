use std::sync::Arc;

use assets::{GeometryAsset, ImageAsset, file::AssetFile};
use assets_pipeline::{
    build::{AssetBuilder, BuildError, BuildReport},
    processor::ProcessorRegistry,
};
use image::{DynamicImage, ImageFormat, RgbaImage};
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

fn writable_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    builder.build()
}

fn save(vfs: &Vfs, path: &str, data: &[u8]) {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, data).unwrap();
}

fn build(vfs: &Vfs, content: &str, output: &str) -> Result<BuildReport, BuildError> {
    AssetBuilder::new(
        vfs,
        VfsPath::new(content).unwrap(),
        VfsPath::new(output).unwrap(),
        &ProcessorRegistry::new(),
    )
    .build()
}

fn asset_bytes(vfs: &Vfs, path: &str) -> Vec<u8> {
    vfs.load(&VfsPath::new(path).unwrap())
        .unwrap_or_else(|error| panic!("{path} does not load: {error}"))
        .to_vec()
}

fn decode<A: assets::Asset>(bytes: &[u8]) -> A {
    AssetFile::open(bytes)
        .expect("the file is an asset file")
        .decode(0)
        .expect("the main asset decodes")
}

fn triangle_gltf() -> String {
    let mut bin = Vec::new();
    for position in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        for component in position {
            bin.extend_from_slice(&component.to_le_bytes());
        }
    }
    let positions = bin.len();
    for index in [0u32, 1, 2] {
        bin.extend_from_slice(&index.to_le_bytes());
    }

    format!(
        concat!(
            r#"{{"asset":{{"version":"2.0"}},"#,
            r#""buffers":[{{"byteLength":{length},"uri":"data:application/octet-stream;base64,{encoded}"}}],"#,
            r#""bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{positions}}},"#,
            r#"{{"buffer":0,"byteOffset":{positions},"byteLength":12}}],"#,
            r#""accessors":["#,
            r#"{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0.0,0.0,0.0],"max":[1.0,1.0,0.0]}},"#,
            r#"{{"bufferView":1,"componentType":5125,"count":3,"type":"SCALAR"}}],"#,
            r#""meshes":[{{"name":"triangle","primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"#,
            r#""nodes":[{{"name":"root","mesh":0}}],"#,
            r#""scenes":[{{"nodes":[0]}}],"scene":0}}"#
        ),
        length = bin.len(),
        encoded = base64::encode(&bin),
        positions = positions,
    )
}

fn png() -> Vec<u8> {
    let image = RgbaImage::from_fn(4, 4, |x, y| {
        image::Rgba([(x * 64) as u8, (y * 64) as u8, 7, 255])
    });
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut data, ImageFormat::Png)
        .unwrap();
    data.into_inner()
}

#[test]
fn a_build_mirrors_one_source_into_one_asset_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());

    let report = build(&vfs, "/content", "/assets").unwrap();

    assert_eq!(report.written(), 1);
    assert_eq!(report.ignored(), 1, "the config file is no source");
    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 1, "one source gives one Main Asset");
    let asset: GeometryAsset = decode(&bytes);
    assert_eq!(asset.model_names, ["root"]);
}

#[test]
fn a_changed_setting_changes_the_written_payload() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.png", &png());

    build(&vfs, "/content", "/assets").unwrap();
    let plain = asset_bytes(&vfs, "/assets/foo/bar.asset");

    save(
        &vfs,
        "/content/assets.toml",
        br#"
version = 1

[default.image]
purpose = "normal"
mips = true
"#,
    );
    build(&vfs, "/content", "/assets").unwrap();
    let normal = asset_bytes(&vfs, "/assets/foo/bar.asset");

    assert_ne!(plain, normal, "a changed setting changes the bytes");
    let plain: ImageAsset = decode(&plain);
    let normal: ImageAsset = decode(&normal);
    assert_eq!(plain.mip_count(), 1);
    assert!(normal.mip_count() > 1, "the rule builds the Mip Levels");
    assert_ne!(plain.format(), normal.format(), "the rule sets the purpose");
}

#[test]
fn a_rule_with_build_false_writes_no_asset_file() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/content/assets.toml",
        br#"
version = 1

[[rule]]
match = "shared/**"
build = false
"#,
    );
    save(&vfs, "/content/shared/tex.png", &png());
    save(&vfs, "/content/foo/tex.png", &png());

    let report = build(&vfs, "/content", "/assets").unwrap();

    assert_eq!(report.written(), 1);
    assert!(
        vfs.load(&VfsPath::new("/assets/shared/tex.asset").unwrap())
            .is_err(),
        "a source that does not build writes no asset file"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/foo/tex.asset").unwrap())
            .is_ok()
    );
}
