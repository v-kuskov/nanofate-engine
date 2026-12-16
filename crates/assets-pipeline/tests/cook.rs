// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    io,
    num::NonZeroUsize,
    ops::Deref,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use assets::{AssetId, AssetRef, ImageAsset, ModelAsset, ModelCollectionAsset, file::AssetFile};
use assets_pipeline::{
    AssetProcessingError,
    cook::{
        AssetCooker, BundleFinished, CookError, CookFailuresError, CookMode, CookOutcome,
        CookReport, MemberFailed, MemberOutcome, MemberSettled,
    },
    processor::ProcessorRegistry,
    script,
    validation::{Freshness, Validator},
};
use backend::vk;
use bytes::Bytes;
use image::{DynamicImage, ImageFormat, RgbaImage};
use parking_lot::{Mutex, Once};
use vfs::{DirEntry, DirSource, MemorySource, Mount, MountPoint, RelPath, Source, Vfs, VfsPath};

/// A VFS whose root is a temporary physical project directory.
///
/// The Asset Script reads relative Mount and Build Script paths through the
/// physical project root, and a file of the project is readable through the VFS.
struct TestProject {
    _directory: tempfile::TempDir,
    vfs: Arc<Vfs>,
}

impl Deref for TestProject {
    type Target = Arc<Vfs>;

    fn deref(&self) -> &Self::Target {
        &self.vfs
    }
}

impl TestProject {
    /// Returns a VFS over `directory` and the temporary directory that backs it.
    fn new(directory: tempfile::TempDir) -> Self {
        let vfs = directory_vfs(&directory);
        Self {
            _directory: directory,
            vfs,
        }
    }
}

fn writable_vfs() -> TestProject {
    TestProject::new(tempfile::tempdir().expect("the directory holds"))
}

fn save(vfs: &Vfs, path: &str, data: &[u8]) {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, data).unwrap();
}

/// Returns the Bundle Name and Root Declaration of every declaration file below
/// `directory`, ascending by Bundle Name.
fn collect_declarations(
    vfs: &Vfs,
    directory: &VfsPath,
    prefix: &str,
    declarations: &mut Vec<(String, String)>,
) {
    let entries = vfs
        .read_dir(directory)
        .unwrap_or_else(|error| panic!("{} lists: {error}", directory.as_str()));
    for entry in entries {
        let path = if directory.as_str() == "/" {
            format!("/{}", entry.name)
        } else {
            format!("{}/{}", directory.as_str(), entry.name)
        };
        let path = VfsPath::new(&path).expect("the entry path holds");
        if entry.is_dir {
            collect_declarations(
                vfs,
                &path,
                &format!("{prefix}{}/", entry.name),
                declarations,
            );
        } else if let Some(stem) = entry.name.strip_suffix(".lua") {
            let bytes = vfs.load(&path).expect("the declaration reads");
            let declaration = String::from_utf8(bytes.to_vec()).expect("the declaration is text");
            declarations.push((format!("{prefix}{stem}"), declaration));
        }
    }
}

/// Writes `assets.lua` from the declaration files of `vfs`.
fn compose_script(vfs: &Vfs) {
    let root = VfsPath::new("/declarations").expect("the declaration path holds");
    if vfs.read_dir(&root).is_err() {
        return;
    }
    let mut declarations = Vec::new();
    collect_declarations(vfs, &root, "", &mut declarations);
    declarations.sort_by(|left, right| left.0.cmp(&right.0));
    let mut text = String::new();
    for (name, declaration) in declarations {
        text.push_str(&format!("build(\"{name}\", {{\n{declaration}\n}})\n"));
    }
    save(vfs, "/assets.lua", text.as_bytes());
}

/// A source that refuses the removal of one file and passes every other
/// operation on.
struct RefusingRemovalSource {
    inner: DirSource,
    frozen: String,
}

impl Source for RefusingRemovalSource {
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        self.inner.read(path)
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        self.inner.read_dir(path)
    }

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        self.inner.write(path, data)
    }

    fn remove(&self, path: &RelPath<'_>) -> io::Result<()> {
        if path.as_str() == self.frozen {
            return Err(io::Error::other("the file does not remove"));
        }
        self.inner.remove(path)
    }

    fn create_dir(&self, path: &RelPath<'_>) -> io::Result<()> {
        self.inner.create_dir(path)
    }

    fn directory(&self) -> Option<&Path> {
        self.inner.directory()
    }
}

/// A VFS whose root is a physical directory that refuses the removal of
/// `frozen`.
fn refusing_removal_vfs(frozen: &str) -> TestProject {
    let directory = tempfile::tempdir().expect("the directory holds");
    let source = Arc::new(RefusingRemovalSource {
        inner: DirSource::writable(directory.path()).expect("the directory opens"),
        frozen: frozen.to_owned(),
    });
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    TestProject {
        _directory: directory,
        vfs: Arc::new(builder.build()),
    }
}

/// A source that counts the reads of one file and passes every other
/// operation on.
struct CountingSource {
    inner: DirSource,
    counted: String,
    reads: AtomicUsize,
}

impl CountingSource {
    fn new(root: &Path, counted: &str) -> Self {
        Self {
            inner: DirSource::writable(root).expect("the directory opens"),
            counted: counted.to_owned(),
            reads: AtomicUsize::new(0),
        }
    }

    /// Returns the number of times that the counted file was read.
    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl Source for CountingSource {
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        if path.as_str() == self.counted {
            self.reads.fetch_add(1, Ordering::SeqCst);
        }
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

    fn create_dir(&self, path: &RelPath<'_>) -> io::Result<()> {
        self.inner.create_dir(path)
    }

    fn directory(&self) -> Option<&Path> {
        self.inner.directory()
    }
}

/// A VFS whose root is `source`.
fn counting_vfs(source: Arc<CountingSource>) -> Arc<Vfs> {
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    Arc::new(builder.build())
}

fn cook(vfs: Arc<Vfs>) -> Result<CookOutcome, CookFailuresError> {
    compose_script(&vfs);
    AssetCooker::new(
        Arc::clone(&vfs),
        VfsPath::new("/assets.lua").unwrap(),
        VfsPath::new("/assets").unwrap(),
        Arc::new(ProcessorRegistry::new()),
    )
    .expect("the cooker starts")
    .cook()
}

fn cook_with(vfs: Arc<Vfs>, workers: NonZeroUsize) -> Result<CookOutcome, CookFailuresError> {
    compose_script(&vfs);
    AssetCooker::with_workers(
        Arc::clone(&vfs),
        VfsPath::new("/assets.lua").unwrap(),
        VfsPath::new("/assets").unwrap(),
        Arc::new(ProcessorRegistry::new()),
        workers,
    )
    .expect("the cooker starts")
    .cook()
}

fn asset_bytes(vfs: &Vfs, path: &str) -> Vec<u8> {
    vfs.load(&VfsPath::new(path).unwrap())
        .unwrap_or_else(|error| panic!("{path} does not load: {error}"))
        .to_vec()
}

/// Returns the one failure that a cook reported.
fn only(result: Result<CookOutcome, CookFailuresError>) -> CookError {
    let mut failures = result.expect_err("the cook reports a failure").into_iter();
    let error = failures.next().expect("the cook reports one failure");
    assert!(
        failures.next().is_none(),
        "the cook reports one failure, and {error} is not the only one"
    );
    error
}

/// Decodes the entry that `name` reaches in the Bundle that `bytes` hold.
fn named<A: assets::Asset>(bytes: &[u8], name: &str) -> A {
    let file = AssetFile::open(bytes).expect("the file is a bundle");
    let reference = file
        .find::<A>(name)
        .unwrap_or_else(|| panic!("the bundle holds no asset named {name}"));
    file.load(reference)
        .unwrap_or_else(|error| panic!("the asset named {name} does not load: {error}"))
}

/// Returns the ref that a material holds in one of its texture slots.
fn held(slot: &Option<AssetRef<ImageAsset>>) -> AssetRef<ImageAsset> {
    slot.expect("the material holds the ref")
}

/// Decodes the Member that `reference` names in the file that `bytes` hold.
fn resolve<A: assets::Asset>(bytes: &[u8], reference: AssetRef<A>) -> A {
    let file = AssetFile::open(bytes).expect("the file is a bundle");
    file.load(reference).expect("the ref reaches its target")
}

/// The Root Declaration of one Model Root Asset of `source`.
fn model_config(name: &str, source: &str, root: &str) -> String {
    format!(
        "  {name} = {{ source = \"/{source}\", cook = Cook.model, cone_weight = 0.5, root = \"{root}\" }},\n"
    )
}

/// The Root Declaration of one Model Collection Root Asset of `source`.
fn collection_config(name: &str, source: &str) -> String {
    format!(
        "  {name} = {{ source = \"/{source}\", cook = Cook.model_collection, cone_weight = 0.5 }},\n"
    )
}

/// The Root Declaration of one Image Root Asset of `source`.
fn image_config(name: &str, source: &str, mips: bool) -> String {
    format!(
        "  {name} = {{ source = \"/{source}\", cook = Cook.image, purpose = \"texture\", mips = {mips}, compression = false }},\n"
    )
}

/// The Root Declaration of one Image Root Asset of `source` and asks
/// the processor to block-compress its Texel Data.
fn compressed_image_config(name: &str, source: &str, mips: bool) -> String {
    format!(
        "  {name} = {{ source = \"/{source}\", cook = Cook.image, purpose = \"texture\", mips = {mips}, compression = true }},\n"
    )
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
/// the buffer of the glTF. Each material names the base-color image that it
/// draws with.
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
fn two_configs_cook_two_bundles_at_the_mirror_of_their_paths() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );
    save(&vfs, "/content/sky.png", &png());

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let hero = asset_bytes(&vfs, "/assets/hero.asset");
    let _: ModelAsset = named(&hero, "hero");
    let sky = asset_bytes(&vfs, "/assets/sky.asset");
    let _: ImageAsset = named(&sky, "sky");
}

#[test]
fn a_root_name_that_repeats_across_two_configs_stops_the_cook() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/a.lua",
        model_config("hero", "content/a.gltf", "root").as_bytes(),
    );
    save(
        &vfs,
        "/declarations/b.lua",
        model_config("hero", "content/b.gltf", "root").as_bytes(),
    );
    save(&vfs, "/content/a.gltf", triangle_gltf().as_bytes());
    save(&vfs, "/content/b.gltf", triangle_gltf().as_bytes());

    let error = only(cook(Arc::clone(&vfs)));

    assert!(matches!(&error, CookError::Script(_)), "{error:?}");
    let message = error.to_string();
    assert!(
        message.contains("hero") && message.contains("a") && message.contains("b"),
        "{message}"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/a.asset").unwrap()).is_err(),
        "the cook writes nothing"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/b.asset").unwrap()).is_err(),
        "the cook writes nothing"
    );
}

#[test]
fn the_settings_block_names_the_processor_and_the_extension_selects_nothing() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/atlas.lua",
        image_config("atlas", "content/atlas.bin", true).as_bytes(),
    );
    save(&vfs, "/content/atlas.bin", &png());

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/atlas.asset");
    let atlas: ImageAsset = named(&bytes, "atlas");
    assert!(
        atlas.mip_count() > 1,
        "the settings block selects the image processor for a source whose extension selects nothing"
    );
}

