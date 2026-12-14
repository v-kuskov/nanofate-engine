// SPDX-License-Identifier: GPL-3.0-or-later

//! The `validate` command: every Bundle Defect of a Bundle, every Bundle that it
//! names, and whether the sources of a Debug Bundle are current.
//!
//! A Bundle that carries a defect is written by the test and not cooked, because
//! the writer of `assets` is public: a layout, a packed payload and an Asset Ref
//! of a named type are a few lines of setup. The one check that needs the Asset Id
//! that a Bundle Config implies asks the config for it, because the config is the
//! one source of truth for that id.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use assets::file::{BundleLayout, CookedAssetData, EXTENSION as ASSET_EXTENSION, TRAILER_LEN};
use assets::{
    Asset, AssetId, AssetRef, ImageAsset, ImageAssetFormat, MaterialAsset, ModelAsset,
    ModelCollectionAsset, ModelCollectionEntry, ShaderAsset, ShaderAssetType,
};
use assets_pipeline::bundle::{self, BundleConfig};
use assets_pipeline::processor::ProcessorRegistry;
use image::{DynamicImage, ImageFormat, RgbaImage};
use vfs::{DirSource, Mount, MountPoint, Vfs, VfsPath};

/// A project in a temporary directory, which the test removes when it ends.
struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "cook-validate-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("the project directory is created");
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }

    /// Writes `bytes` into the file `path` of the project.
    fn write(&self, path: &str, bytes: &[u8]) {
        let path = self.root.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the directory of the file is created");
        }
        fs::write(&path, bytes).expect("the file is written");
    }

    /// Writes the Bundle file of the Bundle Name `name`.
    fn bundle<const N: usize>(&self, name: &str, parts: [(AssetId, CookedAssetData); N]) {
        self.write(&format!("assets/{name}.{ASSET_EXTENSION}"), &bundle(parts));
    }

    /// Writes the Bundle Config of the Bundle Name `name`.
    fn config(&self, name: &str, text: &str) {
        self.write(
            &format!("bundles/{name}.{}", bundle::EXTENSION),
            text.as_bytes(),
        );
    }

    /// Writes the PNG image `name` into the content directory.
    fn image(&self, name: &str) {
        self.write(&format!("content/{name}.png"), &png());
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// A 4x4 PNG, which the image importer reads without an external tool.
fn png() -> Vec<u8> {
    let image = RgbaImage::from_fn(4, 4, |x, y| {
        image::Rgba([(x * 64) as u8, (y * 64) as u8, 7, 255])
    });
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut data, ImageFormat::Png)
        .expect("the image writes as a PNG");
    data.into_inner()
}

/// A 2x2 PNG of one colour, which differs from the bytes of [png].
fn colored_png() -> Vec<u8> {
    let image = RgbaImage::from_pixel(2, 2, image::Rgba([200, 40, 9, 255]));
    let mut data = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut data, ImageFormat::Png)
        .expect("the image writes as a PNG");
    data.into_inner()
}

/// The Bundle Config that declares one Image Root Asset of `source`.
fn image_config(name: &str, source: &str) -> String {
    format!(
        "version = 1\n\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.image]\nmips = false\n"
    )
}

/// The Bundle Config that declares one Model Root Asset of `source`.
fn model_config(name: &str, source: &str) -> String {
    format!(
        "version = 1\n\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.model]\nroot = \"body\"\n"
    )
}

/// The Bundle Config that declares one Model Collection Root Asset of `source`.
fn collection_config(name: &str, source: &str) -> String {
    format!(
        "version = 1\n\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.model_collection]\n"
    )
}

/// The Asset Id that the Bundle Config of the Bundle Name `name` implies for its
/// one Root Asset.
///
/// The config is the one source of truth for that id: it follows from the source
/// path and the canonical Processor Settings, so the test asks the config for it
/// instead of copying the formula.
fn implied_id(project: &Project, name: &str) -> AssetId {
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

/// The Asset Id that the test names by the text.
fn id(text: &str) -> AssetId {
    AssetId::of(&[text.as_bytes()])
}

/// The payload of `asset`.
fn data<A: Asset>(asset: &A) -> CookedAssetData {
    CookedAssetData::new(asset).expect("the asset packs into a payload")
}

/// The payload of `asset`, which the name table reaches by `name`.
fn named_data<A: Asset>(name: &str, asset: &A) -> CookedAssetData {
    CookedAssetData::named(name, asset).expect("the asset packs into a payload")
}

/// The bytes of the Bundle that holds `parts`.
fn bundle<const N: usize>(parts: [(AssetId, CookedAssetData); N]) -> Vec<u8> {
    BundleLayout::new(parts)
        .expect("the parts form the layout of a Bundle")
        .write()
}

/// An Image Asset, which the writer stores as one zstd frame.
fn image() -> ImageAsset {
    ImageAsset::new(ImageAssetFormat::Rgba8Unorm, 1, 8, 8, vec![0x11; 8 * 8 * 4])
}

/// A Shader Asset, which the writer stores as it is.
fn shader(byte: u8) -> ShaderAsset {
    ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![byte, 0x03, 0x07, 0x00],
    }
}

