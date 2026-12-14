// SPDX-License-Identifier: GPL-3.0-or-later

//! The project that the suites of the tool write, the assets that they put in
//! it, and the helpers that they share.
//!
//! One fixture serves every suite, so the project of a test is the same directory
//! tree, the same PNG and the same Bundle Config in each of them, and a suite
//! adds only what its own subject needs.

#![allow(
    dead_code,
    reason = "each test binary compiles this shared module and uses only part of it"
)]

use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use assets::debug::DebugBundleLayout;
use assets::file::{BundleLayout, CookedAssetData};
use assets::{
    Asset, AssetId, AssetRef, ImageAsset, ImageAssetFormat, MaterialAsset, ModelAsset,
    ModelCollectionAsset, ModelCollectionEntry, ShaderAsset, ShaderAssetType,
};
use assets_pipeline::bundle::{self, BundleConfig};
use assets_pipeline::processor::ProcessorRegistry;
use image::{DynamicImage, ImageFormat, RgbaImage};
use vfs::{DirSource, Mount, MountPoint, Vfs, VfsPath};

/// A project in a temporary directory, which the test removes when it ends.
pub struct Project {
    root: PathBuf,
}

impl Project {
    /// Returns an empty project.
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "cook-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("the project directory is created");
        Self { root }
    }

    /// Returns the physical directory of the project.
    pub fn path(&self) -> &Path {
        &self.root
    }

    /// Opens the project as the tool reads it.
    pub fn opened(&self) -> cook::project::Project {
        cook::project::Project::open(&self.root).expect("the project opens")
    }

    /// Writes `bytes` into the file `path` of the project.
    pub fn write(&self, path: &str, bytes: &[u8]) {
        let path = self.root.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the directory of the file is created");
        }
        fs::write(&path, bytes).expect("the file is written");
    }

    /// Writes the Bundle file of the Bundle Name `name`.
    pub fn bundle<const N: usize>(&self, name: &str, parts: [(AssetId, CookedAssetData); N]) {
        self.write(&format!("assets/{name}.asset"), &bundle(parts));
    }

    /// Writes the Debug Bundle of the Bundle Name `name`.
    pub fn debug<const N: usize>(&self, name: &str, parts: [(AssetId, CookedAssetData); N]) {
        let layout =
            DebugBundleLayout::new(parts).expect("the parts form the layout of a Debug Bundle");
        for (file, bytes) in layout.files() {
            self.write(&format!("assets/{name}/{file}"), &bytes);
        }
    }

    /// Writes the Bundle Config of the Bundle Name `name`.
    pub fn config(&self, name: &str, text: &str) {
        self.write(
            &format!("bundles/{name}.{}", bundle::EXTENSION),
            text.as_bytes(),
        );
    }

    /// Writes the PNG image `name` into the content directory.
    pub fn image(&self, name: &str, bytes: &[u8]) {
        self.write(&format!("content/{name}.png"), bytes);
    }

    /// Removes the file `path` of the project.
    pub fn remove(&self, path: &str) {
        fs::remove_file(self.root.join(path)).expect("the file is removed");
    }

    /// Returns the bytes of the file `path` of the project.
    pub fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.root.join(path))
            .unwrap_or_else(|error| panic!("{path} does not read: {error}"))
    }

    /// Returns whether the project holds the file `path`.
    pub fn holds(&self, path: &str) -> bool {
        self.root.join(path).is_file()
    }

    /// Returns the bytes of every file below the Output Tree, by path below the
    /// project.
    pub fn output(&self) -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::new();
        collect(&self.root.join("assets"), &self.root, &mut files);
        files
    }

    /// Returns the bytes of every Debug Mode Asset of the Output Tree, by path
    /// below the project.
    pub fn debug_assets(&self) -> BTreeMap<String, Vec<u8>> {
        self.output()
            .into_iter()
            .filter(|(path, _)| {
                let name = path.rsplit('/').next().unwrap_or_default();
                name.len() == 32 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            .collect()
    }

    /// Returns the number of files below the Output Tree whose name ends in
    /// `ending`.
    pub fn count(&self, ending: &str) -> usize {
        self.output()
            .keys()
            .filter(|path| path.ends_with(ending))
            .count()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Collects every file below `directory` into `files`, keyed by its path below
/// `root`.
fn collect(directory: &Path, root: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) => {
            assert_eq!(
                error.kind(),
                std::io::ErrorKind::NotFound,
                "the Output Tree lists: {error}"
            );
            return;
        }
    };

    for entry in entries {
        let path = entry.expect("the directory lists").path();
        if path.is_dir() {
            collect(&path, root, files);
        } else {
            let key = path
                .strip_prefix(root)
                .expect("the file lies below the project")
                .to_string_lossy()
                .replace('\\', "/");
            files.insert(key, fs::read(&path).expect("the file reads"));
        }
    }
}

/// Returns a 4x4 PNG, which the image importer reads without an external tool.
pub fn png() -> Vec<u8> {
    encode(&RgbaImage::from_fn(4, 4, |x, y| {
        image::Rgba([(x * 64) as u8, (y * 64) as u8, 7, 255])
    }))
}

/// Returns a PNG of `size` square pixels of one colour, which differs from the
/// bytes of [png].
pub fn solid_png(size: u32, color: [u8; 4]) -> Vec<u8> {
    encode(&RgbaImage::from_pixel(size, size, image::Rgba(color)))
}

/// Returns the bytes of `image` as a PNG, which the image importer reads without
/// an external tool.
fn encode(image: &RgbaImage) -> Vec<u8> {
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut data, ImageFormat::Png)
        .expect("the image writes as a PNG");
    data.into_inner()
}