#[test]
fn a_bundle_holds_the_closure_of_its_roots_and_nothing_else() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );
    let gltf = textured_glb(
        &[
            ("albedo", None, colored_png([255, 0, 0, 255])),
            ("rough", None, colored_png([0, 255, 0, 255])),
            ("paint", None, colored_png([0, 0, 255, 255])),
        ],
        &[(Some(0), None), (Some(1), None), (Some(2), None)],
    );
    save(&vfs, "/content/hero.gltf", &gltf);
    save(&vfs, "/content/unused.png", &png());

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/hero.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    assert_eq!(
        file.len(),
        4,
        "the Model and the three images that its materials read"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/unused.asset").unwrap())
            .is_err(),
        "a source that no config names becomes no Bundle"
    );
}

#[test]
fn every_name_that_a_config_declares_reaches_a_payload() {
    let vfs = writable_vfs();

    save(
        &vfs,
        "/declarations/level.lua",
        format!(
            "{}{}",
            model_config("hero", "content/hero.gltf", "root"),
            image_config("sky", "content/sky.png", false)
        )
        .as_bytes(),
    );
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    save(&vfs, "/content/sky.png", &png());

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/level.asset");
    let _: ModelAsset = named(&bytes, "hero");
    let _: ImageAsset = named(&bytes, "sky");
}

#[test]
fn a_collection_names_every_model_of_its_source() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 0)],
        &[CollectionImage::Embedded(colored_png([1, 2, 3, 255]))],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/parts.asset");
    let collection: ModelCollectionAsset = named(&bytes, "parts");
    assert_eq!(
        collection
            .models
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        vec!["leg", "arm"],
        "the collection keeps source root order"
    );
    for entry in &collection.models {
        let model: ModelAsset = named(&bytes, &entry.name);
        assert_eq!(
            model.node_names[0], entry.name,
            "the name of the collection reaches the Model of that name"
        );
        assert_eq!(
            resolve::<ModelAsset>(&bytes, entry.model).node_names[0],
            entry.name,
            "the ref of the collection reaches the Model of that name"
        );
    }
}

#[test]
fn no_reference_inside_a_bundle_names_an_entry_outside_it() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 0)],
        &[CollectionImage::Embedded(colored_png([9, 8, 7, 255]))],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/parts.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    assert_eq!(
        file.len(),
        4,
        "the collection, two Models, and the one image they share"
    );
    let collection: ModelCollectionAsset = named(&bytes, "parts");
    let mut maps = Vec::new();
    for entry in &collection.models {
        let model: ModelAsset = resolve(&bytes, entry.model);
        let reference = held(&model.materials[0].base_color_map);
        let _: ImageAsset = resolve(&bytes, reference);
        maps.push(reference);
    }
    assert_eq!(
        maps[0], maps[1],
        "one image of two Models gives one entry of the bundle"
    );
}

#[test]
fn a_model_of_a_collection_packs_the_image_file_that_it_reads() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    save(&vfs, "/content/tex.png", &colored_png([4, 5, 6, 255]));
    let gltf = collection_glb(&[("leg", 0)], &[CollectionImage::File("tex.png")]);
    save(&vfs, "/content/parts.gltf", &gltf);

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/parts.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    assert_eq!(
        file.len(),
        3,
        "the collection, one Model, and the image file that it reads"
    );
    let collection: ModelCollectionAsset = named(&bytes, "parts");
    let model: ModelAsset = resolve(&bytes, collection.models[0].model);
    let _: ImageAsset = resolve(&bytes, held(&model.materials[0].base_color_map));
    assert!(
        vfs.load(&VfsPath::new("/assets/tex.asset").unwrap())
            .is_err(),
        "a source that no config names becomes no Bundle of its own"
    );
}

/// Two Models that read one image file share one bake of it.
///
/// The image processor reads the file of an Image Asset when it packs it, so the
/// count of the reads of that file is the count of its bakes.
#[test]
fn two_models_that_read_one_source_bake_it_once() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let source = Arc::new(CountingSource::new(directory.path(), "content/tex.png"));
    let vfs = counting_vfs(Arc::clone(&source));
    let _directory = directory;
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    save(&vfs, "/content/tex.png", &colored_png([4, 5, 6, 255]));
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 0)],
        &[CollectionImage::File("tex.png")],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/parts.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    assert_eq!(
        file.len(),
        4,
        "the collection, two Models, and the one image that they read"
    );
    assert_eq!(
        source.reads(),
        1,
        "one image of two Models is one bake, so the cook reads its file once, and a second read bakes the same image twice"
    );
}

/// The drain gives a Task its request and takes the next request at once, so
/// one Worker packs a Member that asks for a further Member, and it stops only
/// when no request is left.
#[test]
fn one_worker_packs_a_member_that_asks_for_a_further_member() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 1)],
        &[
            CollectionImage::Embedded(colored_png([1, 2, 3, 255])),
            CollectionImage::Embedded(colored_png([4, 5, 6, 255])),
        ],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    cook_with(Arc::clone(&vfs), NonZeroUsize::new(1).expect("one worker"))
        .expect("the tree cooks with one worker");

    let bytes = asset_bytes(&vfs, "/assets/parts.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    assert_eq!(
        file.len(),
        5,
        "the collection, the two Models that it asks for, and the two images that the Models ask for"
    );
    let collection: ModelCollectionAsset = named(&bytes, "parts");
    for entry in &collection.models {
        let model: ModelAsset = resolve(&bytes, entry.model);
        let _: ImageAsset = resolve(&bytes, held(&model.materials[0].base_color_map));
    }
}

#[test]
fn a_root_asset_keeps_its_name_when_a_member_answers_the_same_asset_id() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        "  hero = { source = \"/content/parts.gltf\", cook = Cook.model, cone_weight = 0.5, root = \"leg\" },\n  parts = { source = \"/content/parts.gltf\", cook = Cook.model_collection, cone_weight = 0.5 },\n".as_bytes(),
    );
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 0)],
        &[CollectionImage::Embedded(colored_png([1, 2, 3, 255]))],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/parts.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    assert_eq!(
        file.len(),
        4,
        "the Model that the collection asks for is the one that the root holds, so the file holds it once"
    );
    let hero: ModelAsset = named(&bytes, "hero");
    assert_eq!(
        hero.node_names[0], "leg",
        "the Root Asset keeps the name that its declaration gives it"
    );
    let collection: ModelCollectionAsset = named(&bytes, "parts");
    assert_eq!(
        resolve(&bytes, collection.models[0].model).node_names[0],
        "leg",
        "the ref of the collection reaches the payload of the Root Asset"
    );
}

#[test]
fn a_changed_setting_changes_the_written_payload() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );
    save(&vfs, "/content/sky.png", &png());
    cook(Arc::clone(&vfs)).expect("the tree cooks");
    let plain = asset_bytes(&vfs, "/assets/sky.asset");

    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", true).as_bytes(),
    );
    cook(Arc::clone(&vfs)).expect("the tree cooks");
    let mips = asset_bytes(&vfs, "/assets/sky.asset");

    assert_ne!(plain, mips, "the setting reaches the payload");
}

#[test]
fn a_source_that_does_not_import_names_the_source_and_its_config() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/foo.lua",
        model_config("hero", "content/foo/bar.gltf", "root").as_bytes(),
    );
    save(&vfs, "/content/foo/bar.gltf", b"this is no glTF");

    let error = only(cook(Arc::clone(&vfs)));
    let message = error.to_string();

    assert!(matches!(error, CookError::Import { .. }), "{error:?}");
    assert!(message.contains("/content/foo/bar.gltf"), "{message}");
    assert!(message.contains("/assets.lua"), "{message}");
}

#[test]
fn a_config_that_names_a_root_that_the_source_lacks_fails_the_cook() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "missing").as_bytes(),
    );
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());

    let error = only(cook(Arc::clone(&vfs)));
    let message = error.to_string();

    assert!(
        matches!(
            &error,
            CookError::Process { error, .. }
                if matches!(error, AssetProcessingError::UnknownRoot { .. })
        ),
        "{error:?}"
    );
    assert!(message.contains("/assets.lua"), "{message}");
}

#[test]
fn a_config_that_names_an_ambiguous_root_fails_the_cook() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        model_config("parts", "content/parts.gltf", "wall").as_bytes(),
    );
    let gltf = collection_glb(
        &[("wall-50", 0), ("wall-100", 1)],
        &[
            CollectionImage::Embedded(colored_png([1, 2, 3, 255])),
            CollectionImage::Embedded(colored_png([4, 5, 6, 255])),
        ],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    let error = only(cook(Arc::clone(&vfs)));
    let message = error.to_string();

    assert!(
        matches!(
            &error,
            CookError::Process { error, .. }
                if matches!(error, AssetProcessingError::AmbiguousRoot { .. })
        ),
        "{error:?}"
    );
    assert!(message.contains("/assets.lua"), "{message}");
}

#[test]
fn a_bundle_that_fails_keeps_the_file_of_the_last_cook() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    cook(Arc::clone(&vfs)).expect("the tree cooks");
    let kept = asset_bytes(&vfs, "/assets/hero.asset");

    save(&vfs, "/content/hero.gltf", b"this is no glTF");
    let error = only(cook(Arc::clone(&vfs)));

    assert!(matches!(error, CookError::Import { .. }), "{error:?}");
    assert_eq!(
        asset_bytes(&vfs, "/assets/hero.asset"),
        kept,
        "a failed bundle keeps the file of the last cook"
    );
}

#[test]
fn a_config_that_leaves_the_project_loses_its_file() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );
    save(
        &vfs,
        "/declarations/atlas.lua",
        image_config("atlas", "content/atlas.png", false).as_bytes(),
    );
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    save(&vfs, "/content/atlas.png", &png());
    cook(Arc::clone(&vfs)).expect("the tree cooks");
    let hero = asset_bytes(&vfs, "/assets/hero.asset");
    let atlas = asset_bytes(&vfs, "/assets/atlas.asset");
    assert!(!atlas.is_empty(), "the config cooks a bundle first");

    vfs.remove(&VfsPath::new("/declarations/atlas.lua").unwrap())
        .expect("the config removes");
    cook(Arc::clone(&vfs)).expect("the tree cooks without the config");

    assert!(
        vfs.load(&VfsPath::new("/assets/atlas.asset").unwrap())
            .is_err(),
        "a config that leaves the project loses its bundle"
    );
    assert_eq!(
        asset_bytes(&vfs, "/assets/hero.asset"),
        hero,
        "the bundle of a config that stays is the one of the last cook"
    );
}

#[test]
fn a_successful_cook_leaves_no_other_file_in_the_output_tree() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    save(&vfs, "/assets/stray.asset", b"the file of no config");
    save(
        &vfs,
        "/assets/level1/leftover.asset",
        b"the file of no config",
    );

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    assert!(
        !asset_bytes(&vfs, "/assets/hero.asset").is_empty(),
        "the bundle of the config stays"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/stray.asset").unwrap())
            .is_err(),
        "a successful cook leaves no other file in the Output Tree"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/level1/leftover.asset").unwrap())
            .is_err(),
        "the sweep reaches the directories below the Output Tree"
    );
}

