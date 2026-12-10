use std::{
    collections::BTreeMap,
    io,
    num::NonZeroUsize,
    sync::{Arc, Mutex},
};

use assets::{AssetRef, ImageAsset, ModelAsset, ModelCollectionAsset, Resolved, file::AssetFile};
use assets_pipeline::{
    AssetProcessingError,
    cook::{AssetCooker, CookError},
    dependency::DependencyError,
    processor::ProcessorRegistry,
};
use bytes::Bytes;
use image::{DynamicImage, ImageFormat, RgbaImage};
use speedy::Writable;
use vfs::{DirEntry, MemorySource, Mount, MountPoint, RelPath, Source, Vfs, VfsPath};

fn writable_vfs() -> Arc<Vfs> {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    Arc::new(builder.build())
}

fn save(vfs: &Vfs, path: &str, data: &[u8]) {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, data).unwrap();
}

/// A source that lists `extra` entries in the `content` directory beside the
/// files it holds.
///
/// The memory source refuses a name that a virtual path cannot hold, so a test
/// that needs such a name lists the entry itself.
struct OverlaySource {
    inner: MemorySource,
    extra: Vec<DirEntry>,
}

impl OverlaySource {
    fn new(extra: Vec<DirEntry>) -> Self {
        Self {
            inner: MemorySource::new(),
            extra,
        }
    }
}

impl Source for OverlaySource {
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        self.inner.read(path)
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        let mut entries = self.inner.read_dir(path)?;
        if path.as_str() == "content" {
            entries.extend(self.extra.iter().cloned());
        }
        Ok(entries)
    }

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        self.inner.write(path, data)
    }

    fn remove(&self, path: &RelPath<'_>) -> io::Result<()> {
        self.inner.remove(path)
    }
}

/// The operation that a [RefusingSource] refuses.
enum Refusal {
    /// The source refuses the removal of one file, named by its virtual path
    /// without the leading slash.
    Remove(String),
    /// The source refuses the listing of one directory, named the same way.
    List(String),
}

/// A source that refuses one operation and passes every other one on.
struct RefusingSource {
    inner: MemorySource,
    refusal: Refusal,
}

impl Source for RefusingSource {
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        self.inner.read(path)
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        if let Refusal::List(frozen) = &self.refusal
            && path.as_str() == frozen
        {
            return Err(io::Error::other("the directory does not list"));
        }
        self.inner.read_dir(path)
    }

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        self.inner.write(path, data)
    }

    fn remove(&self, path: &RelPath<'_>) -> io::Result<()> {
        if let Refusal::Remove(frozen) = &self.refusal
            && path.as_str() == frozen
        {
            return Err(io::Error::other("the file does not remove"));
        }
        self.inner.remove(path)
    }
}

/// A VFS whose root is a source that refuses `refusal`.
fn refusing_vfs(refusal: Refusal) -> Arc<Vfs> {
    let source = Arc::new(RefusingSource {
        inner: MemorySource::new(),
        refusal,
    });
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    Arc::new(builder.build())
}

/// A VFS whose root is `source`.
fn overlay_vfs(source: Arc<OverlaySource>) -> Arc<Vfs> {
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    Arc::new(builder.build())
}

fn cook(vfs: &Arc<Vfs>, content: &str, output: &str) -> Result<(), CookError> {
    AssetCooker::new(
        Arc::clone(vfs),
        VfsPath::new(content).unwrap(),
        VfsPath::new(output).unwrap(),
        Arc::new(ProcessorRegistry::new()),
    )
    .cook()
}

fn cook_with(
    vfs: &Arc<Vfs>,
    content: &str,
    output: &str,
    workers: NonZeroUsize,
) -> Result<(), CookError> {
    AssetCooker::with_workers(
        Arc::clone(vfs),
        VfsPath::new(content).unwrap(),
        VfsPath::new(output).unwrap(),
        Arc::new(ProcessorRegistry::new()),
        workers,
    )
    .cook()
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

/// Returns the ref that a material holds in one of its texture slots.
fn held<A: assets::Asset>(slot: &Option<AssetRef<A>>) -> AssetRef<A> {
    slot.clone().expect("the material holds the ref")
}

/// Decodes the Subasset that `reference` reaches in the file that `bytes` hold.
fn resolve<A: assets::Asset>(bytes: &[u8], reference: &AssetRef<A>) -> A {
    let file = AssetFile::open(bytes).expect("the file is an asset file");
    match reference
        .resolve(&file)
        .expect("the ref reaches its target")
    {
        Resolved::Subasset(asset) => asset,
        Resolved::File(path) => panic!("the ref reaches {path} and not a Subasset"),
    }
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

/// A glTF whose default scene holds two roots: a group of two detail levels
/// and a second root of its own.
fn scene_gltf() -> Vec<u8> {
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

    let json = format!(
        concat!(
            r#"{{"asset":{{"version":"2.0"}},"#,
            r#""buffers":[{{"byteLength":{length},"uri":"data:application/octet-stream;base64,{encoded}"}}],"#,
            r#""bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{positions}}},"#,
            r#"{{"buffer":0,"byteOffset":{positions},"byteLength":12}}],"#,
            r#""accessors":["#,
            r#"{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0.0,0.0,0.0],"max":[1.0,1.0,0.0]}},"#,
            r#"{{"bufferView":1,"componentType":5125,"count":3,"type":"SCALAR"}}],"#,
            r#""meshes":[{{"name":"triangle","primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"#,
            r#""nodes":[{{"name":"group","children":[1,2]}},"#,
            r#"{{"name":"part-50","mesh":0}},{{"name":"part","mesh":0}},"#,
            r#"{{"name":"extra","mesh":0,"translation":[2.0,0.0,0.0]}}],"#,
            r#""scenes":[{{"nodes":[0,3]}}],"scene":0}}"#
        ),
        length = bin.len(),
        encoded = base64::encode(&bin),
        positions = positions,
    );
    glb_container(&json, &bin)
}

/// The Asset File that the cook of [`scene_gltf`] writes: one Model Asset, at
/// format version 3, whose Main Asset holds the Model payload of the whole
/// scene.
const SCENE_ASSET: &[u8] = include_bytes!("gold/models-scene.asset");

#[test]
fn cooking_a_scene_keeps_the_asset_file_bytes() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/models/scene.gltf", &scene_gltf());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/models/scene.asset");

    match bytes
        .iter()
        .zip(SCENE_ASSET)
        .position(|(byte, gold)| byte != gold)
    {
        Some(position) => panic!(
            "the Asset File differs from the gold one at byte {position}: {} bytes against {}",
            bytes.len(),
            SCENE_ASSET.len()
        ),
        None => assert_eq!(
            bytes.len(),
            SCENE_ASSET.len(),
            "the Asset File is a prefix of the gold one"
        ),
    }
}