/// A Model Collection Asset of the entries `models`, each a Model Asset.
fn collection(models: &[(&str, AssetId)]) -> ModelCollectionAsset {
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

/// A Model Asset of one material that names the two Images `base` and `normal`.
fn model(base: AssetId, normal: AssetId) -> ModelAsset {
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

/// A Model Asset of one material that names the Image `normal` in its normal map
/// slot and no Image in any other slot.
fn normal_model(normal: AssetId) -> ModelAsset {
    let mut model = model(normal, normal);
    model.materials[0].base_color_map = None;
    model
}

/// Runs the program on the project with `args`.
fn run(project: &Project, args: &[&str]) -> Output {
    let mut full = vec![
        OsString::from("--project"),
        project.path().as_os_str().to_owned(),
    ];
    full.extend(args.iter().map(OsString::from));
    Command::new(env!("CARGO_BIN_EXE_cook"))
        .args(full)
        .output()
        .expect("the program runs")
}

/// The exit code of the run.
fn exit_code(output: &Output) -> i32 {
    output.status.code().expect("the program ends with a code")
}

/// The text that the program printed on its standard output.
fn printed(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("the program prints text")
}

/// The text that the program printed on its standard error.
fn reported(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("the program prints text")
}

/// The line of `text` that holds `needle`.
fn line<'a>(text: &'a str, needle: &str) -> &'a str {
    text.lines()
        .find(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("the output holds a line with {needle}:\n{text}"))
}

/// The count of the lines of `text` that report a defect.
fn defects(text: &str) -> usize {
    text.lines()
        .filter(|line| line.starts_with("defect  "))
        .count()
}

#[test]
fn an_asset_ref_that_resolves_to_nothing_names_the_member_and_the_slot() {
    let project = Project::new();
    project.config("hero", &model_config("hero", "content/hero.gltf"));
    let hero = implied_id(&project, "hero");
    let absent = id("absent");
    project.bundle("hero", [(hero, named_data("hero", &normal_model(absent)))]);

    let output = run(&project, &["validate", "hero"]);
    assert_eq!(exit_code(&output), 1, "{}", reported(&output));
    let text = printed(&output);

    let defect = line(&text, "defect");
    assert!(
        defect.contains("hero ("),
        "the defect names the Member:\n{text}"
    );
    assert!(
        defect.contains(&hero.to_string()),
        "the defect names the Asset Id:\n{text}"
    );
    assert!(
        defect.contains("paint/normal_map"),
        "the defect names the slot that holds the ref:\n{text}"
    );
    assert!(
        defect.contains(&absent.to_string()),
        "the defect names the Asset Id that resolves to nothing:\n{text}"
    );
    assert_eq!(defects(&text), 1, "{text}");
}

#[test]
fn an_asset_ref_of_another_asset_type_is_reported() {
    let project = Project::new();
    project.config("hero", &collection_config("hero", "content/hero.gltf"));
    let hero = implied_id(&project, "hero");
    let body = id("body");
    project.bundle(
        "hero",
        [
            (hero, named_data("hero", &collection(&[("mesh", body)]))),
            (body, named_data("body", &image())),
        ],
    );

    let output = run(&project, &["validate", "hero"]);
    assert_eq!(exit_code(&output), 1, "{}", reported(&output));
    let text = printed(&output);

    let defect = line(&text, "defect");
    assert!(
        defect.contains("mesh"),
        "the defect names the slot:\n{text}"
    );
    assert!(
        defect.contains(&ModelAsset::TYPE.to_string()),
        "the defect names the Asset Type Id of the ref:\n{text}"
    );
    assert!(
        defect.contains(&ImageAsset::TYPE.to_string()),
        "the defect names the Asset Type Id of the Member:\n{text}"
    );
    assert_eq!(defects(&text), 1, "{text}");
}