/// Returns the Bundle Config that declares one Image Root Asset of `source`.
pub fn image_config(name: &str, source: &str) -> String {
    format!(
        "version = 1\n\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.image]\npurpose = \"texture\"\nmips = false\ncompression = false\n"
    )
}

/// Returns the Bundle Config that declares the Image Root Assets of `roots`.
pub fn image_configs(roots: &[(&str, &str)]) -> String {
    let mut text = String::from("version = 1\n");
    for (name, source) in roots {
        text.push_str(&format!(
            "\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.image]\npurpose = \"texture\"\nmips = false\ncompression = false\n"
        ));
    }
    text
}

/// Returns the Bundle Config that declares one Model Root Asset of `source`.
pub fn model_config(name: &str, source: &str) -> String {
    format!(
        "version = 1\n\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.model]\ncone_weight = 0.5\nroot = \"body\"\n"
    )
}

/// Returns the Bundle Config that declares one Model Collection Root Asset of
/// `source`.
pub fn collection_config(name: &str, source: &str) -> String {
    format!(
        "version = 1\n\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.model_collection]\ncone_weight = 0.5\n"
    )
}

/// Returns the Asset Id that the Bundle Config of the Bundle Name `name`
/// implies for its one Root Asset.
///
/// The config is the one source of truth for that id: it follows from the source
/// path and the canonical Processor Settings, so the test asks the config for it
/// instead of copying the formula.
pub fn implied_id(project: &Project, name: &str) -> AssetId {
    let source = DirSource::writable(project.path()).expect("the project directory opens");
    let mut builder = Vfs::builder("cook-tests", "cook").expect("the builder holds");
    builder.mount(Mount {
        point: MountPoint::new("/").expect("the mount point holds"),
        sources: vec![Arc::new(source)],
    });
    let vfs = builder.build();
    let path = VfsPath::new(format!("/bundles/{name}.{}", bundle::EXTENSION))
        .expect("the config path holds");
    let config = BundleConfig::load(&vfs, &path).expect("the Bundle Config reads");
    let roots = config
        .roots(&ProcessorRegistry::new())
        .expect("the Root Assets resolve");
    let [root] = roots.as_slice() else {
        panic!("the config of {name} declares one Root Asset");
    };
    root.id()
}

/// Returns the Asset Id that the test names by the text.
pub fn id(text: &str) -> AssetId {
    AssetId::of(&[text.as_bytes()])
}

/// Returns the payload of `asset`, which the writer stores the way its type
/// chooses.
pub fn data<A: Asset>(asset: &A) -> CookedAssetData {
    CookedAssetData::new(asset).expect("the asset packs into a payload")
}

/// Returns the payload of `asset`, which the name table reaches by `name`.
pub fn named_data<A: Asset>(name: &str, asset: &A) -> CookedAssetData {
    CookedAssetData::named(name, asset).expect("the asset packs into a payload")
}