/// The Content Config that cooks one named root of a glTF into one Model
/// Asset.
const ROOT_CONFIG: &str = r#"version = 1

[[rule]]
match = "**/*.gltf"
root = "extra"
"#;

#[test]
fn a_root_setting_cooks_one_root_of_a_scene() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", ROOT_CONFIG.as_bytes());
    save(&vfs, "/content/models/scene.gltf", &scene_gltf());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/models/scene.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 1, "the Model holds no Subasset");
    let model: ModelAsset = decode(&bytes);
    assert_eq!(
        model.node_names,
        vec!["extra"],
        "the other root of the scene is not cooked"
    );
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

/// A 2x2 PNG of one color.
fn colored_png(color: [u8; 4]) -> Vec<u8> {
    let image = RgbaImage::from_fn(2, 2, |_, _| image::Rgba(color));
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut data, ImageFormat::Png)
        .unwrap();
    data.into_inner()
}

fn glb_container(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut json = json.as_bytes().to_vec();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut bin = bin.to_vec();
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let has_bin = !bin.is_empty();

    let total = 12 + 8 + json.len() + if has_bin { 8 + bin.len() } else { 0 };
    let mut data = Vec::with_capacity(total);
    data.extend_from_slice(b"glTF");
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(&(total as u32).to_le_bytes());
    data.extend_from_slice(&(json.len() as u32).to_le_bytes());
    data.extend_from_slice(b"JSON");
    data.extend_from_slice(&json);
    if has_bin {
        data.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        data.extend_from_slice(b"BIN\0");
        data.extend_from_slice(&bin);
    }
    data
}