#[test]
fn a_file_of_the_output_tree_that_does_not_remove_is_reported() {
    let vfs = refusing_removal_vfs("assets/stray.asset");
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    save(&vfs, "/assets/stray.asset", b"the file of no config");

    let error = only(cook(Arc::clone(&vfs)));

    assert!(
        matches!(&error, CookError::Remove { path, .. } if path == &VfsPath::new("/assets/stray.asset").unwrap()),
        "{error:?}"
    );
    assert!(
        !asset_bytes(&vfs, "/assets/hero.asset").is_empty(),
        "the bundle of the config still cooks"
    );
}

#[test]
fn two_cooks_of_one_config_tree_write_identical_bytes() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 1), ("head", 0)],
        &[
            CollectionImage::Embedded(colored_png([1, 2, 3, 255])),
            CollectionImage::Embedded(colored_png([3, 2, 1, 255])),
        ],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    cook(Arc::clone(&vfs)).expect("the tree cooks");
    let first = asset_bytes(&vfs, "/assets/parts.asset");
    cook(Arc::clone(&vfs)).expect("the tree cooks again");
    let second = asset_bytes(&vfs, "/assets/parts.asset");

    assert_eq!(
        first, second,
        "parallel packing does not reach the layout of the file"
    );
}

#[test]
fn one_config_tree_cooks_the_same_bytes_at_any_worker_count() {
    let cook_all = |workers: usize| {
        let vfs = writable_vfs();
        save(
            &vfs,
            "/declarations/parts.lua",
            collection_config("parts", "content/parts.gltf").as_bytes(),
        );
        save(
            &vfs,
            "/declarations/hero.lua",
            model_config("hero", "content/hero.gltf", "root").as_bytes(),
        );
        save(
            &vfs,
            "/declarations/sky.lua",
            image_config("sky", "content/sky.png", true).as_bytes(),
        );
        save(&vfs, "/content/sky.png", &png());
        save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
        let gltf = collection_glb(
            &[("leg", 0), ("arm", 0)],
            &[CollectionImage::Embedded(colored_png([4, 4, 4, 255]))],
        );
        save(&vfs, "/content/parts.gltf", &gltf);

        cook_with(
            Arc::clone(&vfs),
            NonZeroUsize::new(workers).expect("the loop counts from one"),
        )
        .expect("the tree cooks");

        (
            asset_bytes(&vfs, "/assets/parts.asset"),
            asset_bytes(&vfs, "/assets/hero.asset"),
            asset_bytes(&vfs, "/assets/sky.asset"),
        )
    };

    let expected = cook_all(1);
    let cores = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
    // More Workers than cores is legal, and a machine of one core must still
    // compare two counts. One Worker is the expectation, so the loop starts at
    // two.
    for workers in 2..=cores.max(2) {
        assert_eq!(
            cook_all(workers),
            expected,
            "the number of Workers does not reach the bytes: {workers}"
        );
    }
}

#[test]
fn two_roots_of_one_asset_id_stop_the_cook() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/twice.lua",
        "  one = { source = \"/content/sky.png\", cook = Cook.image, purpose = \"texture\", mips = false, compression = false },\n  two = { source = \"/content/sky.png\", cook = Cook.image, purpose = \"texture\", mips = false, compression = false },\n".as_bytes(),
    );
    save(&vfs, "/content/sky.png", &png());

    let error = only(cook(Arc::clone(&vfs)));

    assert!(matches!(&error, CookError::Script(_)), "{error:?}");
    let message = error.to_string();
    assert!(
        message.contains("one") && message.contains("two") && message.contains("Asset Id"),
        "{message}"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/twice.asset").unwrap())
            .is_err(),
        "the cook writes nothing"
    );
}

#[test]
fn two_parts_of_one_name_fail_the_bundle() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        format!(
            "{}{}",
            collection_config("parts", "content/parts.gltf"),
            image_config("hero", "content/hero.png", false)
        )
        .as_bytes(),
    );
    let gltf = collection_glb(
        &[("hero", 0)],
        &[CollectionImage::Embedded(colored_png([5, 5, 5, 255]))],
    );
    save(&vfs, "/content/parts.gltf", &gltf);
    save(&vfs, "/content/hero.png", &png());

    let error = only(cook(Arc::clone(&vfs)));

    assert!(
        matches!(&error, CookError::Name { name, .. } if name == "hero"),
        "{error:?}"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/parts.asset").unwrap())
            .is_err(),
        "the cook writes nothing"
    );
}

#[test]
fn a_bundle_name_that_is_not_an_asset_bundle_name_fails() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/assets.lua",
        br#"
build("Bad Name", {
  skin = { source = "/content/sky.png", cook = Cook.image, purpose = "texture", mips = false, compression = false },
})
"#,
    );

    let error = only(cook(Arc::clone(&vfs)));
    let message = error.to_string();

    assert!(
        message.contains("Bad Name") && message.contains("Bundle Name"),
        "{message}"
    );
}

#[test]
fn a_bundle_name_that_is_a_path_fails() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/assets.lua",
        br#"
build("level/hero", {
  skin = { source = "/content/sky.png", cook = Cook.image, purpose = "texture", mips = false, compression = false },
})
"#,
    );

    let error = only(cook(Arc::clone(&vfs)));
    let message = error.to_string();

    assert!(
        message.contains("level/hero") && message.contains("not a path"),
        "{message}"
    );
}

#[test]
fn every_failure_of_one_cook_is_reported_in_bundle_path_order() {
    for workers in [1, 4] {
        let vfs = writable_vfs();
        save(
            &vfs,
            "/declarations/b.lua",
            model_config("two", "content/b/two.gltf", "root").as_bytes(),
        );
        save(
            &vfs,
            "/declarations/a.lua",
            model_config("one", "content/a/one.gltf", "root").as_bytes(),
        );
        save(
            &vfs,
            "/declarations/c.lua",
            model_config("three", "content/c/three.gltf", "root").as_bytes(),
        );
        save(&vfs, "/content/b/two.gltf", b"this is no glTF");
        save(&vfs, "/content/a/one.gltf", b"this is no glTF");
        save(&vfs, "/content/c/three.gltf", triangle_gltf().as_bytes());

        let failures = cook_with(
            Arc::clone(&vfs),
            NonZeroUsize::new(workers).expect("one worker or four"),
        )
        .expect_err("two sources do not import");

        let messages: Vec<String> = failures.iter().map(ToString::to_string).collect();
        assert_eq!(
            messages.len(),
            2,
            "the cook reports both failures: {messages:?}"
        );
        assert!(
            messages[0].contains("/content/a/one.gltf"),
            "the cook reports every failure, in bundle-path order: {messages:?}"
        );
        assert!(
            messages[1].contains("/content/b/two.gltf"),
            "the cook reports every failure, in bundle-path order: {messages:?}"
        );
        assert!(
            messages
                .iter()
                .all(|message| message.contains("/assets.lua")),
            "the failures name the Asset Script: {messages:?}"
        );
        assert!(
            !asset_bytes(&vfs, "/assets/c.asset").is_empty(),
            "the third bundle cooks"
        );
    }
}

#[test]
fn a_model_that_fails_to_pack_fails_the_bundle() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 1)],
        &[
            CollectionImage::Embedded(colored_png([1, 2, 3, 255])),
            CollectionImage::Embedded(b"not an image".to_vec()),
        ],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    let error = only(cook(Arc::clone(&vfs)));

    assert!(
        matches!(&error, CookError::Request { processor, .. } if *processor == "model"),
        "{error:?}"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/parts.asset").unwrap())
            .is_err(),
        "the cook writes no file"
    );
}

#[test]
fn a_collection_of_a_source_with_no_root_is_empty() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/empty.lua",
        collection_config("empty", "content/empty.gltf").as_bytes(),
    );
    save(&vfs, "/content/empty.gltf", &empty_scene_gltf());

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/empty.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    assert_eq!(file.len(), 1, "the collection holds no Member");
    let collection: ModelCollectionAsset = named(&bytes, "empty");
    assert!(
        collection.models.is_empty(),
        "a source with no root gives no Model"
    );
}

static RECORDS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CAPTURE: Once = Once::new();

struct Recorder;

impl log::Log for Recorder {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        RECORDS.lock().push(record.args().to_string());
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
    RECORDS.lock().clone()
}

#[test]
fn a_repeated_root_name_of_one_source_drops_that_root_with_a_warning() {
    capture_records();
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    let gltf = collection_glb(
        &[("part", 0), ("part-50", 0), ("arm", 0)],
        &[CollectionImage::Embedded(colored_png([1, 1, 1, 255]))],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    cook(Arc::clone(&vfs)).expect("one source defect does not stop the cook");

    let bytes = asset_bytes(&vfs, "/assets/parts.asset");
    let collection: ModelCollectionAsset = named(&bytes, "parts");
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

/// The Bundle that the cook of [`scene_gltf`] writes, with its one Model named
/// by its Bundle Config. It is the only guard on the bytes of the format: a
/// change to a payload, to a table, or to the layout of a Bundle changes it.
const SCENE_BUNDLE: &[u8] = include_bytes!("gold/models-scene.asset");

#[test]
fn cooking_a_scene_keeps_the_bundle_bytes() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/scene.lua",
        model_config("hero", "content/models/scene.gltf", "group").as_bytes(),
    );

    save(&vfs, "/content/models/scene.gltf", &scene_gltf());

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/scene.asset");

    match bytes
        .iter()
        .zip(SCENE_BUNDLE)
        .position(|(byte, gold)| byte != gold)
    {
        Some(position) => panic!(
            "the Bundle differs from the gold one at byte {position}: {} bytes against {}",
            bytes.len(),
            SCENE_BUNDLE.len()
        ),
        None => assert_eq!(
            bytes.len(),
            SCENE_BUNDLE.len(),
            "the Bundle is a prefix of the gold one"
        ),
    }
}

/// Cooks the config tree in Debug mode.
fn cook_debug(vfs: Arc<Vfs>) -> Result<CookOutcome, CookFailuresError> {
    compose_script(&vfs);
    AssetCooker::new(
        Arc::clone(&vfs),
        VfsPath::new("/assets.lua").unwrap(),
        VfsPath::new("/assets").unwrap(),
        Arc::new(ProcessorRegistry::new()),
    )
    .expect("the cooker starts")
    .with_mode(CookMode::Debug)
    .cook()
}

#[test]
fn a_debug_cook_answers_the_member_that_failed() {
    let vfs = writable_vfs();
    save(&vfs, "/content/hero.png", b"this is no image");
    save(
        &vfs,
        "/declarations/hero.lua",
        image_config("hero", "content/hero.png", false).as_bytes(),
    );

    let outcome = cook_debug(Arc::clone(&vfs))
        .expect("a Debug cook keeps the Member that fails and finishes its Bundle");

    let bundles = outcome.bundles();
    assert_eq!(bundles.len(), 1, "the cook wrote one Bundle: {bundles:?}");
    assert_eq!(
        bundles[0].output(),
        &VfsPath::new("/assets/hero").unwrap(),
        "the Bundle outcome names the form that the cook wrote"
    );
    let failed = outcome.failed_members();
    assert_eq!(
        failed.len(),
        1,
        "the cook answers one failed Member: {failed:?}"
    );
    let member = &failed[0];
    assert_eq!(
        member.source(),
        &VfsPath::new("/content/hero.png").unwrap(),
        "the failure names the source of the Member"
    );
    assert_eq!(
        member.bundle(),
        &VfsPath::new("/assets/hero").unwrap(),
        "the failure names the Bundle that holds the Member"
    );
    assert!(
        member.error().to_string().contains("/content/hero.png"),
        "the failure names the source that does not import: {}",
        member.error()
    );
}