/// Returns the bytes of the Bundle that holds `parts`.
pub fn bundle<const N: usize>(parts: [(AssetId, CookedAssetData); N]) -> Vec<u8> {
    BundleLayout::new(parts)
        .expect("the parts form the layout of a Bundle")
        .write()
}

/// Returns an Image Asset, which the writer stores as one zstd frame.
pub fn image() -> ImageAsset {
    ImageAsset::new(ImageAssetFormat::Rgba8Unorm, 1, 8, 8, vec![0x11; 8 * 8 * 4])
}

/// Returns a Shader Asset, which the writer stores as it is.
pub fn shader(byte: u8) -> ShaderAsset {
    ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![byte, 0x03, 0x07, 0x00],
    }
}

/// Returns a Model Collection Asset of the entries `models`, each a Model Asset.
pub fn collection(models: &[(&str, AssetId)]) -> ModelCollectionAsset {
    ModelCollectionAsset {
        models: models
            .iter()
            .map(|(name, model)| ModelCollectionEntry {
                name: String::from(*name),
                model: AssetRef::new::<ModelAsset>(*model),
            })
            .collect(),
    }
}

/// Returns a Model Asset of one material that names the two Images `base` and
/// `normal`.
pub fn model(base: AssetId, normal: AssetId) -> ModelAsset {
    ModelAsset {
        positions: Vec::new(),
        attributes: Vec::new(),
        collision_vertices: Vec::new(),
        collision_indices: Vec::new(),
        indices: Vec::new(),
        materials: vec![MaterialAsset {
            base_color: [1.0; 4],
            metallic: 0.0,
            roughness: 1.0,
            emissive_color: [0.0; 3],
            emissive_power: 0.0,
            base_color_map: Some(AssetRef::new::<ImageAsset>(base)),
            metallic_roughness_map: None,
            normal_map: Some(AssetRef::new::<ImageAsset>(normal)),
            occlusion_map: None,
            emissive_map: None,
        }],
        material_names: vec![String::from("paint")],
        meshlet_bounds: Vec::new(),
        meshlets: Vec::new(),
        details: Vec::new(),
        meshes: Vec::new(),
        bounds: Vec::new(),
        collision_groups: Vec::new(),
        collision_meshes: Vec::new(),
        nodes: Vec::new(),
        transformations: Vec::new(),
        node_names: Vec::new(),
        node_meshes: Vec::new(),
        node_colliders: Vec::new(),
    }
}

/// Returns a Model Asset of one material that names the Image `normal` in its
/// normal map slot and no Image in any other slot.
pub fn normal_model(normal: AssetId) -> ModelAsset {
    let mut model = model(normal, normal);
    model.materials[0].base_color_map = None;
    model
}

/// Runs the program on `project` with `args`.
pub fn run(project: &Project, args: &[&str]) -> Output {
    let mut full = vec![
        OsString::from("--project"),
        project.path().as_os_str().to_owned(),
    ];
    full.extend(args.iter().map(OsString::from));
    run_in(
        &std::env::current_dir().expect("the working directory holds"),
        &full,
    )
}

/// Runs the program with `directory` as the working directory.
pub fn run_in(directory: &Path, args: &[OsString]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cook"))
        .current_dir(directory)
        .args(args)
        .output()
        .expect("the program runs")
}

/// Returns the exit code of the run.
pub fn exit_code(output: &Output) -> i32 {
    output.status.code().expect("the program ends with a code")
}

/// Returns the text that the program printed on its standard output.
pub fn printed(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("the program prints text")
}

/// Returns the text that the program printed on its standard error.
pub fn reported(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("the program prints text")
}

/// Returns the line of `text` that holds `needle`.
pub fn line<'a>(text: &'a str, needle: &str) -> &'a str {
    text.lines()
        .find(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("the output holds a line with {needle}:\n{text}"))
}

/// Returns the count of the lines of `text` that report a defect.
pub fn defects(text: &str) -> usize {
    text.lines()
        .filter(|line| line.starts_with("defect  "))
        .count()
}

/// Returns the one document that the program wrote on its standard output.
pub fn document(output: &Output) -> serde_json::Value {
    let text = printed(output);
    assert_eq!(
        text.lines().count(),
        1,
        "the machine-readable form is one document: {text}"
    );
    serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("the document reads as JSON: {error} in {text}"))
}