/// A glTF with one triangle whose materials name the images of `images`.
///
/// An image with `Some(uri)` is a separate file, and one with `None` lies in
/// the buffer of the glTF. Each material names the base-color image and the
/// normal image that it draws with.
fn textured_glb(
    images: &[(&str, Option<&str>, Vec<u8>)],
    materials: &[(Option<usize>, Option<usize>)],
) -> Vec<u8> {
    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut entries = Vec::new();
    for (name, uri, data) in images {
        let entry = match uri {
            Some(uri) => format!(r#"{{"name":"{name}","uri":"{uri}"}}"#),
            None => {
                let offset = bin.len();
                bin.extend_from_slice(data);
                while !bin.len().is_multiple_of(4) {
                    bin.push(0);
                }
                views.push(format!(
                    r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{}}}"#,
                    data.len()
                ));
                format!(
                    r#"{{"name":"{name}","bufferView":{},"mimeType":"image/png"}}"#,
                    views.len() - 1
                )
            }
        };
        entries.push(entry);
    }

    let position_offset = bin.len();
    for position in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        for component in position {
            bin.extend_from_slice(&component.to_le_bytes());
        }
    }
    let position_view = views.len();
    views.push(format!(
        r#"{{"buffer":0,"byteOffset":{position_offset},"byteLength":36}}"#
    ));
    let index_offset = bin.len();
    for index in [0u32, 1, 2] {
        bin.extend_from_slice(&index.to_le_bytes());
    }
    let index_view = views.len();
    views.push(format!(
        r#"{{"buffer":0,"byteOffset":{index_offset},"byteLength":12}}"#
    ));

    let textures = (0..images.len())
        .map(|source| format!(r#"{{"source":{source}}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let materials = materials
        .iter()
        .enumerate()
        .map(|(number, (base, normal))| {
            let base = base.map_or_else(String::new, |image| {
                format!(r#""baseColorTexture":{{"index":{image}}},"#)
            });
            let normal = normal.map_or_else(String::new, |image| {
                format!(r#","normalTexture":{{"index":{image}}}"#)
            });
            format!(
                r#"{{"name":"m{number}","pbrMetallicRoughness":{{{base}"metallicFactor":1.0,"roughnessFactor":1.0}}{normal}}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");

    let json = format!(
        concat!(
            r#"{{"asset":{{"version":"2.0"}},"#,
            r#""buffers":[{{"byteLength":{length}}}],"#,
            r#""bufferViews":[{views}],"#,
            r#""accessors":["#,
            r#"{{"bufferView":{position_view},"componentType":5126,"count":3,"type":"VEC3","min":[0.0,0.0,0.0],"max":[1.0,1.0,0.0]}},"#,
            r#"{{"bufferView":{index_view},"componentType":5125,"count":3,"type":"SCALAR"}}],"#,
            r#""images":[{images}],"#,
            r#""textures":[{textures}],"#,
            r#""materials":[{materials}],"#,
            r#""meshes":[{{"name":"triangle","primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":0}}]}}],"#,
            r#""nodes":[{{"name":"root","mesh":0}}],"#,
            r#""scenes":[{{"nodes":[0]}}],"scene":0}}"#
        ),
        length = bin.len(),
        views = views.join(","),
        position_view = position_view,
        index_view = index_view,
        images = entries.join(","),
        textures = textures,
        materials = materials,
    );
    glb_container(&json, &bin)
}

#[test]
fn a_gltf_that_names_three_textures_writes_one_file_with_four_entries() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    let gltf = textured_glb(
        &[
            ("albedo", None, colored_png([255, 0, 0, 255])),
            ("rough", None, colored_png([0, 255, 0, 255])),
            ("paint", None, colored_png([0, 0, 255, 255])),
        ],
        &[(Some(0), None), (Some(1), None), (Some(2), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").unwrap();

    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 4, "the Main Asset and three Subassets");
    let geometry: ModelAsset = decode(&bytes);
    let mut identities = geometry
        .materials
        .iter()
        .map(|material| {
            let reference = held(&material.base_color_map);
            let _: ImageAsset = resolve(&bytes, &reference);
            reference.identity().expect("the ref names a Subasset")
        })
        .collect::<Vec<_>>();
    identities.sort();
    identities.dedup();
    assert_eq!(identities.len(), 3, "three textures give three Subassets");
}

#[test]
fn two_materials_that_share_one_image_share_one_subasset() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    let gltf = textured_glb(
        &[("shared", None, colored_png([1, 2, 3, 255]))],
        &[(Some(0), None), (Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").unwrap();

    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 2, "one image gives one Subasset");
    let geometry: ModelAsset = decode(&bytes);
    assert_eq!(
        geometry.materials[0].base_color_map, geometry.materials[1].base_color_map,
        "one image gives one Subasset"
    );
    let _: ImageAsset = resolve(&bytes, &held(&geometry.materials[0].base_color_map));
}

#[test]
fn two_images_that_share_one_name_give_two_subassets() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    let gltf = textured_glb(
        &[
            ("shared", None, colored_png([255, 0, 0, 255])),
            ("shared", None, colored_png([0, 0, 255, 255])),
        ],
        &[(Some(0), None), (Some(1), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").unwrap();

    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(
        file.len(),
        3,
        "two images give two Subassets, even when they share one name"
    );
    let geometry: ModelAsset = decode(&bytes);
    assert_ne!(
        geometry.materials[0].base_color_map, geometry.materials[1].base_color_map,
        "one name is not one image"
    );
}

#[test]
fn two_images_with_one_blob_share_one_subasset() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    let same = colored_png([7, 8, 9, 255]);
    let gltf = textured_glb(
        &[("one", None, same.clone()), ("two", None, same)],
        &[(Some(0), None), (Some(1), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").unwrap();

    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 2, "one blob gives one Subasset");
    let geometry: ModelAsset = decode(&bytes);
    assert_eq!(
        geometry.materials[0].base_color_map, geometry.materials[1].base_color_map,
        "one blob gives one Subasset"
    );
}

#[test]
fn one_image_with_two_purposes_gives_two_subassets() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    let gltf = textured_glb(
        &[("shared", None, colored_png([4, 5, 6, 255]))],
        &[(Some(0), None), (None, Some(0))],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").unwrap();

    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 3, "two settings give two Subassets");
    let geometry: ModelAsset = decode(&bytes);
    let color: ImageAsset = resolve(&bytes, &held(&geometry.materials[0].base_color_map));
    let normal: ImageAsset = resolve(&bytes, &held(&geometry.materials[1].normal_map));
    assert_ne!(
        color.format(),
        normal.format(),
        "the normal slot reads the image with the purpose of its slot"
    );
}

#[test]
fn a_model_that_reads_a_texture_file_packs_that_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/tex.png", &colored_png([7, 8, 9, 255]));
    let gltf = textured_glb(&[("tex", Some("tex.png"), Vec::new())], &[(Some(0), None)]);
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").unwrap();

    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(
        file.len(),
        2,
        "the Model and the texture that it reads are one file"
    );
    let geometry: ModelAsset = decode(&bytes);
    let _: ImageAsset = resolve(&bytes, &held(&geometry.materials[0].base_color_map));
    let _: ImageAsset = decode(&asset_bytes(&vfs, "/assets/foo/tex.asset"));
}

#[test]
fn a_material_map_of_a_file_is_read_with_the_purpose_of_its_slot() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/tex.png", &colored_png([7, 8, 9, 255]));
    let gltf = textured_glb(
        &[("tex", Some("tex.png"), Vec::new())],
        &[(Some(0), Some(0)), (Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    let own: ImageAsset = decode(&asset_bytes(&vfs, "/assets/foo/tex.asset"));
    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).expect("the file is an asset file");
    assert_eq!(
        file.len(),
        3,
        "one source read with two purposes gives two entries"
    );
    let geometry: ModelAsset = decode(&bytes);
    let base = resolve(&bytes, &held(&geometry.materials[0].base_color_map));
    let normal: ImageAsset = resolve(&bytes, &held(&geometry.materials[0].normal_map));
    assert_eq!(
        geometry.materials[1].base_color_map, geometry.materials[0].base_color_map,
        "one purpose twice gives the same ref"
    );
    assert_eq!(
        base.format(),
        own.format(),
        "the base color slot reads the image with the purpose of its own file"
    );
    assert_ne!(
        normal.format(),
        own.format(),
        "the normal slot reads the image with the purpose of its slot"
    );
}

#[test]
fn a_reference_outside_the_content_root_fails() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    let gltf = textured_glb(
        &[("tex", Some("../../outside/tex.png"), Vec::new())],
        &[(Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    let error = cook(&vfs, "/content", "/assets").expect_err("the reference leaves the root");

    assert!(
        matches!(
            error,
            CookError::Process {
                error: AssetProcessingError::Dependency(DependencyError::Outside { .. }),
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_reference_that_cooks_another_type_fails() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/other.gltf", triangle_gltf().as_bytes());
    let gltf = textured_glb(
        &[("tex", Some("other.gltf"), Vec::new())],
        &[(Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    let error = cook(&vfs, "/content", "/assets").expect_err("the reference is no image");

    assert!(
        matches!(
            error,
            CookError::Process {
                error: AssetProcessingError::Dependency(DependencyError::Type {
                    expected: "image",
                    found: "model",
                    ..
                }),
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_cook_mirrors_one_source_into_one_asset_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());

    cook(&vfs, "/content", "/assets").unwrap();

    assert!(
        vfs.load(&VfsPath::new("/assets/assets.asset").unwrap())
            .is_err(),
        "the config file is no source"
    );
    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 1, "one source gives one Main Asset");
    let asset: ModelAsset = decode(&bytes);
    assert_eq!(asset.node_names[0], "__ROOT__");
}

#[test]
fn a_changed_setting_changes_the_written_payload() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.png", &png());

    cook(&vfs, "/content", "/assets").unwrap();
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
    cook(&vfs, "/content", "/assets").unwrap();
    let normal = asset_bytes(&vfs, "/assets/foo/bar.asset");

    assert_ne!(plain, normal, "a changed setting changes the bytes");
    let plain: ImageAsset = decode(&plain);
    let normal: ImageAsset = decode(&normal);
    assert_eq!(plain.mip_count(), 1);
    assert!(normal.mip_count() > 1, "the rule builds the Mip Levels");
    assert_ne!(plain.format(), normal.format(), "the rule sets the purpose");
}

#[test]
fn a_rule_with_cook_false_writes_no_asset_file() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/content/assets.toml",
        br#"
version = 1

[[rule]]
match = "shared/**"
cook = false
"#,
    );
    save(&vfs, "/content/shared/tex.png", &png());
    save(&vfs, "/content/foo/tex.png", &png());

    cook(&vfs, "/content", "/assets").unwrap();

    assert!(
        vfs.load(&VfsPath::new("/assets/shared/tex.asset").unwrap())
            .is_err(),
        "a source that does not cook writes no asset file"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/foo/tex.asset").unwrap())
            .is_ok()
    );
}

#[test]
fn a_material_refs_a_subasset_for_an_image_that_cooks_no_file() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/content/assets.toml",
        br#"
version = 1

[[rule]]
match = "shared/**"
cook = false
"#,
    );
    save(
        &vfs,
        "/content/shared/tex.png",
        &colored_png([7, 8, 9, 255]),
    );
    let gltf = textured_glb(
        &[("tex", Some("../shared/tex.png"), Vec::new())],
        &[(Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").unwrap();

    assert!(
        vfs.load(&VfsPath::new("/assets/shared/tex.asset").unwrap())
            .is_err(),
        "a source that cooks no file writes none"
    );
    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 2, "the embedded image is one Subasset");
    let geometry: ModelAsset = decode(&bytes);
    let embedded: ImageAsset = resolve(&bytes, &held(&geometry.materials[0].base_color_map));

    save(&vfs, "/content/assets.toml", b"version = 1");
    cook(&vfs, "/content", "/assets/own").unwrap();
    let own: ImageAsset = decode(&asset_bytes(&vfs, "/assets/own/shared/tex.asset"));
    assert_eq!(
        embedded.write_to_vec().unwrap(),
        own.write_to_vec().unwrap(),
        "the Subasset holds the payload that the own asset file holds"
    );
}

#[test]
fn two_materials_that_share_a_source_that_cooks_no_file_share_one_subasset() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/content/assets.toml",
        br#"
version = 1

[[rule]]
match = "shared/**"
cook = false
"#,
    );
    save(
        &vfs,
        "/content/shared/tex.png",
        &colored_png([3, 2, 1, 255]),
    );
    let gltf = textured_glb(
        &[("tex", Some("../shared/tex.png"), Vec::new())],
        &[(Some(0), None), (Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").unwrap();

    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 2, "one source gives one Subasset");
    let geometry: ModelAsset = decode(&bytes);
    assert_eq!(
        geometry.materials[0].base_color_map, geometry.materials[1].base_color_map,
        "one source gives one Subasset"
    );
}

#[test]
fn a_reference_that_no_config_resolves_fails() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/content/assets.toml",
        br#"
version = 1

[[rule]]
match = "shared/**"
cook = false
"#,
    );
    save(&vfs, "/content/shared/tex.xyz", b"no processor reads this");
    let gltf = textured_glb(
        &[("tex", Some("../shared/tex.xyz"), Vec::new())],
        &[(Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    let error = cook(&vfs, "/content", "/assets").expect_err("no config resolves the reference");

    assert!(
        matches!(
            error,
            CookError::Process {
                error: AssetProcessingError::Dependency(DependencyError::Unknown { .. }),
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_reference_that_cooks_no_file_and_another_type_fails() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/content/assets.toml",
        br#"
version = 1

[[rule]]
match = "other.gltf"
cook = false
"#,
    );
    save(&vfs, "/content/foo/other.gltf", triangle_gltf().as_bytes());
    let gltf = textured_glb(
        &[("tex", Some("other.gltf"), Vec::new())],
        &[(Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    let error = cook(&vfs, "/content", "/assets").expect_err("the reference is no image");

    assert!(
        matches!(
            error,
            CookError::Process {
                error: AssetProcessingError::Dependency(DependencyError::Type {
                    expected: "image",
                    found: "model",
                    ..
                }),
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_reference_resolves_against_the_config_of_its_own_directory() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(
        &vfs,
        "/content/tex/assets.toml",
        br#"
version = 1

[default.image]
mips = true

[[rule]]
match = "tex.png"
cook = false
"#,
    );
    save(&vfs, "/content/tex/tex.png", &colored_png([7, 8, 9, 255]));
    let gltf = textured_glb(
        &[("tex", Some("../tex/tex.png"), Vec::new())],
        &[(Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").unwrap();

    assert!(
        vfs.load(&VfsPath::new("/assets/tex/tex.asset").unwrap())
            .is_err(),
        "the config of the texture's own directory stops its own file"
    );
    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 2, "the texture is one Subasset");
    let geometry: ModelAsset = decode(&bytes);
    let embedded: ImageAsset = resolve(&bytes, &held(&geometry.materials[0].base_color_map));
    assert!(
        embedded.mip_count() > 1,
        "the config of the texture's own directory builds the Mip Levels"
    );

    save(
        &vfs,
        "/content/tex/assets.toml",
        br#"
version = 1

[default.image]
mips = true
"#,
    );
    cook(&vfs, "/content", "/assets/own").unwrap();
    let own: ImageAsset = decode(&asset_bytes(&vfs, "/assets/own/tex/tex.asset"));

    assert_eq!(
        embedded.write_to_vec().unwrap(),
        own.write_to_vec().unwrap(),
        "the Subasset holds the payload that the own asset file holds"
    );
}

#[test]
fn a_config_error_of_a_reference_names_the_config_of_its_own_directory() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(
        &vfs,
        "/content/tex/assets.toml",
        br#"
version = 1

[[rule]]
match = "tex.png"
mips = "yes"
"#,
    );
    save(&vfs, "/content/tex/tex.png", &colored_png([7, 8, 9, 255]));
    let gltf = textured_glb(
        &[("tex", Some("../tex/tex.png"), Vec::new())],
        &[(Some(0), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    let error = cook(&vfs, "/content", "/assets").expect_err("the setting does not hold");
    let message = error.to_string();

    assert!(message.contains("/content/tex/assets.toml"), "{message}");
}

/// Writes a content tree of three sources: one file with two embedded images,
/// one file that names a standalone image and carries one embedded image, and
/// the standalone image itself.
fn write_tree(vfs: &Vfs) {
    save(vfs, "/content/assets.toml", b"version = 1");
    save(
        vfs,
        "/content/textures/shared.png",
        &colored_png([10, 20, 30, 255]),
    );
    save(
        vfs,
        "/content/models/one.gltf",
        &textured_glb(
            &[
                ("albedo", None, colored_png([255, 0, 0, 255])),
                ("paint", None, colored_png([0, 0, 255, 255])),
            ],
            &[(Some(0), None), (Some(1), None)],
        ),
    );
    save(
        vfs,
        "/content/models/two.gltf",
        &textured_glb(
            &[
                ("shared", Some("../textures/shared.png"), Vec::new()),
                ("paint", None, colored_png([0, 255, 0, 255])),
            ],
            &[(Some(0), Some(1))],
        ),
    );
}

/// Returns the bytes of every file under `root`, keyed by path.
fn files(vfs: &Vfs, root: &str) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    collect(vfs, VfsPath::new(root).unwrap(), &mut files);
    files
}

fn collect(vfs: &Vfs, directory: VfsPath, files: &mut BTreeMap<String, Vec<u8>>) {
    let entries = vfs
        .read_dir(&directory)
        .unwrap_or_else(|error| panic!("{} does not list: {error}", directory.as_str()));

    for entry in entries {
        let path = if directory.as_str() == "/" {
            format!("/{}", entry.name)
        } else {
            format!("{}/{}", directory.as_str(), entry.name)
        };
        let path = VfsPath::new(&path).unwrap();

        if entry.is_dir {
            collect(vfs, path, files);
        } else {
            let bytes = vfs
                .load(&path)
                .unwrap_or_else(|error| panic!("{} does not load: {error}", path.as_str()));
            files.insert(path.as_str().to_owned(), bytes.to_vec());
        }
    }
}

fn cooked_tree(workers: NonZeroUsize) -> BTreeMap<String, Vec<u8>> {
    let vfs = writable_vfs();
    write_tree(&vfs);
    cook_with(&vfs, "/content", "/assets", workers).expect("the tree cooks");

    files(&vfs, "/assets")
}

#[test]
fn one_content_tree_cooks_the_same_bytes_on_one_worker_and_on_four() {
    let serial = cooked_tree(NonZeroUsize::new(1).expect("one worker"));
    let parallel = cooked_tree(NonZeroUsize::new(4).expect("four workers"));

    assert_eq!(
        serial.len(),
        parallel.len(),
        "the two cooks write the same number of files"
    );
    assert_eq!(serial.len(), 3, "the tree holds three sources");
    for (path, bytes) in &serial {
        assert_eq!(
            parallel.get(path),
            Some(bytes),
            "{path} differs between the cooks"
        );
    }
}

#[test]
fn one_worker_cooks_a_file_with_dependencies() {
    let vfs = writable_vfs();
    write_tree(&vfs);

    cook_with(
        &vfs,
        "/content",
        "/assets",
        NonZeroUsize::new(1).expect("one worker"),
    )
    .expect("the tree cooks with one worker");

    assert!(!asset_bytes(&vfs, "/assets/textures/shared.asset").is_empty());
    assert!(!asset_bytes(&vfs, "/assets/models/one.asset").is_empty());
    let bytes = asset_bytes(&vfs, "/assets/models/two.asset");
    let file = AssetFile::open(&bytes).expect("the file is an asset file");
    assert_eq!(
        file.len(),
        3,
        "the two images that the material reads are two entries"
    );
    let geometry: ModelAsset = decode(&bytes);
    let _: ImageAsset = resolve(&bytes, &held(&geometry.materials[0].base_color_map));
    let _: ImageAsset = resolve(&bytes, &held(&geometry.materials[0].normal_map));
}

/// A source that counts the reads of every path that reaches it.
struct CountingSource {
    inner: MemorySource,
    reads: Mutex<Vec<String>>,
}

impl CountingSource {
    fn new() -> Self {
        Self {
            inner: MemorySource::new(),
            reads: Mutex::new(Vec::new()),
        }
    }

    fn reads_of(&self, path: &str) -> usize {
        self.reads
            .lock()
            .expect("the read log")
            .iter()
            .filter(|read| read.as_str() == path)
            .count()
    }
}

impl Source for CountingSource {
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        self.reads
            .lock()
            .expect("the read log")
            .push(path.as_str().to_owned());
        self.inner.read(path)
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        self.inner.read_dir(path)
    }

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        self.inner.write(path, data)
    }

    fn remove(&self, path: &RelPath<'_>) -> io::Result<()> {
        self.inner.remove(path)
    }
}

fn counting_vfs() -> (Arc<Vfs>, Arc<CountingSource>) {
    let source = Arc::new(CountingSource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source.clone()],
    });
    (Arc::new(builder.build()), source)
}

#[test]
fn a_config_file_is_read_once_per_cook() {
    let (vfs, source) = counting_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(
        &vfs,
        "/content/tex/assets.toml",
        br#"
version = 1

[[rule]]
match = "*.png"
cook = false
"#,
    );
    for name in ["a.png", "b.png", "c.png"] {
        save(
            &vfs,
            &format!("/content/tex/{name}"),
            &colored_png([1, 2, 3, 255]),
        );
    }
    let gltf = textured_glb(
        &[
            ("a", Some("../tex/a.png"), Vec::new()),
            ("b", Some("../tex/b.png"), Vec::new()),
            ("c", Some("../tex/c.png"), Vec::new()),
        ],
        &[(Some(0), None), (Some(1), None), (Some(2), None)],
    );
    save(&vfs, "/content/foo/bar.gltf", &gltf);

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    assert_eq!(
        source.reads_of("content/tex/assets.toml"),
        1,
        "the config of one directory is read once"
    );
}

#[test]
fn a_source_that_does_not_import_names_the_source_and_its_config() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", b"this is no glTF");

    let error = cook(&vfs, "/content", "/assets").expect_err("the source is no glTF");
    let message = error.to_string();

    assert!(message.contains("/content/foo/bar.gltf"), "{message}");
    assert!(message.contains("/content/foo/assets.toml"), "{message}");
    assert!(
        matches!(error, CookError::Import { .. }),
        "the cook answers the failure of the source: {error:?}"
    );
}

#[test]
fn a_source_that_fails_keeps_the_asset_file_of_the_last_cook() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");
    let before = asset_bytes(&vfs, "/assets/foo/bar.asset");

    save(&vfs, "/content/foo/bar.gltf", b"this is no glTF");
    cook(&vfs, "/content", "/assets").expect_err("the source is no glTF");

    let after = asset_bytes(&vfs, "/assets/foo/bar.asset");
    assert_eq!(
        after, before,
        "the failed source keeps the asset file of the last cook"
    );
}

#[test]
fn a_source_that_fails_keeps_its_file_and_a_deleted_source_loses_its_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    save(&vfs, "/content/foo/baz.gltf", triangle_gltf().as_bytes());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");
    let kept = VfsPath::new("/assets/foo/bar.asset").unwrap();
    let gone = VfsPath::new("/assets/foo/baz.asset").unwrap();

    save(&vfs, "/content/foo/bar.gltf", b"this is no glTF");
    vfs.remove(&VfsPath::new("/content/foo/baz.gltf").unwrap())
        .expect("the source removes");
    cook(&vfs, "/content", "/assets").expect_err("the source is no glTF");

    assert!(
        vfs.load(&kept).is_ok(),
        "the source that failed keeps its asset file"
    );
    assert!(
        vfs.load(&gone).is_err(),
        "the source that the tree no longer holds loses its asset file"
    );
}

#[test]
fn a_source_that_fails_before_it_wrote_leaves_no_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", b"this is no glTF");
    cook(&vfs, "/content", "/assets").expect_err("the source is no glTF");

    assert!(
        vfs.load(&VfsPath::new("/assets/foo/bar.asset").unwrap())
            .is_err(),
        "a source that never cooked leaves no asset file"
    );
}

#[test]
fn a_source_deleted_from_the_content_tree_loses_its_asset_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    save(&vfs, "/content/foo/keep.png", &png());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");
    let gone = VfsPath::new("/assets/foo/bar.asset").unwrap();
    let kept = VfsPath::new("/assets/foo/keep.asset").unwrap();
    assert!(vfs.load(&gone).is_ok(), "the source cooks a file");

    vfs.remove(&VfsPath::new("/content/foo/bar.gltf").unwrap())
        .expect("the source removes");

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    assert!(
        vfs.load(&gone).is_err(),
        "the asset file of a source that no longer exists is gone"
    );
    assert!(
        vfs.load(&kept).is_ok(),
        "the neighbour keeps its own asset file"
    );
}

#[test]
fn a_source_renamed_loses_the_asset_file_of_its_old_name() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");
    let old = VfsPath::new("/assets/foo/bar.asset").unwrap();

    save(&vfs, "/content/foo/baz.gltf", triangle_gltf().as_bytes());
    vfs.remove(&VfsPath::new("/content/foo/bar.gltf").unwrap())
        .expect("the source removes");

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    assert!(vfs.load(&old).is_err(), "the old name keeps no asset file");
    let asset: ModelAsset = decode(&asset_bytes(&vfs, "/assets/foo/baz.asset"));
    assert_eq!(
        asset.node_names[0], "__ROOT__",
        "the new name cooks its own"
    );
}

#[test]
fn a_file_that_no_source_produced_does_not_survive_a_cook() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    save(&vfs, "/assets/foo/stale.asset", b"no source produces this");
    save(
        &vfs,
        "/assets/other/stale.asset",
        b"no source produces this",
    );

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    assert!(
        vfs.load(&VfsPath::new("/assets/foo/stale.asset").unwrap())
            .is_err(),
        "a file that no source produces is gone"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/other/stale.asset").unwrap())
            .is_err(),
        "the sweep reaches a file in a subdirectory"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/foo/bar.asset").unwrap())
            .is_ok(),
        "the source keeps its own asset file"
    );
}

#[test]
fn a_config_error_leaves_the_output_tree_untouched() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");
    let asset = VfsPath::new("/assets/foo/bar.asset").unwrap();
    assert!(vfs.load(&asset).is_ok(), "the source cooks a file");

    save(&vfs, "/content/assets.toml", b"version =");

    cook(&vfs, "/content", "/assets").expect_err("the config does not hold");

    assert!(
        vfs.load(&asset).is_ok(),
        "a walk that stops before it cooks removes nothing"
    );
}

#[test]
fn a_removal_that_fails_keeps_the_error_of_its_source() {
    let vfs = refusing_vfs(Refusal::Remove("assets/foo/stale.asset".to_owned()));
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    save(&vfs, "/assets/foo/stale.asset", b"no source produces this");
    save(&vfs, "/content/foo/bar.gltf", b"this is no glTF");

    let error = cook(&vfs, "/content", "/assets").expect_err("the source is no glTF");
    let message = error.to_string();

    assert!(message.contains("/content/foo/bar.gltf"), "{message}");
    assert!(message.contains("/content/assets.toml"), "{message}");
    assert!(
        !message.contains("/assets/foo/stale.asset"),
        "the removal does not replace the error of its source: {message}"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/foo/stale.asset").unwrap())
            .is_ok(),
        "the file that does not remove stays"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/foo/bar.asset").unwrap())
            .is_ok(),
        "the failed source keeps its asset file, which the sweep does not touch"
    );
}

#[test]
fn a_directory_of_the_output_root_that_does_not_list_fails_the_cook() {
    let vfs = refusing_vfs(Refusal::List("assets/foo".to_owned()));
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    save(&vfs, "/content/baz.png", &png());

    let error = cook(&vfs, "/content", "/assets").expect_err("the output root does not list");

    assert!(
        !asset_bytes(&vfs, "/assets/foo/bar.asset").is_empty(),
        "both sources cook"
    );
    assert!(!asset_bytes(&vfs, "/assets/baz.asset").is_empty());
    assert!(
        matches!(&error, CookError::List { path, .. } if path == &VfsPath::new("/assets/foo").unwrap()),
        "{error:?}"
    );
}

#[test]
fn a_source_that_a_rule_stops_cooking_loses_its_asset_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");
    let asset = VfsPath::new("/assets/foo/bar.asset").unwrap();
    assert!(vfs.load(&asset).is_ok(), "the source cooks a file");

    save(
        &vfs,
        "/content/assets.toml",
        br#"
version = 1

[[rule]]
match = "foo/bar.gltf"
cook = false
"#,
    );
    cook(&vfs, "/content", "/assets").expect("the tree cooks, and an ignored source is no failure");

    assert!(
        vfs.load(&asset).is_err(),
        "the asset file of the last cook is gone"
    );
}

#[test]
fn a_source_that_stops_cooking_keeps_the_asset_file_of_its_neighbour() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.png", &png());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");
    let _: ImageAsset = decode(&asset_bytes(&vfs, "/assets/foo/bar.asset"));

    save(
        &vfs,
        "/content/assets.toml",
        br#"
version = 1

[[rule]]
match = "foo/bar.png"
cook = false
"#,
    );
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());
    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/foo/bar.asset");
    let geometry: ModelAsset = decode(&bytes);
    assert_eq!(
        geometry.node_names[0], "__ROOT__",
        "the glTF owns the asset file that the ignored image mirrored to"
    );
}

#[test]
fn a_source_name_that_a_virtual_path_cannot_hold_fails() {
    let vfs = overlay_vfs(Arc::new(OverlaySource::new(vec![DirEntry {
        name: "Bad Name.gltf".to_owned(),
        is_dir: false,
    }])));
    save(&vfs, "/content/assets.toml", b"version = 1");

    let error = cook(&vfs, "/content", "/assets").expect_err("the name does not hold");
    let message = error.to_string();

    assert!(message.contains("/content/Bad Name.gltf"), "{message}");
}

#[test]
fn two_sources_that_mirror_to_one_asset_file_fail() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", b"version = 1");
    save(&vfs, "/content/foo/bar.png", &png());
    save(&vfs, "/content/foo/bar.gltf", triangle_gltf().as_bytes());

    let error = cook(&vfs, "/content", "/assets").expect_err("both sources mirror to one file");
    let message = error.to_string();

    assert!(message.contains("/content/foo/bar.png"), "{message}");
    assert!(message.contains("/content/foo/bar.gltf"), "{message}");
    assert!(
        vfs.load(&VfsPath::new("/assets/foo/bar.asset").unwrap())
            .is_err(),
        "the cook writes nothing"
    );
}

#[test]
fn the_cook_answers_the_first_failure_in_walk_order() {
    for workers in [1, 4] {
        let vfs = writable_vfs();
        save(&vfs, "/content/assets.toml", b"version = 1");
        save(&vfs, "/content/a/assets.toml", b"version = 1");
        save(&vfs, "/content/b/assets.toml", b"version = 1");
        save(&vfs, "/content/b/one.gltf", b"this is no glTF");
        save(&vfs, "/content/a/two.gltf", b"this is no glTF");
        save(&vfs, "/content/c/three.gltf", triangle_gltf().as_bytes());

        let error = cook_with(
            &vfs,
            "/content",
            "/assets",
            NonZeroUsize::new(workers).expect("one worker or four"),
        )
        .expect_err("two sources do not import");
        let message = error.to_string();

        assert!(message.contains("/content/a/two.gltf"), "{message}");
        assert!(message.contains("/content/a/assets.toml"), "{message}");
        assert!(
            !message.contains("/content/b/one.gltf"),
            "the cook answers the first failure in walk order: {message}"
        );
        assert!(
            !asset_bytes(&vfs, "/assets/c/three.asset").is_empty(),
            "the third source cooks"
        );
    }
}

static RECORDS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CAPTURE: std::sync::Once = std::sync::Once::new();

struct Recorder;

impl log::Log for Recorder {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        RECORDS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(record.args().to_string());
    }

    fn flush(&self) {}
}

fn capture_records() {
    CAPTURE.call_once(|| {
        log::set_logger(&Recorder).expect("the logger is installed once per test binary");
        log::set_max_level(log::LevelFilter::Warn);
    });
}

fn records() -> Vec<String> {
    RECORDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// The Content Config that cooks every glTF of a tree into a Model Collection
/// Asset, and embeds every PNG in the file that reads it.
const COLLECTION_CONFIG: &str = r#"version = 1

[[rule]]
match = "**/*.png"
cook = false

[[rule]]
match = "**/*.gltf"
processor = "model_collection"
"#;

/// One image of [`collection_glb`]: bytes inside the glTF, or the URI of a file
/// that lies beside it.
enum CollectionImage<'a> {
    /// The bytes of a PNG that the buffer of the glTF holds.
    Embedded(Vec<u8>),
    /// The URI of a file that lies beside the glTF.
    File(&'a str),
}

/// A glTF whose default scene holds one root per entry of `roots`, in order.
///
/// Each entry names a root and the index of the image that its material reads.
/// Every image produces one material, and every material produces one mesh.
fn collection_glb(roots: &[(&str, usize)], images: &[CollectionImage<'_>]) -> Vec<u8> {
    let mut bin = Vec::new();
    let mut views: Vec<String> = Vec::new();
    let mut entries = Vec::new();
    for (index, image) in images.iter().enumerate() {
        let entry = match image {
            CollectionImage::File(uri) => format!(r#"{{"name":"image{index}","uri":"{uri}"}}"#),
            CollectionImage::Embedded(data) => {
                let offset = bin.len();
                bin.extend_from_slice(data);
                while !bin.len().is_multiple_of(4) {
                    bin.push(0);
                }
                views.push(format!(
                    r#"{{"buffer":0,"byteOffset":{offset},"byteLength":{}}}"#,
                    data.len()
                ));
                format!(
                    r#"{{"name":"image{index}","bufferView":{},"mimeType":"image/png"}}"#,
                    views.len() - 1
                )
            }
        };
        entries.push(entry);
    }

    let position_offset = bin.len();
    for position in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        for component in position {
            bin.extend_from_slice(&component.to_le_bytes());
        }
    }
    let position_view = views.len();
    views.push(format!(
        r#"{{"buffer":0,"byteOffset":{position_offset},"byteLength":36}}"#
    ));
    let index_offset = bin.len();
    for index in [0u32, 1, 2] {
        bin.extend_from_slice(&index.to_le_bytes());
    }
    let index_view = views.len();
    views.push(format!(
        r#"{{"buffer":0,"byteOffset":{index_offset},"byteLength":12}}"#
    ));

    let textures = (0..images.len())
        .map(|source| format!(r#"{{"source":{source}}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let materials = (0..images.len())
        .map(|index| {
            format!(
                r#"{{"name":"m{index}","pbrMetallicRoughness":{{"baseColorTexture":{{"index":{index}}},"metallicFactor":1.0,"roughnessFactor":1.0}}}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let meshes = (0..images.len())
        .map(|index| {
            format!(
                r#"{{"name":"mesh{index}","primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":{index}}}]}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let nodes = roots
        .iter()
        .map(|(name, mesh)| format!(r#"{{"name":"{name}","mesh":{mesh}}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let scene_nodes = (0..roots.len())
        .map(|index| index.to_string())
        .collect::<Vec<_>>()
        .join(",");

    let json = format!(
        concat!(
            r#"{{"asset":{{"version":"2.0"}},"#,
            r#""buffers":[{{"byteLength":{length}}}],"#,
            r#""bufferViews":[{views}],"#,
            r#""accessors":["#,
            r#"{{"bufferView":{position_view},"componentType":5126,"count":3,"type":"VEC3","min":[0.0,0.0,0.0],"max":[1.0,1.0,0.0]}},"#,
            r#"{{"bufferView":{index_view},"componentType":5125,"count":3,"type":"SCALAR"}}],"#,
            r#""images":[{images}],"#,
            r#""textures":[{textures}],"#,
            r#""materials":[{materials}],"#,
            r#""meshes":[{meshes}],"#,
            r#""nodes":[{nodes}],"#,
            r#""scenes":[{{"nodes":[{scene_nodes}]}}],"scene":0}}"#
        ),
        length = bin.len(),
        views = views.join(","),
        position_view = position_view,
        index_view = index_view,
        images = entries.join(","),
        textures = textures,
        materials = materials,
        meshes = meshes,
        nodes = nodes,
        scene_nodes = scene_nodes,
    );
    glb_container(&json, &bin)
}

/// A glTF whose default scene holds no root.
fn empty_scene_gltf() -> Vec<u8> {
    br#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[]}],"scene":0}"#.to_vec()
}

#[test]
fn a_collection_cooks_one_model_asset_per_root_in_source_order() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", COLLECTION_CONFIG.as_bytes());
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 0)],
        &[CollectionImage::Embedded(colored_png([1, 2, 3, 255]))],
    );
    save(&vfs, "/content/modular/parts.gltf", &gltf);

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/modular/parts.asset");
    let collection: ModelCollectionAsset = decode(&bytes);
    assert_eq!(
        collection
            .models
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        vec!["leg", "arm"],
        "the collection keeps source root order"
    );
    assert_ne!(
        collection.models[0].model, collection.models[1].model,
        "one root is not another root"
    );
    for entry in &collection.models {
        let model: ModelAsset = resolve(&bytes, &entry.model);
        assert_eq!(
            model.node_names[0], entry.name,
            "the Model of {} is the root of that name",
            entry.name
        );
    }
}

#[test]
fn a_model_asset_subasset_that_reads_images_resolves_every_ref() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", COLLECTION_CONFIG.as_bytes());
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 0)],
        &[CollectionImage::Embedded(colored_png([9, 8, 7, 255]))],
    );
    save(&vfs, "/content/modular/parts.gltf", &gltf);

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/modular/parts.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(
        file.len(),
        4,
        "the collection, two Models, and the one image they share"
    );
    let collection: ModelCollectionAsset = decode(&bytes);
    let mut maps = Vec::new();
    for entry in &collection.models {
        let model: ModelAsset = resolve(&bytes, &entry.model);
        let reference = held(&model.materials[0].base_color_map);
        let _: ImageAsset = resolve(&bytes, &reference);
        maps.push(reference);
    }
    assert_eq!(
        maps[0], maps[1],
        "one image of two Models gives one entry of the file"
    );
}

#[test]
fn a_model_of_a_collection_that_reads_an_image_file_packs_that_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", COLLECTION_CONFIG.as_bytes());
    save(
        &vfs,
        "/content/modular/tex.png",
        &colored_png([4, 5, 6, 255]),
    );
    let gltf = collection_glb(&[("leg", 0)], &[CollectionImage::File("tex.png")]);
    save(&vfs, "/content/modular/parts.gltf", &gltf);

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/modular/parts.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(
        file.len(),
        3,
        "the collection, one Model, and the image file that it reads"
    );
    let collection: ModelCollectionAsset = decode(&bytes);
    let model: ModelAsset = resolve(&bytes, &collection.models[0].model);
    let _: ImageAsset = resolve(&bytes, &held(&model.materials[0].base_color_map));
}

/// The Content Config that cooks every glTF of a tree into a Model Collection
/// Asset, and lets every PNG cook an Asset File of its own.
const COLLECTION_OF_FILES_CONFIG: &str = r#"version = 1

[[rule]]
match = "**/*.gltf"
processor = "model_collection"
"#;

#[test]
fn one_texture_file_that_two_models_read_is_one_entry() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/content/assets.toml",
        COLLECTION_OF_FILES_CONFIG.as_bytes(),
    );
    save(
        &vfs,
        "/content/modular/tex.png",
        &colored_png([4, 5, 6, 255]),
    );
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 0)],
        &[CollectionImage::File("tex.png")],
    );
    save(&vfs, "/content/modular/parts.gltf", &gltf);

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/modular/parts.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(
        file.len(),
        4,
        "the collection, two Models, and the one texture that both read"
    );
    let collection: ModelCollectionAsset = decode(&bytes);
    let mut maps = Vec::new();
    for entry in &collection.models {
        let model: ModelAsset = resolve(&bytes, &entry.model);
        let reference = held(&model.materials[0].base_color_map);
        let _: ImageAsset = resolve(&bytes, &reference);
        maps.push(reference);
    }
    assert_eq!(
        maps[0], maps[1],
        "one source that two Models read gives one entry"
    );
}

#[test]
fn a_repeated_root_name_drops_that_root_with_a_warning() {
    capture_records();
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", COLLECTION_CONFIG.as_bytes());
    let gltf = collection_glb(
        &[("part", 0), ("part-50", 0), ("arm", 0)],
        &[CollectionImage::Embedded(colored_png([1, 1, 1, 255]))],
    );
    save(&vfs, "/content/modular/parts.gltf", &gltf);

    cook(&vfs, "/content", "/assets").expect("one source defect does not stop the cook");

    let bytes = asset_bytes(&vfs, "/assets/modular/parts.asset");
    let collection: ModelCollectionAsset = decode(&bytes);
    assert_eq!(
        collection
            .models
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        vec!["part", "arm"],
        "the collection drops the repeated root and keeps the rest in order"
    );
    assert!(
        records().iter().any(|record| record.contains("part")),
        "the cook warns about the dropped root: {:?}",
        records()
    );
}

#[test]
fn a_model_that_fails_to_pack_fails_the_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", COLLECTION_CONFIG.as_bytes());
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 1)],
        &[
            CollectionImage::Embedded(colored_png([1, 2, 3, 255])),
            CollectionImage::Embedded(b"not an image".to_vec()),
        ],
    );
    save(&vfs, "/content/modular/parts.gltf", &gltf);

    let error = cook(&vfs, "/content", "/assets").expect_err("a Model that does not pack fails");

    assert!(matches!(error, CookError::Model { .. }), "{error:?}");
    assert!(
        vfs.load(&VfsPath::new("/assets/modular/parts.asset").unwrap())
            .is_err(),
        "the cook writes no file"
    );
}

#[test]
fn a_collection_of_a_source_with_no_root_is_empty() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", COLLECTION_CONFIG.as_bytes());
    save(&vfs, "/content/modular/empty.gltf", &empty_scene_gltf());

    cook(&vfs, "/content", "/assets").expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/modular/empty.asset");
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(file.len(), 1, "the collection holds no Subasset");
    let collection: ModelCollectionAsset = decode(&bytes);
    assert!(
        collection.models.is_empty(),
        "a source with no root gives no Model"
    );
}

#[test]
fn two_cooks_of_one_collection_write_identical_bytes() {
    let vfs = writable_vfs();
    save(&vfs, "/content/assets.toml", COLLECTION_CONFIG.as_bytes());
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 1), ("head", 0)],
        &[
            CollectionImage::Embedded(colored_png([1, 2, 3, 255])),
            CollectionImage::Embedded(colored_png([3, 2, 1, 255])),
        ],
    );
    save(&vfs, "/content/modular/parts.gltf", &gltf);

    cook(&vfs, "/content", "/assets").expect("the tree cooks");
    let first = asset_bytes(&vfs, "/assets/modular/parts.asset");
    cook(&vfs, "/content", "/assets").expect("the tree cooks again");
    let second = asset_bytes(&vfs, "/assets/modular/parts.asset");

    assert_eq!(
        first, second,
        "parallel packing does not reach the layout of the file"
    );
}