#[test]
fn a_debug_cook_that_succeeds_answers_no_failed_member() {
    let vfs = writable_vfs();
    save(&vfs, "/content/hero.png", &png());
    save(
        &vfs,
        "/declarations/hero.lua",
        image_config("hero", "content/hero.png", false).as_bytes(),
    );

    let outcome = cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    assert!(
        outcome.failed_members().is_empty(),
        "a cook in which every Member packed answers no failure: {:?}",
        outcome.failed_members()
    );
    assert_eq!(
        outcome.bundles().len(),
        1,
        "the cook answers the Bundle that it wrote: {:?}",
        outcome.bundles()
    );
}

/// The names of the entries of the directory at `path`, in name order.
fn entries(vfs: &Vfs, path: &str) -> Vec<String> {
    vfs.read_dir(&VfsPath::new(path).unwrap())
        .unwrap_or_else(|error| panic!("{path} does not list: {error}"))
        .into_iter()
        .map(|entry| entry.name)
        .collect()
}

/// Returns whether `name` spells an Asset Id as a Debug Bundle spells it: 32
/// lowercase hex characters.
fn is_asset_id(name: &str) -> bool {
    name.len() == 32
        && name
            .chars()
            .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character))
}

#[test]
fn a_debug_cook_writes_a_debug_bundle_and_no_bundle_file() {
    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    assert!(
        vfs.load(&VfsPath::new("/assets/sky.asset").unwrap())
            .is_err(),
        "a Debug cook writes no Bundle file"
    );
    let names = entries(&vfs, "/assets/sky");
    assert_eq!(
        names.len(),
        3,
        "the Debug Bundle holds one Debug Mode Asset, the Name Index and the Bundle Record: {names:?}"
    );
    assert!(
        names.iter().any(|name| name == "index.toml"),
        "the Debug Bundle holds the Name Index: {names:?}"
    );
    assert!(
        names.iter().any(|name| name == "bundle.db"),
        "the Debug Bundle holds the Bundle Record: {names:?}"
    );
    let asset = names
        .iter()
        .find(|name| is_asset_id(name))
        .expect("the Debug Bundle holds a Debug Mode Asset");
    assert!(
        is_asset_id(asset),
        "a Debug Mode Asset is named by the Asset Id of its Member: {asset}"
    );
}

#[test]
fn a_debug_cook_writes_the_debug_bundle_at_the_mirror_of_the_bundle_name() {
    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    assert!(
        vfs.load(&VfsPath::new("/assets/sky.asset").unwrap())
            .is_err(),
        "a Debug cook writes no Bundle file"
    );
    let names = entries(&vfs, "/assets/sky");
    assert_eq!(
        names.len(),
        3,
        "the Debug Bundle holds one Debug Mode Asset, the Name Index and the Bundle Record: {names:?}"
    );
}

#[test]
fn a_debug_mode_asset_holds_its_header_and_the_payload_as_it_stands() {
    use assets::Asset as _;
    use speedy::{Readable as _, Writable as _};

    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    let asset = entries(&vfs, "/assets/sky")
        .into_iter()
        .find(|name| name != "index.toml")
        .expect("the Debug Bundle holds a Debug Mode Asset");
    let bytes = asset_bytes(&vfs, &format!("/assets/sky/{asset}"));

    assert!(
        bytes.starts_with(&assets::debug::MAGIC),
        "a Debug Mode Asset starts with the Debug magic"
    );
    assert_ne!(
        assets::debug::MAGIC,
        assets::file::MAGIC,
        "the two forms refuse each other at their first byte"
    );
    assert_eq!(
        &bytes[8..24],
        ImageAsset::TYPE.as_bytes().as_slice(),
        "the header names the Asset Type Id"
    );
    assert_eq!(
        &bytes[24..28],
        ImageAsset::VERSION.to_le_bytes().as_slice(),
        "the header names the payload version"
    );
    let payload = &bytes[assets::debug::HEADER_LEN..];
    let asset = ImageAsset::read_from_buffer(payload)
        .expect("the payload of a Debug Mode Asset is stored as it stands");
    assert_eq!(
        payload,
        asset
            .write_to_vec()
            .expect("the payload of an Image Asset serializes")
            .as_slice(),
        "the payload is stored as its processor wrote it, with no zstd and no alignment"
    );
}

#[test]
fn a_debug_cook_names_every_member_in_the_name_index() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 0)],
        &[CollectionImage::Embedded(colored_png([1, 2, 3, 255]))],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    let text = String::from_utf8(asset_bytes(&vfs, "/assets/parts/index.toml"))
        .expect("the Name Index is text");
    let index: toml::Table = text.parse().expect("the Name Index is TOML");
    assert_eq!(
        index.keys().map(String::as_str).collect::<Vec<_>>(),
        ["arm", "leg", "parts"],
        "the Name Index holds every name of the bundle, ascending by name"
    );

    let files = entries(&vfs, "/assets/parts");
    for (name, asset) in &index {
        let asset = asset.as_str().expect("a name reaches an Asset Id");
        assert!(is_asset_id(asset), "{name} reaches no Asset Id: {asset}");
        assert!(
            files.iter().any(|file| file == asset),
            "the Name Index names the Debug Mode Asset of {name}: {asset}"
        );
    }
}

#[test]
fn a_release_cook_writes_a_bundle_and_no_debug_bundle() {
    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/sky.asset");
    let _: ImageAsset = named(&bytes, "sky");
    assert!(
        vfs.read_dir(&VfsPath::new("/assets/sky").unwrap()).is_err(),
        "a Release cook writes no Debug Bundle"
    );
}

/// Decodes the Image Asset that the Debug Bundle at `bundle` holds under
/// `name`, with the Asset Id of its Debug Mode Asset.
fn debug_image(vfs: &Vfs, bundle: &str, name: &str) -> (String, ImageAsset) {
    use speedy::Readable as _;

    let text = String::from_utf8(asset_bytes(vfs, &format!("{bundle}/index.toml")))
        .expect("the Name Index is text");
    let index: toml::Table = text.parse().expect("the Name Index is TOML");
    let id = index
        .get(name)
        .unwrap_or_else(|| panic!("the Name Index names no {name}"))
        .as_str()
        .expect("a name reaches an Asset Id")
        .to_owned();
    let bytes = asset_bytes(vfs, &format!("{bundle}/{id}"));
    let image = ImageAsset::read_from_buffer(&bytes[assets::debug::HEADER_LEN..])
        .expect("the payload of a Debug Mode Asset decodes");
    (id, image)
}

#[test]
fn both_cook_modes_store_the_compressed_format_that_the_settings_ask_for() {
    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        compressed_image_config("sky", "content/sky.png", true).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    let (id, debug) = debug_image(&vfs, "/assets/sky", "sky");
    assert_eq!(
        debug.format(),
        vk::Format::BC7_SRGB_BLOCK,
        "a Debug cook follows the compression setting of the config"
    );
    assert_eq!(
        debug.mip_count(),
        u32::from(ImageAsset::full_mip_count(4, 4)),
        "the mip setting of the config stands in Debug mode"
    );

    cook(Arc::clone(&vfs)).expect("the same tree cooks in Release mode");

    let bytes = asset_bytes(&vfs, "/assets/sky.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");
    let reference = file
        .find("sky")
        .expect("the Bundle names the texture by its Root Asset name");
    assert_eq!(
        reference.id().to_string(),
        id,
        "one Member keeps one Asset Id across both modes"
    );
    let release: ImageAsset = file.load(reference).expect("the texture loads");
    assert_eq!(
        release.format(),
        vk::Format::BC7_SRGB_BLOCK,
        "a Release cook of the same texture stores the compressed format"
    );
    assert_eq!(
        release.mip_count(),
        debug.mip_count(),
        "the mip setting is honoured in both modes"
    );
}

#[test]
fn a_texture_that_asks_for_no_mips_stores_one_level_in_both_modes() {
    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        compressed_image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let (_, debug) = debug_image(&vfs, "/assets/sky", "sky");
    assert_eq!(
        debug.mip_count(),
        1,
        "a Debug cook honours a config that asks for no Mip Levels"
    );

    cook(Arc::clone(&vfs)).expect("the same tree cooks in Release mode");
    let release: ImageAsset = named(&asset_bytes(&vfs, "/assets/sky.asset"), "sky");
    assert_eq!(
        release.mip_count(),
        1,
        "a Release cook honours a config that asks for no Mip Levels"
    );
}

/// One event that a cook reported, as a test collects it.
#[derive(Debug, PartialEq, Eq)]
enum Event {
    CookStarted {
        at: Duration,
    },
    BundleStarted {
        output: String,
        at: Duration,
    },
    MemberSettled {
        id: AssetId,
        source: String,
        outcome: MemberOutcome,
        at: Duration,
        took: Duration,
    },
    MemberFailed {
        id: AssetId,
        source: String,
        bundle: String,
        at: Duration,
    },
    BundleFinished {
        output: String,
        packed: usize,
        current: usize,
        members: usize,
        at: Duration,
        took: Duration,
    },
    CookFinished {
        at: Duration,
    },
}

/// The report that a test collects the events of.
#[derive(Default)]
struct Report {
    events: Mutex<Vec<Event>>,
}

impl CookReport for Report {
    fn cook_started(&self, at: Duration) {
        self.events.lock().push(Event::CookStarted { at });
    }

    fn bundle_started(&self, output: &VfsPath, at: Duration) {
        self.events.lock().push(Event::BundleStarted {
            output: output.as_str().to_owned(),
            at,
        });
    }

    fn member_settled(&self, member: MemberSettled<'_>) {
        self.events.lock().push(Event::MemberSettled {
            id: member.id,
            source: member.source.as_str().to_owned(),
            outcome: member.outcome,
            at: member.at,
            took: member.took,
        });
    }

    fn member_failed(&self, member: MemberFailed<'_>) {
        self.events.lock().push(Event::MemberFailed {
            id: member.id,
            source: member.source.as_str().to_owned(),
            bundle: member.bundle.as_str().to_owned(),
            at: member.at,
        });
    }

    fn bundle_finished(&self, bundle: BundleFinished<'_>) {
        self.events.lock().push(Event::BundleFinished {
            output: bundle.output.as_str().to_owned(),
            packed: bundle.packed,
            current: bundle.current,
            members: bundle.members,
            at: bundle.at,
            took: bundle.took,
        });
    }

    fn cook_finished(&self, at: Duration) {
        self.events.lock().push(Event::CookFinished { at });
    }
}