#[test]
fn a_root_asset_that_the_bundle_does_not_hold_is_reported() {
    let project = Project::new();
    project.config("hero", &image_config("hero", "content/hero.png"));
    let hero = implied_id(&project, "hero");
    project.bundle("hero", []);

    let output = run(&project, &["validate", "hero"]);
    assert_eq!(exit_code(&output), 1, "{}", reported(&output));
    let text = printed(&output);

    let defect = line(&text, "defect");
    assert!(defect.contains("Root Asset hero"), "{text}");
    assert!(defect.contains("content/hero.png"), "{text}");
    assert!(defect.contains(&hero.to_string()), "{text}");
    assert_eq!(defects(&text), 1, "{text}");
}

#[test]
fn a_member_that_no_root_reaches_is_reported() {
    let project = Project::new();
    project.config("hero", &image_config("hero", "content/hero.png"));
    let hero = implied_id(&project, "hero");
    let orphan = id("orphan");
    project.bundle(
        "hero",
        [
            (hero, named_data("hero", &image())),
            (orphan, named_data("orphan", &shader(0x11))),
        ],
    );

    let output = run(&project, &["validate", "hero"]);
    assert_eq!(exit_code(&output), 1, "{}", reported(&output));
    let text = printed(&output);

    let defect = line(&text, "defect");
    assert!(defect.contains("no Root Asset reaches"), "{text}");
    assert!(defect.contains("orphan ("), "{text}");
    assert!(defect.contains(&orphan.to_string()), "{text}");
    assert_eq!(defects(&text), 1, "{text}");
}

#[test]
fn a_bundle_whose_magic_is_wrong_is_reported() {
    let project = Project::new();
    project.config("hero", &image_config("hero", "content/hero.png"));
    let mut bytes = bundle([(implied_id(&project, "hero"), data(&image()))]);
    // The trailer of a Bundle opens with its magic.
    let trailer = bytes.len() - TRAILER_LEN;
    bytes[trailer..trailer + 8].fill(0);
    project.write(&format!("assets/hero.{ASSET_EXTENSION}"), &bytes);

    let output = run(&project, &["validate", "hero"]);
    assert_eq!(exit_code(&output), 1, "{}", reported(&output));
    let text = printed(&output);

    let defect = line(&text, "defect");
    assert!(defect.contains("does not open"), "{text}");
    assert!(defect.contains("magic"), "{text}");
    assert!(line(&text, "freshness").contains("not checked"), "{text}");
}