/// Cooks the tree of `vfs` and returns every event that the cook reported.
fn cook_reported(vfs: Arc<Vfs>) -> (Result<CookOutcome, CookFailuresError>, Vec<Event>) {
    compose_script(&vfs);
    let recorder = Arc::new(Report::default());
    let report: Arc<dyn CookReport> = Arc::clone(&recorder) as Arc<dyn CookReport>;
    let result = AssetCooker::new(
        Arc::clone(&vfs),
        VfsPath::new("/assets.lua").unwrap(),
        VfsPath::new("/assets").unwrap(),
        Arc::new(ProcessorRegistry::new()),
    )
    .expect("the cooker starts")
    .with_report(report)
    .cook();
    let events = std::mem::take(&mut *recorder.events.lock());
    (result, events)
}

#[test]
fn a_cook_reports_one_start_and_one_finish_for_each_bundle() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/hero.lua",
        image_config("hero", "content/hero.png", false).as_bytes(),
    );
    save(&vfs, "/content/hero.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );
    save(&vfs, "/content/sky.png", &png());

    let (result, events) = cook_reported(Arc::clone(&vfs));
    result.expect("the tree cooks");

    assert_eq!(
        events.first(),
        Some(&Event::CookStarted { at: Duration::ZERO }),
        "the cook reports that it started before anything else: {events:?}"
    );
    assert!(
        matches!(events.last(), Some(Event::CookFinished { .. })),
        "the cook reports that it finished after everything else: {events:?}"
    );

    for output in ["/assets/hero.asset", "/assets/sky.asset"] {
        let started = events
            .iter()
            .filter(
                |event| matches!(event, Event::BundleStarted { output: path, .. } if path == output),
            )
            .count();
        let finished = events
            .iter()
            .filter(
                |event| matches!(event, Event::BundleFinished { output: path, .. } if path == output),
            )
            .count();
        assert_eq!(
            started, 1,
            "the cook reports one start of {output}: {events:?}"
        );
        assert_eq!(
            finished, 1,
            "the cook reports one finish of {output}: {events:?}"
        );
    }
}

#[test]
fn a_cook_reports_when_each_event_happened_and_how_long_it_took() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );
    save(&vfs, "/content/sky.png", &png());

    let (result, events) = cook_reported(Arc::clone(&vfs));
    result.expect("the tree cooks");

    let Some(Event::CookFinished { at: cook_at }) = events.last() else {
        panic!("the cook reports that it finished: {events:?}");
    };
    let cook_at = *cook_at;
    let mut bundles = 0;
    for event in &events {
        match event {
            Event::MemberSettled { at, took, .. } => {
                assert!(
                    *took <= *at,
                    "a Member takes no longer than the moment it settled: {event:?}"
                );
                assert!(
                    *at <= cook_at,
                    "a Member settles before the cook finishes: {event:?} at {cook_at:?}"
                );
            }
            Event::BundleFinished {
                output,
                packed,
                current,
                members,
                at,
                took,
            } => {
                bundles += 1;
                assert_eq!(
                    *members,
                    packed + current,
                    "a Bundle that packs every Member counts every Member: {output}"
                );
                assert!(
                    *took <= *at,
                    "a Bundle takes no longer than the moment it finished: {output}"
                );
                assert!(
                    *at <= cook_at,
                    "a Bundle finishes before the cook finishes: {output} at {at:?} against {cook_at:?}"
                );
            }
            Event::BundleStarted { at, .. } => {
                assert!(
                    *at <= cook_at,
                    "a Bundle starts before the cook finishes: {event:?} at {cook_at:?}"
                );
            }
            _ => {}
        }
    }
    assert_eq!(bundles, 2, "the cook reports the two Bundles that it wrote");
}

#[test]
fn a_settled_member_reports_its_id_its_source_and_that_it_packed() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );
    let gltf = textured_glb(
        &[
            ("albedo", None, colored_png([255, 0, 0, 255])),
            ("rough", None, colored_png([0, 255, 0, 255])),
        ],
        &[(Some(0), None), (Some(1), None)],
    );
    save(&vfs, "/content/hero.gltf", &gltf);

    let (result, events) = cook_reported(Arc::clone(&vfs));
    result.expect("the tree cooks");

    let bytes = asset_bytes(&vfs, "/assets/hero.asset");
    let file = AssetFile::open(&bytes).expect("the file is a bundle");

    let mut reported: Vec<AssetId> = events
        .iter()
        .filter_map(|event| match event {
            Event::MemberSettled { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let mut written: Vec<AssetId> = file.members().map(|member| member.id()).collect();
    reported.sort_unstable();
    written.sort_unstable();
    assert_eq!(
        reported, written,
        "the cook reports every Member of the Bundle, and no other: {events:?}"
    );

    for event in &events {
        if let Event::MemberSettled {
            source, outcome, ..
        } = event
        {
            assert_eq!(
                source, "/content/hero.gltf",
                "a Member reports the source file that it was packed from: {events:?}"
            );
            assert_eq!(
                *outcome,
                MemberOutcome::Packed,
                "a Release cook packs every Member: {events:?}"
            );
        }
    }

    let finished = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::BundleFinished { output, packed, current, .. }
                    if output == "/assets/hero.asset" && *packed == reported.len() && *current == 0
            )
        })
        .count();
    assert_eq!(
        finished, 1,
        "the Bundle finishes with the count that it packed and no Member current: {events:?}"
    );
}

#[test]
fn a_debug_cook_leaves_the_bundle_of_its_config_in_place() {
    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook(Arc::clone(&vfs)).expect("the tree cooks");
    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    let bytes = asset_bytes(&vfs, "/assets/sky.asset");
    let _: ImageAsset = named(&bytes, "sky");
    assert!(
        entries(&vfs, "/assets/sky")
            .iter()
            .any(|name| name == "index.toml"),
        "the Debug cook writes the Debug Bundle beside the Bundle"
    );
}

#[test]
fn a_release_cook_leaves_the_debug_bundle_in_place_and_warns() {
    capture_records();
    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let names = entries(&vfs, "/assets/sky");
    assert!(
        names.iter().any(|name| name == "index.toml"),
        "a Release cook leaves the Debug Bundle in place: {names:?}"
    );
    assert!(
        records()
            .iter()
            .any(|record| record.contains("/assets/sky.asset")),
        "a Release cook warns that the game reads the Debug Bundle beside its Bundle: {:?}",
        records()
    );
}

#[test]
fn a_config_that_left_the_project_loses_both_forms() {
    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );

    cook(Arc::clone(&vfs)).expect("the tree cooks");
    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    vfs.remove(&VfsPath::new("/declarations/sky.lua").unwrap())
        .expect("the project removes the script entry");

    cook(Arc::clone(&vfs)).expect("the tree of the config that stays cooks");

    assert!(
        vfs.load(&VfsPath::new("/assets/sky.asset").unwrap())
            .is_err(),
        "a config that left the project loses its Bundle"
    );
    assert!(
        entries(&vfs, "/assets/sky").is_empty(),
        "a config that left the project loses its Debug Bundle"
    );
}

/// A VFS whose root is the physical directory of `directory`.
///
/// The Bundle Record of a Debug Bundle is a database that a library opens itself,
/// so a cook reaches it through a physical directory and not through an in-memory
/// source.
fn directory_vfs(directory: &tempfile::TempDir) -> Arc<Vfs> {
    let source = vfs::DirSource::writable(directory.path()).expect("the directory opens");
    let mut builder =
        Vfs::builder("assets-pipeline-tests", "assets-pipeline").expect("the builder holds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the mount point holds"),
        sources: vec![Arc::new(source)],
    });
    Arc::new(builder.build())
}

/// The name of the Bundle Record of a Debug Bundle.
const RECORD_FILE: &str = "bundle.db";

/// Cooks the config tree of `vfs` in Debug mode, and returns every event that the
/// cook reported.
fn cook_debug_reported(vfs: Arc<Vfs>) -> (Result<CookOutcome, CookFailuresError>, Vec<Event>) {
    compose_script(&vfs);
    let recorder = Arc::new(Report::default());
    let report: Arc<dyn CookReport> = Arc::clone(&recorder) as Arc<dyn CookReport>;
    let result = AssetCooker::new(
        Arc::clone(&vfs),
        VfsPath::new("/assets.lua").unwrap(),
        VfsPath::new("/assets").unwrap(),
        Arc::new(ProcessorRegistry::new()),
    )
    .expect("the cooker starts")
    .with_mode(CookMode::Debug)
    .with_report(report)
    .cook();
    let events = std::mem::take(&mut *recorder.events.lock());
    (result, events)
}

/// Returns the bytes of every file of the directory at `path`, by name.
fn directory_files(vfs: &Vfs, path: &str) -> std::collections::BTreeMap<String, Vec<u8>> {
    entries(vfs, path)
        .into_iter()
        .map(|name| {
            let bytes = asset_bytes(vfs, &format!("{path}/{name}"));
            (name, bytes)
        })
        .collect()
}

/// Returns the bytes of every file of the Debug Bundle at `path` except its Bundle
/// Record, by name.
///
/// A database writes its own pages, so the bytes of the record follow the writes of
/// SQLite and not the Members that the cook packed.
fn bundle_files(vfs: &Vfs, path: &str) -> std::collections::BTreeMap<String, Vec<u8>> {
    directory_files(vfs, path)
        .into_iter()
        .filter(|(name, _)| name != RECORD_FILE)
        .collect()
}

/// Returns the Asset Ids of the Members that a cook packed, in ascending order.
fn packed_members(events: &[Event]) -> Vec<AssetId> {
    let mut ids: Vec<AssetId> = events
        .iter()
        .filter_map(|event| match event {
            Event::MemberSettled {
                id,
                outcome: MemberOutcome::Packed,
                ..
            } => Some(*id),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    ids
}

/// Returns the Members that a cook reported as failed: the Asset Id, the source
/// and the Bundle of each one, in the order that the cook reported them.
fn failed_members(events: &[Event]) -> Vec<(AssetId, &str, &str)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::MemberFailed {
                id, source, bundle, ..
            } => Some((*id, source.as_str(), bundle.as_str())),
            _ => None,
        })
        .collect()
}

/// Returns the Name Index of the Debug Bundle at `path` as a table.
fn name_index(vfs: &Vfs, path: &str) -> toml::Table {
    let text = String::from_utf8(asset_bytes(vfs, &format!("{path}/index.toml")))
        .expect("the Name Index is text");
    text.parse().expect("the Name Index is TOML")
}

/// Returns the Asset Ids of the Members that a cook found current, in ascending
/// order.
fn current_members(events: &[Event]) -> Vec<AssetId> {
    let mut ids: Vec<AssetId> = events
        .iter()
        .filter_map(|event| match event {
            Event::MemberSettled {
                id,
                outcome: MemberOutcome::Current,
                ..
            } => Some(*id),
            _ => None,
        })
        .collect();
    ids.sort_unstable();
    ids
}

/// The Root Declarations of two Image Root Assets.
fn two_image_config(first: (&str, &str), second: (&str, &str)) -> String {
    format!(
        "{}{}",
        image_config(first.0, first.1, false),
        image_config(second.0, second.1, false)
    )
}

/// Returns the name of the Debug Mode Asset of the Debug Bundle at `path` that is
/// not the Name Index or the Bundle Record.
fn debug_asset(vfs: &Vfs, path: &str) -> String {
    entries(vfs, path)
        .into_iter()
        .find(|name| name != "index.toml" && name != RECORD_FILE)
        .expect("the Debug Bundle holds a Debug Mode Asset")
}

#[test]
fn a_second_debug_cook_packs_no_member_and_leaves_every_file_identical() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let first = bundle_files(&vfs, "/assets/sky");
    assert!(
        entries(&vfs, "/assets/sky")
            .iter()
            .any(|name| name == RECORD_FILE),
        "a Debug Bundle keeps its Bundle Record beside its Debug Mode Assets"
    );

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert!(
        packed_members(&events).is_empty(),
        "a second cook of an unchanged project packs no Member: {events:?}"
    );
    assert_eq!(
        current_members(&events).len(),
        1,
        "a second cook of an unchanged project keeps every Member: {events:?}"
    );
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::BundleFinished {
                output,
                packed: 0,
                current: 1,
                ..
            } if output == "/assets/sky"
        )),
        "the Debug Bundle finishes with nothing packed and one Member current: {events:?}"
    );
    assert_eq!(
        bundle_files(&vfs, "/assets/sky"),
        first,
        "a cook that packs nothing leaves every file of the Debug Bundle identical"
    );
}

#[test]
fn a_changed_source_packs_exactly_the_member_that_reads_it() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(&vfs, "/content/rock.png", &png());
    save(
        &vfs,
        "/declarations/level.lua",
        two_image_config(("sky", "content/sky.png"), ("rock", "content/rock.png")).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    save(&vfs, "/content/sky.png", &colored_png([9, 9, 9, 255]));

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    let packed = packed_members(&events);
    let current = current_members(&events);
    assert_eq!(
        packed.len(),
        1,
        "a changed source packs exactly the Member that reads it: {events:?}"
    );
    assert_eq!(
        current.len(),
        1,
        "a Member whose source did not change is current: {events:?}"
    );
    assert!(
        packed.iter().all(|id| !current.contains(id)),
        "a Member is packed or current and never both: {events:?}"
    );
}

#[test]
fn a_deleted_debug_mode_asset_is_packed_again() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let asset = debug_asset(&vfs, "/assets/sky");
    vfs.remove(&VfsPath::new(format!("/assets/sky/{asset}")).unwrap())
        .expect("the Debug Mode Asset removes");

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert_eq!(
        packed_members(&events).len(),
        1,
        "a missing Debug Mode Asset is packed again: {events:?}"
    );
    assert!(
        current_members(&events).is_empty(),
        "a Member whose Debug Mode Asset is missing is not current: {events:?}"
    );
    assert!(
        entries(&vfs, "/assets/sky").contains(&asset),
        "the cook writes the Debug Mode Asset that was missing"
    );
}

#[test]
fn a_deleted_record_packs_every_member() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    vfs.remove(&VfsPath::new(format!("/assets/sky/{RECORD_FILE}")).unwrap())
        .expect("the record removes");

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert_eq!(
        packed_members(&events).len(),
        1,
        "a deleted record packs every Member: {events:?}"
    );
    assert!(
        current_members(&events).is_empty(),
        "a deleted record keeps nothing: {events:?}"
    );
}

#[test]
fn a_corrupted_record_packs_every_member() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    save(
        &vfs,
        &format!("/assets/sky/{RECORD_FILE}"),
        b"not a database",
    );

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert_eq!(
        packed_members(&events).len(),
        1,
        "a corrupted record packs every Member: {events:?}"
    );
    assert!(
        current_members(&events).is_empty(),
        "a corrupted record keeps nothing: {events:?}"
    );
}

#[test]
fn a_record_that_a_cook_left_dirty_packs_every_member() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    // A cook that stops before it commits leaves the record dirty, so the next cook
    // cannot tell a file that it wrote from a file that the last cook wrote.
    save(
        &vfs,
        "/content/parts.gltf",
        &collection_glb(
            &[("hero", 0)],
            &[CollectionImage::Embedded(colored_png([5, 5, 5, 255]))],
        ),
    );
    save(&vfs, "/content/hero.png", &png());
    save(
        &vfs,
        "/declarations/hero.lua",
        format!(
            "{}{}",
            collection_config("parts", "content/parts.gltf"),
            image_config("hero", "content/hero.png", false)
        )
        .as_bytes(),
    );
    only(cook_debug(Arc::clone(&vfs)));
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    let mut members: Vec<AssetId> = entries(&vfs, "/assets/hero")
        .iter()
        .filter_map(|name| AssetId::from_hex(name))
        .collect();
    members.sort_unstable();
    assert_eq!(
        packed_members(&events),
        members,
        "a record that a cook left dirty packs every Member of the bundle: {events:?}"
    );
    assert!(
        current_members(&events).is_empty(),
        "a record that a cook left dirty finds no Member current: {events:?}"
    );
}

#[test]
fn a_renamed_root_appears_under_its_new_name_after_a_cook_that_packs_nothing() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/hero.gltf", triangle_gltf().as_bytes());
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("champion", "content/hero.gltf", "root").as_bytes(),
    );

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert!(
        packed_members(&events).is_empty(),
        "a renamed root costs no pack: {events:?}"
    );
    let text = String::from_utf8(asset_bytes(&vfs, "/assets/hero/index.toml"))
        .expect("the Name Index is text");
    let index: toml::Table = text.parse().expect("the Name Index is TOML");
    assert_eq!(
        index.keys().map(String::as_str).collect::<Vec<_>>(),
        ["champion"],
        "the Name Index names the root by the name that its config gives it"
    );
}

#[test]
fn a_debug_cook_after_a_release_cook_keeps_every_member() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    cook(Arc::clone(&vfs)).expect("the tree cooks");

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert!(
        packed_members(&events).is_empty(),
        "a Release cook leaves the Bundle Record of a Debug Bundle alone: {events:?}"
    );
    assert!(
        vfs.load(&VfsPath::new("/assets/sky.asset").unwrap())
            .is_ok(),
        "the Release cook leaves the Bundle of the config"
    );
}

/// Returns the names that the Name Index of the Debug Bundle at `bundle` gives,
/// ascending by name.
fn index_names(vfs: &Vfs, bundle: &str) -> Vec<String> {
    name_index(vfs, bundle).keys().map(String::from).collect()
}

/// Returns the Asset Id that the Name Index of the Debug Bundle at `bundle`
/// gives `name`.
fn index_id(vfs: &Vfs, bundle: &str, name: &str) -> String {
    name_index(vfs, bundle)
        .get(name)
        .unwrap_or_else(|| panic!("the Name Index names no {name}"))
        .as_str()
        .expect("a name reaches an Asset Id")
        .to_owned()
}

/// Returns the Asset Ids of the Debug Mode Assets of the Debug Bundle at
/// `bundle` that no name reaches, ascending by Asset Id.
fn unnamed_ids(vfs: &Vfs, bundle: &str) -> Vec<String> {
    let named: std::collections::BTreeSet<String> = name_index(vfs, bundle)
        .values()
        .map(|id| id.as_str().expect("a name reaches an Asset Id").to_owned())
        .collect();
    entries(vfs, bundle)
        .into_iter()
        .filter(|name| assets::debug::names_member(name) && !named.contains(name))
        .collect()
}

/// Decodes the Image Asset that the Debug Mode Asset `id` of the Debug Bundle at
/// `bundle` holds.
fn debug_image_of(vfs: &Vfs, bundle: &str, id: &str) -> ImageAsset {
    use speedy::Readable as _;

    let bytes = asset_bytes(vfs, &format!("{bundle}/{id}"));
    ImageAsset::read_from_buffer(&bytes[assets::debug::HEADER_LEN..])
        .expect("the payload of a Debug Mode Asset decodes")
}

#[test]
fn a_member_that_a_config_no_longer_requests_loses_its_file_and_its_name() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(&vfs, "/content/rock.png", &png());
    save(
        &vfs,
        "/declarations/level.lua",
        two_image_config(("sky", "content/sky.png"), ("rock", "content/rock.png")).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let rock = index_id(&vfs, "/assets/level", "rock");
    let sky = index_id(&vfs, "/assets/level", "sky");
    save(
        &vfs,
        "/declarations/level.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode again");

    let names = entries(&vfs, "/assets/level");
    assert!(
        !names.contains(&rock),
        "a Member that a config no longer requests loses its file: {names:?}"
    );
    assert!(
        names.contains(&sky),
        "a Member that the config still requests keeps its file: {names:?}"
    );
    assert_eq!(
        index_names(&vfs, "/assets/level"),
        ["sky"],
        "the Name Index names the Root Asset that the config declares and no other"
    );

    save(
        &vfs,
        "/declarations/level.lua",
        two_image_config(("sky", "content/sky.png"), ("rock", "content/rock.png")).as_bytes(),
    );
    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    let packed: Vec<String> = packed_members(&events)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(
        packed.contains(&rock),
        "a Member that left the Debug Bundle holds no row, so the cook packs it again: {events:?}"
    );
}

#[test]
fn a_member_that_a_root_reaches_through_a_dependency_edge_stays() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 0)],
        &[CollectionImage::Embedded(colored_png([3, 4, 5, 255]))],
    );
    save(&vfs, "/content/parts.gltf", &gltf);
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let before = bundle_files(&vfs, "/assets/parts");
    assert_eq!(
        before.len(),
        5,
        "the Debug Bundle holds the Name Index and one Debug Mode Asset per Member: {:?}",
        before.keys().collect::<Vec<_>>()
    );

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert!(
        packed_members(&events).is_empty(),
        "a cook of an unchanged project packs no Member: {events:?}"
    );
    assert_eq!(
        bundle_files(&vfs, "/assets/parts"),
        before,
        "a Member that a Root Asset reaches through a Dependency Edge stays, however many edges lie between them"
    );
}

#[test]
fn a_dependency_edge_keeps_the_image_that_a_model_still_reads() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(
        &vfs,
        "/content/parts.gltf",
        &collection_glb(
            &[("leg", 0), ("arm", 1)],
            &[
                CollectionImage::Embedded(png()),
                CollectionImage::Embedded(colored_png([2, 2, 2, 255])),
            ],
        ),
    );
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let arm = index_id(&vfs, "/assets/parts", "arm");
    assert_eq!(
        unnamed_ids(&vfs, "/assets/parts").len(),
        2,
        "the Debug Bundle holds the image that each Model reads"
    );

    save(
        &vfs,
        "/content/parts.gltf",
        &collection_glb(&[("leg", 0)], &[CollectionImage::Embedded(png())]),
    );
    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode again");

    let names = entries(&vfs, "/assets/parts");
    assert!(
        !names.contains(&arm),
        "a Model that the source no longer holds loses its file: {names:?}"
    );
    let images = unnamed_ids(&vfs, "/assets/parts");
    assert_eq!(
        images.len(),
        1,
        "the image that no Model reads any more loses its file: {images:?}"
    );
    assert!(
        matches!(
            debug_image_of(&vfs, "/assets/parts", &images[0]).size(),
            backend::ImageSize::Image2D(4, 4)
        ),
        "the image that a Model still reads stays, because a Dependency Edge reaches it"
    );
    assert_eq!(
        index_names(&vfs, "/assets/parts"),
        ["leg", "parts"],
        "the Name Index names the Root Asset and the Model that it reaches"
    );
}