#[test]
fn a_settings_edit_that_no_cook_followed_is_reported() {
    let project = Project::new();
    project.image("hero");
    let config = image_config("hero", "content/hero.png");
    project.config("hero", &config);
    let cooked = run(&project, &["hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    // The settings change, and no cook follows them, so the Bundle holds the
    // Member of the settings that it was cooked with.
    project.config("hero", &config.replace("mips = false", "mips = true"));

    let output = run(&project, &["validate", "hero"]);
    assert_eq!(exit_code(&output), 1, "{}", printed(&output));
    let text = printed(&output);
    assert!(
        line(&text, "Root Asset hero").contains("holds no Member of that Asset Id"),
        "{text}"
    );
}

#[test]
fn a_source_that_changed_after_a_debug_cook_is_freshness_and_not_a_defect() {
    let project = Project::new();
    project.image("hero");
    project.config("hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["--debug", "hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    // The source changes, and no cook follows it.
    project.write("content/hero.png", &colored_png());

    let output = run(&project, &["validate", "hero", "--debug"]);
    assert_eq!(exit_code(&output), 0, "{}", printed(&output));
    let text = printed(&output);
    assert_eq!(defects(&text), 0, "freshness is no defect:\n{text}");

    let freshness = line(&text, "freshness");
    assert!(freshness.contains("checked"), "{text}");
    assert!(freshness.contains("not current"), "{text}");
    assert!(
        freshness.contains("hero ("),
        "the line names the Member:\n{text}"
    );
}

#[test]
fn a_release_bundle_reports_that_freshness_was_not_checked() {
    let project = Project::new();
    project.image("hero");
    project.config("hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let output = run(&project, &["validate", "hero", "--release"]);
    assert_eq!(exit_code(&output), 0, "{}", printed(&output));
    let text = printed(&output);
    assert_eq!(defects(&text), 0, "{text}");

    let freshness = line(&text, "freshness");
    assert!(freshness.contains("not checked"), "{text}");
    assert!(freshness.contains("Release"), "{text}");
}

#[test]
fn a_bundle_with_three_defects_reports_three_and_every_named_bundle_is_reported() {
    let project = Project::new();
    project.config("one", &image_config("one", "content/one.png"));
    project.config("two", &image_config("two", "content/two.png"));
    let one = implied_id(&project, "one");
    let two = implied_id(&project, "two");

    // The Bundle of `one` holds its Root Asset, a Model that no Root Asset
    // reaches, a ref that resolves to nothing, and a ref whose Asset Type Id
    // disagrees with the Member that it names.
    let mut body = normal_model(id("absent"));
    body.materials[0].base_color_map = Some(AssetRef::new::<ModelAsset>(one));
    project.bundle(
        "one",
        [
            (one, named_data("one", &image())),
            (id("body"), named_data("body", &body)),
        ],
    );
    project.bundle("two", [(two, named_data("two", &image()))]);

    let output = run(&project, &["validate", "one", "two"]);
    assert_eq!(exit_code(&output), 1, "{}", reported(&output));
    let text = printed(&output);

    assert_eq!(defects(&text), 3, "{text}");
    assert!(text.contains("/assets/one.asset"), "{text}");
    assert!(text.contains("/assets/two.asset"), "{text}");
    assert!(
        line(&text, "/assets/two.asset").contains("members 1"),
        "the sound Bundle is reported too:\n{text}"
    );
}

#[test]
fn a_sound_project_exits_zero_and_all_runs_the_same_checks() {
    let project = Project::new();
    project.config("one", &image_config("one", "content/one.png"));
    project.config("two", &image_config("two", "content/two.png"));
    let one = implied_id(&project, "one");
    let two = implied_id(&project, "two");
    project.bundle("one", [(one, named_data("one", &image()))]);
    project.bundle("two", [(two, named_data("two", &image()))]);

    let output = run(&project, &["validate", "--all"]);
    assert_eq!(exit_code(&output), 0, "{}", printed(&output));
    let text = printed(&output);
    assert_eq!(defects(&text), 0, "{text}");
    assert!(text.contains("/assets/one.asset"), "{text}");
    assert!(text.contains("/assets/two.asset"), "{text}");
    assert_eq!(text.matches("freshness").count(), 2, "{text}");
}

#[test]
fn an_artifact_that_the_output_tree_does_not_hold_is_a_usage_error() {
    let project = Project::new();
    project.image("hero");
    project.config("hero", &image_config("hero", "content/hero.png"));
    project.config("foe", &image_config("foe", "content/foe.png"));
    let foe = implied_id(&project, "foe");
    project.bundle("foe", [(foe, named_data("foe", &image()))]);
    let cooked = run(&project, &["--debug", "hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let output = run(&project, &["validate", "hero", "foe", "--release"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a Bundle file that does not lie there is a usage error:\n{}",
        reported(&output)
    );
    let refusal = reported(&output);
    assert!(
        refusal.contains("Bundle file") && refusal.contains("/assets/hero.asset"),
        "the refusal names the artifact that does not lie there: {refusal}"
    );
    assert!(
        printed(&output).contains("/assets/foe.asset"),
        "every other Bundle that the run names is still reported:\n{}",
        printed(&output)
    );
}

#[test]
fn both_reports_the_bundle_file_and_the_debug_bundle() {
    let project = Project::new();
    project.image("hero");
    project.config("hero", &image_config("hero", "content/hero.png"));
    let release = run(&project, &["hero"]);
    assert_eq!(exit_code(&release), 0, "{}", reported(&release));
    let debug = run(&project, &["--debug", "hero"]);
    assert_eq!(exit_code(&debug), 0, "{}", reported(&debug));

    let output = run(&project, &["validate", "hero", "--both"]);

    assert_eq!(exit_code(&output), 0, "{}", printed(&output));
    let text = printed(&output);
    assert!(
        text.contains("Bundle file  /assets/hero.asset"),
        "--both reads the Bundle file:\n{text}"
    );
    assert!(
        text.contains("Debug Bundle  /assets/hero"),
        "--both reads the Debug Bundle:\n{text}"
    );
}

#[test]
fn a_name_that_no_config_answers_is_refused() {
    let project = Project::new();

    let output = run(&project, &["validate", "nope"]);
    assert_eq!(exit_code(&output), 2, "{}", printed(&output));
    assert!(reported(&output).contains("no Bundle Config answers the name nope"));
}

#[test]
fn a_run_without_a_name_and_without_all_is_a_usage_error() {
    let project = Project::new();

    let output = run(&project, &["validate"]);
    assert_eq!(exit_code(&output), 2);
    assert!(reported(&output).contains("Usage"));
}

/// The one document that the program wrote on its standard output.
fn document(output: &Output) -> serde_json::Value {
    let text = printed(output);
    assert_eq!(
        text.lines().count(),
        1,
        "the machine-readable form is one document: {text}"
    );
    serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("the document reads as JSON: {error} in {text}"))
}

#[test]
fn the_machine_readable_form_holds_every_defect() {
    let project = Project::new();
    project.config("one", &image_config("one", "content/one.png"));
    project.config("two", &image_config("two", "content/two.png"));
    let one = implied_id(&project, "one");
    let two = implied_id(&project, "two");
    project.bundle("one", [(one, named_data("one", &image()))]);
    project.bundle(
        "two",
        [
            (two, named_data("two", &image())),
            (id("orphan"), named_data("orphan", &shader(0x11))),
        ],
    );

    let output = run(&project, &["validate", "one", "two", "--json"]);

    assert_eq!(
        exit_code(&output),
        1,
        "a Bundle Defect exits 1 in the machine-readable form too:\n{}",
        reported(&output)
    );
    let document = document(&output);
    assert_eq!(
        document["command"], "validate",
        "the document names its command"
    );
    assert_eq!(
        document["sound"], false,
        "a Bundle that holds a defect is not sound: {document}"
    );
    let bundles = document["bundles"]
        .as_array()
        .expect("the document holds every Bundle that the command read");
    assert_eq!(
        bundles.len(),
        2,
        "every named Bundle is reported: {document}"
    );
    assert_eq!(
        bundles[0]["path"], "/assets/one.asset",
        "a Bundle is reported by the path of the form that it read"
    );
    assert_eq!(
        bundles[0]["defects"].as_array().map(Vec::len),
        Some(0),
        "the sound Bundle holds no defect: {document}"
    );
    assert_eq!(bundles[1]["path"], "/assets/two.asset", "{document}");
    let defects = bundles[1]["defects"]
        .as_array()
        .expect("a Bundle that is not sound holds the defects that it has");
    let defect = defects
        .first()
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("the document reports the Bundle Defect: {document}"));
    assert!(
        defect.contains("no Root Asset reaches"),
        "the defect names the Member that no Root Asset reaches: {defect}"
    );
    assert_eq!(
        bundles[1]["freshness"]["state"], "not-checked",
        "a Release Bundle holds no Bundle Record: {document}"
    );
}

#[test]
fn the_machine_readable_form_holds_the_freshness_of_a_debug_bundle() {
    let project = Project::new();
    project.image("hero");
    project.config("hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["--debug", "hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let output = run(&project, &["validate", "hero", "--debug", "--json"]);
    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let current = document(&output);
    assert_eq!(
        current["bundles"][0]["freshness"]["state"], "current",
        "a Debug Bundle whose sources did not change is current: {current}"
    );

    // The source changes, and no cook follows it.
    project.write("content/hero.png", &colored_png());

    let output = run(&project, &["validate", "hero", "--debug", "--json"]);

    assert_eq!(
        exit_code(&output),
        0,
        "freshness is no Bundle Defect:\n{}",
        reported(&output)
    );
    let document = document(&output);
    assert_eq!(
        document["sound"], true,
        "a Bundle whose source changed is sound: {document}"
    );
    let freshness = &document["bundles"][0]["freshness"];
    assert_eq!(
        freshness["state"], "stale",
        "the document names the Members that are not current: {freshness}"
    );
    let members = freshness["members"]
        .as_array()
        .expect("the document holds the Members that are not current");
    let member = members
        .first()
        .unwrap_or_else(|| panic!("the document names the Member that changed: {freshness}"));
    let id = member["id"]
        .as_str()
        .expect("a Member that is not current reports its Asset Id");
    assert_eq!(
        id.len(),
        32,
        "an Asset Id prints in 32 hex characters: {id}"
    );
    assert_eq!(
        member["name"], "hero",
        "a Member that is not current reports the name that reaches it: {member}"
    );
}