/// A source that refuses the removal of one file once and passes every other
/// operation on.
struct RefusingOnceSource {
    inner: vfs::DirSource,
    frozen: Arc<Mutex<Option<String>>>,
}

impl Source for RefusingOnceSource {
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        self.inner.read(path)
    }

    fn read_dir(&self, path: &RelPath<'_>) -> io::Result<Vec<DirEntry>> {
        self.inner.read_dir(path)
    }

    fn write(&self, path: &RelPath<'_>, data: &[u8]) -> io::Result<()> {
        self.inner.write(path, data)
    }

    fn create_dir(&self, path: &RelPath<'_>) -> io::Result<()> {
        self.inner.create_dir(path)
    }

    fn directory(&self) -> Option<&std::path::Path> {
        self.inner.directory()
    }

    fn remove(&self, path: &RelPath<'_>) -> io::Result<()> {
        let mut frozen = self.frozen.lock();
        if frozen.as_deref() == Some(path.as_str()) {
            *frozen = None;
            return Err(io::Error::other("the file does not remove"));
        }
        drop(frozen);
        self.inner.remove(path)
    }
}

/// A VFS whose root is the physical directory of `directory`, with the handle
/// that names the file whose removal it refuses once.
fn refusing_once_vfs(directory: &tempfile::TempDir) -> (Arc<Vfs>, Arc<Mutex<Option<String>>>) {
    let frozen = Arc::new(Mutex::new(None));
    let source = Arc::new(RefusingOnceSource {
        inner: vfs::DirSource::writable(directory.path()).expect("the directory opens"),
        frozen: Arc::clone(&frozen),
    });
    let mut builder =
        Vfs::builder("assets-pipeline-tests", "assets-pipeline").expect("the builder holds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the mount point holds"),
        sources: vec![source],
    });
    (Arc::new(builder.build()), frozen)
}

#[test]
fn a_deletion_that_fails_leaves_the_next_cook_to_finish_it() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let (vfs, frozen) = refusing_once_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(&vfs, "/content/rock.png", &png());
    save(
        &vfs,
        "/declarations/level.lua",
        two_image_config(("sky", "content/sky.png"), ("rock", "content/rock.png")).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let rock = index_id(&vfs, "/assets/level", "rock");
    save(
        &vfs,
        "/declarations/level.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );
    *frozen.lock() = Some(format!("assets/level/{rock}"));

    cook_debug(Arc::clone(&vfs))
        .expect("a Debug Mode Asset that does not remove does not stop the cook");

    assert!(
        entries(&vfs, "/assets/level").contains(&rock),
        "a Debug Mode Asset that does not remove stays, and the next cook removes it"
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode again");

    assert!(
        !entries(&vfs, "/assets/level").contains(&rock),
        "the next cook removes the Debug Mode Asset whose row is gone"
    );
}

#[test]
fn a_member_that_fails_to_pack_keeps_its_debug_mode_asset() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(&vfs, "/content/rock.png", &png());
    save(
        &vfs,
        "/declarations/level.lua",
        two_image_config(("sky", "content/sky.png"), ("rock", "content/rock.png")).as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let before = bundle_files(&vfs, "/assets/level");

    save(&vfs, "/content/rock.png", b"this is no image");
    save(&vfs, "/content/sky.png", &colored_png([9, 9, 9, 255]));

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("a Debug cook keeps the Member that fails and finishes its Bundle");

    let failed = failed_members(&events);
    assert_eq!(
        failed.len(),
        1,
        "the cook reports one Member that failed: {events:?}"
    );
    let (id, source, bundle) = failed[0];
    assert_eq!(
        source, "/content/rock.png",
        "the cook reports the source of the Member that failed: {events:?}"
    );
    assert_eq!(
        bundle, "/assets/level",
        "the cook reports the Debug Bundle of the Member that failed: {events:?}"
    );

    let packed = packed_members(&events);
    assert_eq!(
        packed.len(),
        1,
        "the other Member of the Bundle still packs: {events:?}"
    );
    assert!(
        !packed.contains(&id),
        "a Member that failed does not pack: {events:?}"
    );

    let after = bundle_files(&vfs, "/assets/level");
    assert_eq!(
        after.get(&id.to_string()),
        before.get(&id.to_string()),
        "a Member that fails keeps the Debug Mode Asset of the last cook"
    );
    assert_ne!(
        after.get(&packed[0].to_string()),
        before.get(&packed[0].to_string()),
        "the other Member of the Bundle still updates"
    );

    let mut names: Vec<String> = name_index(&vfs, "/assets/level").keys().cloned().collect();
    names.sort();
    assert_eq!(
        names,
        ["rock", "sky"],
        "the Name Index keeps the name of a Member that failed"
    );

    save(&vfs, "/content/rock.png", &png());
    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert!(
        packed_members(&events).is_empty(),
        "the row of a Member that failed still holds the Source Hash that the last cook wrote: {events:?}"
    );
    assert!(
        current_members(&events).contains(&id),
        "a Member that failed keeps its row, so the source that it was packed from makes it current again: {events:?}"
    );
}

#[test]
fn a_new_root_whose_first_pack_fails_leaves_no_file_and_keeps_its_name() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(&vfs, "/content/rock.png", b"this is no image");
    save(
        &vfs,
        "/declarations/level.lua",
        two_image_config(("sky", "content/sky.png"), ("rock", "content/rock.png")).as_bytes(),
    );

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("a Debug cook finishes the Bundle of a Member that fails");

    let failed = failed_members(&events);
    assert_eq!(
        failed.len(),
        1,
        "the cook reports one Member that failed: {events:?}"
    );
    let (id, ..) = failed[0];
    assert_eq!(
        packed_members(&events).len(),
        1,
        "the other Member of the Bundle still packs: {events:?}"
    );
    assert!(
        !entries(&vfs, "/assets/level").contains(&id.to_string()),
        "a Member whose first pack fails leaves no Debug Mode Asset"
    );
    let mut names: Vec<String> = name_index(&vfs, "/assets/level").keys().cloned().collect();
    names.sort();
    assert_eq!(
        names,
        ["rock", "sky"],
        "the writer sets the name of every Root Asset, whether or not its Member packed"
    );
}

#[test]
fn a_debug_cook_packs_the_members_that_a_failed_request_does_not_stop() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(
        &vfs,
        "/declarations/parts.lua",
        collection_config("parts", "content/parts.gltf").as_bytes(),
    );
    let gltf = collection_glb(
        &[("leg", 0), ("arm", 1)],
        &[
            CollectionImage::Embedded(colored_png([1, 2, 3, 255])),
            CollectionImage::Embedded(b"not an image".to_vec()),
        ],
    );
    save(&vfs, "/content/parts.gltf", &gltf);

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("a Debug cook finishes the Bundle of a Member that fails");

    let failed = failed_members(&events);
    assert!(
        !failed.is_empty(),
        "the cook reports the Members that failed: {events:?}"
    );
    for (_, source, bundle) in &failed {
        assert_eq!(
            *source, "/content/parts.gltf",
            "the cook reports the source of a Member that failed: {events:?}"
        );
        assert_eq!(
            *bundle, "/assets/parts",
            "the cook reports the Debug Bundle of a Member that failed: {events:?}"
        );
    }
    assert!(
        events.iter().any(|event| matches!(
            event,
            Event::BundleFinished { output, .. } if output == "/assets/parts"
        )),
        "the Bundle of a Member that failed still finishes: {events:?}"
    );
    let mut names: Vec<String> = name_index(&vfs, "/assets/parts").keys().cloned().collect();
    names.sort();
    assert_eq!(
        names,
        ["parts"],
        "the Name Index names the Root Asset that packed and no Member that failed"
    );
}

/// The block that declares one Shader Root Asset of `source`, which runs as a
/// fragment shader.
fn shader_root(name: &str, source: &str) -> String {
    format!(
        "  {name} = {{ source = \"/{source}\", cook = Cook.shader, stage = \"fragment\", defines = {{}} }},\n"
    )
}

/// The text of the shader that the tinted shader includes.
const COMMON_SHADER: &str = "float4 tint() { return float4(1.0); }\n";

/// The text of a fragment shader that includes [`COMMON_SHADER`].
const TINTED_SHADER: &str = "#include \"common.slang\"\n[shader(\"fragment\")]\nfloat4 main() : SV_Target { return tint(); }\n";

/// The text of a fragment shader that includes no other file.
const PLAIN_SHADER: &str =
    "[shader(\"fragment\")]\nfloat4 main() : SV_Target { return float4(1.0); }\n";

/// Returns the Asset Id that the Name Index of the Debug Bundle at `bundle`
/// reaches `name` by.
fn indexed(vfs: &Vfs, bundle: &str, name: &str) -> String {
    let text = String::from_utf8(asset_bytes(vfs, &format!("{bundle}/index.toml")))
        .expect("the Name Index is text");
    let index: toml::Table = text.parse().expect("the Name Index is TOML");
    index
        .get(name)
        .unwrap_or_else(|| panic!("the Name Index names no {name}"))
        .as_str()
        .expect("a name reaches an Asset Id")
        .to_owned()
}

/// Returns the Asset Ids that `ids` name, as the Debug Bundle spells them.
fn spelled(ids: &[AssetId]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

#[test]
fn a_changed_shader_include_packs_the_shader_that_includes_it() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/shaders/common.slang", COMMON_SHADER.as_bytes());
    save(&vfs, "/shaders/tinted.slang", TINTED_SHADER.as_bytes());
    save(&vfs, "/shaders/plain.slang", PLAIN_SHADER.as_bytes());
    save(
        &vfs,
        "/declarations/shaders.lua",
        format!(
            "{}{}",
            shader_root("tinted", "shaders/tinted.slang"),
            shader_root("plain", "shaders/plain.slang")
        )
        .as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let (result, unchanged) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");
    assert!(
        packed_members(&unchanged).is_empty(),
        "a cook of an unchanged project packs nothing: {unchanged:?}"
    );

    save(
        &vfs,
        "/shaders/common.slang",
        "float4 tint() { return float4(0.5); }\n".as_bytes(),
    );

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert_eq!(
        spelled(&packed_members(&events)),
        [indexed(&vfs, "/assets/shaders", "tinted")],
        "a changed include packs the shader that includes it: {events:?}"
    );
    assert_eq!(
        spelled(&current_members(&events)),
        [indexed(&vfs, "/assets/shaders", "plain")],
        "a shader that reads no changed file is current: {events:?}"
    );
}

/// A glTF whose one triangle and one image lie in the file that `scene.bin`
/// names beside it, so a changed image reaches a Model through a file that its
/// Bundle Config does not name.
fn external_buffer_gltf(image: &[u8]) -> (String, Vec<u8>) {
    let mut bin = Vec::new();
    bin.extend_from_slice(image);
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let position_offset = bin.len();
    for position in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        for component in position {
            bin.extend_from_slice(&component.to_le_bytes());
        }
    }
    let index_offset = bin.len();
    for index in [0u32, 1, 2] {
        bin.extend_from_slice(&index.to_le_bytes());
    }

    let json = format!(
        concat!(
            r#"{{"asset":{{"version":"2.0"}},"#,
            r#""buffers":[{{"byteLength":{length},"uri":"scene.bin"}}],"#,
            r#""bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{image_length}}},"#,
            r#"{{"buffer":0,"byteOffset":{position_offset},"byteLength":36}},"#,
            r#"{{"buffer":0,"byteOffset":{index_offset},"byteLength":12}}],"#,
            r#""accessors":["#,
            r#"{{"bufferView":1,"componentType":5126,"count":3,"type":"VEC3","min":[0.0,0.0,0.0],"max":[1.0,1.0,0.0]}},"#,
            r#"{{"bufferView":2,"componentType":5125,"count":3,"type":"SCALAR"}}],"#,
            r#""images":[{{"name":"albedo","bufferView":0,"mimeType":"image/png"}}],"#,
            r#""textures":[{{"source":0}}],"#,
            r#""materials":[{{"name":"m0","pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}},"metallicFactor":1.0,"roughnessFactor":1.0}}}}],"#,
            r#""meshes":[{{"name":"triangle","primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":0}}]}}],"#,
            r#""nodes":[{{"name":"root","mesh":0}}],"#,
            r#""scenes":[{{"nodes":[0]}}],"scene":0}}"#
        ),
        length = bin.len(),
        image_length = image.len(),
        position_offset = position_offset,
        index_offset = index_offset,
    );
    (json, bin)
}

#[test]
fn a_changed_image_that_a_model_reads_packs_that_model() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    let (json, bin) = external_buffer_gltf(&colored_png([1, 2, 3, 255]));
    save(&vfs, "/content/hero.gltf", json.as_bytes());
    save(&vfs, "/content/scene.bin", &bin);
    save(
        &vfs,
        "/declarations/hero.lua",
        model_config("hero", "content/hero.gltf", "root").as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let (result, unchanged) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");
    assert!(
        packed_members(&unchanged).is_empty(),
        "a cook of an unchanged project packs nothing: {unchanged:?}"
    );

    let (_, bin) = external_buffer_gltf(&colored_png([9, 8, 7, 255]));
    save(&vfs, "/content/scene.bin", &bin);

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert!(
        spelled(&packed_members(&events)).contains(&indexed(&vfs, "/assets/hero", "hero")),
        "a changed image that a model reads packs that model: {events:?}"
    );
}

/// A source that counts the reads of one file of a physical directory and passes
/// every other operation on.
///
/// A Bundle Record is a database that a library opens itself, so a cook that
/// keeps one reads through a physical directory.
struct CountingDir {
    inner: vfs::DirSource,
    counted: String,
    reads: AtomicUsize,
}

impl CountingDir {
    /// Opens the directory of `root`, counting the reads of `counted`.
    fn new(root: &std::path::Path, counted: &str) -> Self {
        Self {
            inner: vfs::DirSource::writable(root).expect("the directory opens"),
            counted: counted.to_owned(),
            reads: AtomicUsize::new(0),
        }
    }

    /// Returns the number of times that the counted file was read.
    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    /// Forgets every read of the counted file.
    fn reset(&self) {
        self.reads.store(0, Ordering::SeqCst);
    }
}

impl Source for CountingDir {
    fn read(&self, path: &RelPath<'_>) -> io::Result<Bytes> {
        if path.as_str() == self.counted {
            self.reads.fetch_add(1, Ordering::SeqCst);
        }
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

    fn create_dir(&self, path: &RelPath<'_>) -> io::Result<()> {
        self.inner.create_dir(path)
    }

    fn directory(&self) -> Option<&std::path::Path> {
        self.inner.directory()
    }
}

/// A VFS whose root is `source`.
fn counting_dir_vfs(source: Arc<CountingDir>) -> Arc<Vfs> {
    let mut builder =
        Vfs::builder("assets-pipeline-tests", "assets-pipeline").expect("the builder holds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the mount point holds"),
        sources: vec![source],
    });
    Arc::new(builder.build())
}

#[test]
fn a_file_that_two_members_read_is_hashed_once_per_cook() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let source = Arc::new(CountingDir::new(directory.path(), "shaders/common.slang"));
    let vfs = counting_dir_vfs(Arc::clone(&source));
    save(&vfs, "/shaders/common.slang", COMMON_SHADER.as_bytes());
    save(&vfs, "/shaders/tinted.slang", TINTED_SHADER.as_bytes());
    save(&vfs, "/shaders/other.slang", TINTED_SHADER.as_bytes());
    save(
        &vfs,
        "/declarations/one.lua",
        shader_root("tinted", "shaders/tinted.slang").as_bytes(),
    );
    save(
        &vfs,
        "/declarations/two.lua",
        shader_root("other", "shaders/other.slang").as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    source.reset();

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert!(
        packed_members(&events).is_empty(),
        "a cook of an unchanged project packs nothing: {events:?}"
    );
    assert_eq!(
        source.reads(),
        3,
        "the two imports read the include once each and the cook hashes it once, so a hash per Bundle would read it four times"
    );
}

/// The block that declares one Image Root Asset of `source`, which stores no
/// Mip Levels.
fn image_root(name: &str, source: &str) -> String {
    image_config(name, source, false)
}

#[test]
fn a_member_records_the_files_that_it_reads_and_no_other() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/shaders/common.slang", COMMON_SHADER.as_bytes());
    save(&vfs, "/shaders/tinted.slang", TINTED_SHADER.as_bytes());
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/level.lua",
        format!(
            "{}{}",
            shader_root("tinted", "shaders/tinted.slang"),
            image_root("sky", "content/sky.png")
        )
        .as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let tinted = indexed(&vfs, "/assets/level", "tinted");
    let sky = indexed(&vfs, "/assets/level", "sky");
    assert_ne!(tinted, sky, "the two Members carry two Asset Ids");

    save(&vfs, "/content/sky.png", &colored_png([7, 7, 7, 255]));
    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");
    assert_eq!(
        spelled(&packed_members(&events)),
        vec![sky.clone()],
        "a changed image packs the image and no other Member: {events:?}"
    );
    assert_eq!(
        spelled(&current_members(&events)),
        vec![tinted.clone()],
        "a Member that reads no changed file is current: {events:?}"
    );

    save(
        &vfs,
        "/shaders/common.slang",
        "float4 tint() { return float4(0.25); }\n".as_bytes(),
    );
    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");
    assert_eq!(
        spelled(&packed_members(&events)),
        [tinted],
        "a changed include packs the shader that includes it: {events:?}"
    );
    assert_eq!(
        spelled(&current_members(&events)),
        [sky],
        "a Member packed from one file records that file and no other: {events:?}"
    );
}

#[test]
fn a_changed_image_that_a_collection_reads_packs_its_models() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    let (json, bin) = external_buffer_gltf(&colored_png([1, 2, 3, 255]));
    save(&vfs, "/content/hero.gltf", json.as_bytes());
    save(&vfs, "/content/scene.bin", &bin);
    save(
        &vfs,
        "/declarations/hero.lua",
        collection_config("hero", "content/hero.gltf").as_bytes(),
    );

    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");
    let model = indexed(&vfs, "/assets/hero", "root");

    let (_, bin) = external_buffer_gltf(&colored_png([9, 8, 7, 255]));
    save(&vfs, "/content/scene.bin", &bin);

    let (result, events) = cook_debug_reported(Arc::clone(&vfs));
    result.expect("the tree cooks in Debug mode again");

    assert!(
        spelled(&packed_members(&events)).contains(&model),
        "a changed image that a Model of a collection reads packs that Model: {events:?}"
    );
}

/// Returns the freshness that a validation of the Bundle at `path` reports.
fn freshness(vfs: Arc<Vfs>, path: &str) -> Freshness {
    let bundle = VfsPath::new(path).expect("the Bundle path holds");
    let name = path
        .rsplit('/')
        .next()
        .expect("the path names a Bundle")
        .trim_end_matches(".asset")
        .to_owned();
    let registry = ProcessorRegistry::new();
    let plan = script::execute(
        Arc::clone(&vfs),
        &VfsPath::new("/assets.lua").expect("the script path holds"),
        &registry,
        CookMode::Release,
    )
    .expect("the Asset Script resolves");
    let declared = plan
        .bundles()
        .iter()
        .find(|declared| declared.name().as_str() == name)
        .expect("the script declares the Bundle");
    Validator::new(Arc::clone(&vfs))
        .validate_roots(&bundle, declared.roots())
        .freshness
}

#[test]
fn a_debug_bundle_whose_member_is_current_reports_no_stale_member() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );
    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    assert_eq!(
        freshness(Arc::clone(&vfs), "/assets/sky"),
        Freshness::Checked { stale: Vec::new() },
        "a Member that the cook packed and that no source change followed is current"
    );
}

#[test]
fn a_debug_bundle_whose_source_changed_reports_that_member_as_stale() {
    let directory = tempfile::tempdir().expect("the directory holds");
    let vfs = directory_vfs(&directory);
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );
    cook_debug(Arc::clone(&vfs)).expect("the tree cooks in Debug mode");

    save(&vfs, "/content/sky.png", &colored_png([9, 9, 9, 255]));

    let Freshness::Checked { stale } = freshness(Arc::clone(&vfs), "/assets/sky") else {
        panic!("a Debug Bundle keeps a Bundle Record, so its freshness is checked");
    };
    assert_eq!(
        stale.len(),
        1,
        "the one Member of the Bundle reads the source that changed"
    );
    assert_eq!(
        stale[0].name.as_deref(),
        Some("sky"),
        "the stale Member carries the name that the Bundle gives it"
    );
}

#[test]
fn a_bundle_file_reports_that_freshness_was_not_checked() {
    let vfs = writable_vfs();
    save(&vfs, "/content/sky.png", &png());
    save(
        &vfs,
        "/declarations/sky.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );
    cook(Arc::clone(&vfs)).expect("the tree cooks");

    assert_eq!(
        freshness(Arc::clone(&vfs), "/assets/sky.asset"),
        Freshness::NotChecked,
        "a Release Bundle keeps no Bundle Record, so it checks no source"
    );
}

#[test]
fn an_asset_script_over_a_root_with_no_physical_directory_reports_the_project_root() {
    let source = Arc::new(MemorySource::new());
    let mut builder =
        Vfs::builder("assets-pipeline-tests", "assets-pipeline").expect("the builder holds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the mount point holds"),
        sources: vec![source],
    });
    let vfs = Arc::new(builder.build());
    save(
        &vfs,
        "/assets.lua",
        image_config("sky", "content/sky.png", false).as_bytes(),
    );

    let error = script::execute(
        Arc::clone(&vfs),
        &VfsPath::new("/assets.lua").expect("the script path holds"),
        &ProcessorRegistry::new(),
        CookMode::Release,
    )
    .expect_err("the script has no physical project root");

    assert!(
        matches!(error, script::ScriptError::ProjectRoot { .. }),
        "the failure names the project root, not an inherited current directory: {error:?}"
    );
}
