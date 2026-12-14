// SPDX-License-Identifier: GPL-3.0-or-later

//! The `inspect` command: the Member Tree of a Bundle, the flat table of its
//! Members, and one Member of it.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

use assets::debug::DebugBundleLayout;
use assets::file::{BundleLayout, CookedAssetData};
use assets::{
    Asset, AssetId, AssetRef, ImageAsset, ImageAssetFormat, MaterialAsset, ModelAsset,
    ModelCollectionAsset, ModelCollectionEntry, ShaderAsset, ShaderAssetType,
};
use image::{DynamicImage, ImageFormat, RgbaImage};

/// A project in a temporary directory, which the test removes when it ends.
struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "cook-inspect-{}-{}",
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
        self.write(&format!("assets/{name}.asset"), &bundle(parts));
    }

    /// Writes the Debug Bundle of the Bundle Name `name`.
    fn debug<const N: usize>(&self, name: &str, parts: [(AssetId, CookedAssetData); N]) {
        let layout =
            DebugBundleLayout::new(parts).expect("the parts form the layout of a Debug Bundle");
        for (file, bytes) in layout.files() {
            self.write(&format!("assets/{name}/{file}"), &bytes);
        }
    }

    /// Writes the Bundle Config of the Bundle Name `name`.
    fn config(&self, name: &str, text: &str) {
        self.write(&format!("bundles/{name}.toml"), text.as_bytes());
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

/// The Bundle Config that declares one Image Root Asset of `source`.
fn image_config(name: &str, source: &str) -> String {
    format!(
        "version = 1\n\n[[root]]\nname = \"{name}\"\nsource = \"{source}\"\n\n[root.settings.image]\nmips = false\n"
    )
}

/// The Asset Id that the test names by the text.
fn id(text: &str) -> AssetId {
    AssetId::of(&[text.as_bytes()])
}

/// The payload of `asset`, which the writer stores the way its type chooses.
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

/// The cells of the member row that the Asset Id `id` marks.
fn row(text: &str, id: AssetId) -> Vec<String> {
    line(text, &id.to_string())
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// The project that holds the Bundle of a Model Collection Asset above one Model
/// Asset, and the two Images of the texture slots of its one material.
struct ModelProject {
    project: Project,
    hero: AssetId,
    body: AssetId,
    base: AssetId,
    normal: AssetId,
}

impl ModelProject {
    fn new() -> Self {
        let project = Project::new();
        let hero = id("hero");
        let body = id("body");
        let base = id("base");
        let normal = id("normal");
        project.bundle(
            "level1/hero",
            [
                (hero, named_data("hero", &collection(&[("mesh", body)]))),
                (body, data(&model(base, normal))),
                (base, data(&image())),
                (normal, data(&image())),
            ],
        );
        Self {
            project,
            hero,
            body,
            base,
            normal,
        }
    }
}

#[test]
fn the_tree_shows_a_collection_above_its_models_and_a_model_above_the_images_of_its_material_slots()
{
    let fixture = ModelProject::new();

    let output = run(&fixture.project, &["inspect", "level1/hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the inspection of a Bundle succeeds:\n{}",
        reported(&output)
    );
    let text = printed(&output);

    let hero = line(&text, "hero  Model Collection Asset");
    assert!(
        hero.starts_with("hero  Model Collection Asset"),
        "the Root Asset sits at the top of the tree: {hero}"
    );
    assert!(
        hero.contains(&fixture.hero.to_string()),
        "the Root Asset names its Asset Id: {hero}"
    );

    let model = line(&text, &fixture.body.to_string());
    assert_eq!(
        model,
        format!("  mesh: {}  Model Asset", fixture.body),
        "the Model sits one level below the slot of the collection that names it"
    );

    let base = line(&text, &fixture.base.to_string());
    assert_eq!(
        base,
        format!("    paint/base_color_map: {}  Image Asset", fixture.base),
        "the Image sits two levels below the material slot that reaches it"
    );
    let normal = line(&text, &fixture.normal.to_string());
    assert_eq!(
        normal,
        format!("    paint/normal_map: {}  Image Asset", fixture.normal),
        "a normal map is labelled apart from a base colour"
    );
    assert!(
        text.find("paint/base_color_map").expect("the slot prints")
            < text.find("paint/normal_map").expect("the slot prints"),
        "the tree follows the order of the texture slots:\n{text}"
    );
}

#[test]
fn the_header_names_the_artifact_the_member_count_and_the_byte_totals() {
    let fixture = ModelProject::new();

    let output = run(&fixture.project, &["inspect", "level1/hero"]);

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let text = printed(&output);
    let head = line(&text, "/assets/level1/hero.asset");
    assert!(
        head.starts_with("Bundle file  /assets/level1/hero.asset"),
        "the header names the form and the path of the Bundle it describes: {head}"
    );
    assert!(
        head.contains("members 4"),
        "the header names the member count: {head}"
    );
    assert!(
        head.contains("stored ") && head.contains("uncompressed "),
        "the header names the byte totals: {head}"
    );
}

#[test]
fn a_member_that_no_config_names_prints_as_its_asset_id() {
    let fixture = ModelProject::new();

    let output = run(&fixture.project, &["inspect", "level1/hero"]);

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let text = printed(&output);
    for member in [fixture.body, fixture.base, fixture.normal] {
        assert!(
            text.lines()
                .any(|line| line.contains(&member.to_string()) && line.contains("Asset")),
            "a Member that no name reaches prints as its 32-hex Asset Id {member}:\n{text}"
        );
    }
    assert!(
        !text.contains("-  "),
        "no Member prints an empty name:\n{text}"
    );
}

#[test]
fn dedup_prints_a_shared_member_once_below_the_first_parent_that_reaches_it() {
    let project = Project::new();
    let hero = id("hero");
    let body = id("body");
    let base = id("base");
    let normal = id("normal");
    project.bundle(
        "shared",
        [
            (
                hero,
                named_data("hero", &collection(&[("left", body), ("right", body)])),
            ),
            (body, data(&model(base, normal))),
            (base, data(&image())),
            (normal, data(&image())),
        ],
    );

    let twice = run(&project, &["inspect", "shared"]);
    assert_eq!(exit_code(&twice), 0, "{}", reported(&twice));
    let text = printed(&twice);
    let reached = text
        .lines()
        .filter(|line| line.contains(&body.to_string()))
        .count();
    assert_eq!(
        reached, 2,
        "a Member that two parents reach prints below both of them:\n{text}"
    );

    let once = run(&project, &["inspect", "shared", "--dedup"]);
    assert_eq!(exit_code(&once), 0, "{}", reported(&once));
    let text = printed(&once);
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.contains(&body.to_string()))
        .collect();
    assert_eq!(
        lines.len(),
        1,
        "--dedup prints a shared Member once:\n{text}"
    );
    assert!(
        lines[0].starts_with("  left: "),
        "--dedup prints the Member below the first parent that reaches it: {}",
        lines[0]
    );
}

#[test]
fn the_debug_bundle_and_the_bundle_file_are_read_apart() {
    let project = Project::new();
    let shipped = id("shipped");
    let debug = id("debug");
    project.bundle("hero", [(shipped, named_data("hero", &shader(0x01)))]);
    project.debug("hero", [(debug, named_data("hero", &shader(0x02)))]);

    let default = run(&project, &["inspect", "hero"]);
    assert_eq!(exit_code(&default), 0, "{}", reported(&default));
    let text = printed(&default);
    assert!(
        text.starts_with("Debug Bundle  /assets/hero"),
        "the default reads the Debug Bundle that lies at the location: {text}"
    );
    assert!(
        text.contains(&debug.to_string()) && !text.contains(&shipped.to_string()),
        "the default view is the Debug Bundle:\n{text}"
    );

    let release = run(&project, &["inspect", "hero", "--release"]);
    assert_eq!(exit_code(&release), 0, "{}", reported(&release));
    let text = printed(&release);
    assert!(
        text.starts_with("Bundle file  /assets/hero.asset"),
        "--release reads the Bundle file alone: {text}"
    );
    assert!(
        text.contains(&shipped.to_string()) && !text.contains(&debug.to_string()),
        "--release reads the Bundle file alone:\n{text}"
    );

    let forced = run(&project, &["inspect", "hero", "--debug"]);
    assert_eq!(exit_code(&forced), 0, "{}", reported(&forced));
    assert!(
        printed(&forced).starts_with("Debug Bundle  /assets/hero"),
        "--debug reads the Debug Bundle alone: {}",
        printed(&forced)
    );
}

#[test]
fn an_artifact_that_the_output_tree_does_not_hold_exits_two_and_names_it() {
    let only_file = Project::new();
    only_file.bundle("hero", [(id("hero"), named_data("hero", &shader(0x01)))]);
    let output = run(&only_file, &["inspect", "hero", "--debug"]);
    assert_eq!(
        exit_code(&output),
        2,
        "a Debug Bundle that does not lie there is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("Debug Bundle"),
        "the refusal names the form that it could not find: {}",
        reported(&output)
    );

    let only_debug = Project::new();
    only_debug.debug("hero", [(id("hero"), named_data("hero", &shader(0x01)))]);
    let output = run(&only_debug, &["inspect", "hero", "--release"]);
    assert_eq!(
        exit_code(&output),
        2,
        "a Bundle file that does not lie there is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("Bundle file"),
        "the refusal names the form that it could not find: {}",
        reported(&output)
    );

    let output = run(&only_file, &["inspect", "hero", "--both"]);
    assert_eq!(
        exit_code(&output),
        2,
        "a form that --both cannot read is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("Debug Bundle"),
        "--both names the form that it could not find: {}",
        reported(&output)
    );
}

#[test]
fn both_marks_the_members_whose_payloads_differ() {
    let project = Project::new();
    let changed = id("changed");
    let same = id("same");
    project.bundle(
        "hero",
        [
            (changed, named_data("changed", &shader(0x01))),
            (same, named_data("same", &shader(0x02))),
        ],
    );
    project.debug(
        "hero",
        [
            (changed, named_data("changed", &shader(0x09))),
            (same, named_data("same", &shader(0x02))),
        ],
    );

    let output = run(&project, &["inspect", "hero", "--both"]);

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let text = printed(&output);
    assert!(
        text.contains("Bundle file  /assets/hero.asset")
            && text.contains("Debug Bundle  /assets/hero"),
        "both forms reach a header of their own:\n{text}"
    );
    assert!(
        line(&text, &changed.to_string()).contains("differs"),
        "a Member whose payloads differ is marked:\n{text}"
    );
    assert!(
        line(&text, &same.to_string()).contains("same"),
        "a Member whose payloads agree is marked:\n{text}"
    );
}

#[test]
fn asset_by_id_prints_the_payload_fields_the_refs_and_the_referrers_without_a_bundle_name() {
    let fixture = ModelProject::new();

    let output = run(
        &fixture.project,
        &["inspect", "--asset", &fixture.base.to_string()],
    );

    assert_eq!(
        exit_code(&output),
        0,
        "an Asset Id needs no Bundle Name:\n{}",
        reported(&output)
    );
    let text = printed(&output);
    assert!(
        text.contains("Image Asset"),
        "the report names the asset type: {text}"
    );
    let format = line(&text, "format  ");
    assert!(
        format.starts_with("  format  "),
        "the report holds the format that the payload declares: {format}"
    );
    assert!(
        line(&text, "mip count  ").contains('1'),
        "the report holds the Mip Level count:\n{text}"
    );
    assert!(
        line(&text, "size  ").contains("Image2D(8, 8)"),
        "the report holds the extents:\n{text}"
    );
    let referrers = text
        .split("referenced by")
        .nth(1)
        .expect("the report holds the Members that reference the Member");
    assert!(
        referrers.contains(&fixture.body.to_string()) && referrers.contains("paint/base_color_map"),
        "the report names the Member that references it and the slot:\n{text}"
    );

    let output = run(
        &fixture.project,
        &["inspect", "--asset", &fixture.body.to_string()],
    );
    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let text = printed(&output);
    let references = text
        .split("references")
        .nth(1)
        .expect("the report holds the Members that the Member references");
    assert!(
        references.contains("paint/base_color_map")
            && references.contains(&fixture.base.to_string()),
        "the report names the Member that it references and the slot:\n{text}"
    );
    assert!(
        references.contains("paint/normal_map"),
        "the report names every texture slot:\n{text}"
    );
}

#[test]
fn a_requested_member_says_which_member_asked_for_it_and_shows_no_settings() {
    let fixture = ModelProject::new();

    let output = run(
        &fixture.project,
        &[
            "inspect",
            "level1/hero",
            "--asset",
            &fixture.base.to_string(),
        ],
    );

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let text = printed(&output);
    let requested = line(&text, "requested by");
    assert!(
        requested.contains(&fixture.body.to_string()) && requested.contains("paint/base_color_map"),
        "the report names the Member that asked for it and the slot: {requested}"
    );
    assert!(
        !text
            .lines()
            .any(|line| line.starts_with("settings  /bundles")),
        "a Member that a processor requested shows no settings block:\n{text}"
    );
}

#[test]
fn asset_by_name_prints_the_settings_that_the_bundle_config_declares() {
    let project = Project::new();
    project.image("skin");
    project.config("hero", &image_config("skin", "content/skin.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );

    let output = run(&project, &["inspect", "--asset", "skin"]);

    assert_eq!(
        exit_code(&output),
        0,
        "a name without a Bundle Name reads the Output Tree:\n{}",
        reported(&output)
    );
    let text = printed(&output);
    let settings = line(&text, "settings  /bundles/hero.toml");
    assert!(
        settings.contains("root skin"),
        "the settings name the Root Asset that the config declares: {settings}"
    );
    assert!(
        settings.contains("mips=false"),
        "the settings hold the value that the config declares: {settings}"
    );
    assert!(
        line(&text, "mip count  ").contains('1'),
        "the report holds the payload fields of the Member:\n{text}"
    );
    assert!(
        line(&text, "size  ").contains("Image2D(4, 4)"),
        "the report holds the extents that the cook chose:\n{text}"
    );
}

#[test]
fn asset_by_name_that_two_bundles_hold_exits_two_and_names_both() {
    let project = Project::new();
    project.bundle(
        "level1/one",
        [(id("one"), named_data("skin", &shader(0x01)))],
    );
    project.bundle(
        "level1/two",
        [(id("two"), named_data("skin", &shader(0x02)))],
    );

    let output = run(&project, &["inspect", "--asset", "skin"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a name that two Bundles hold is a usage error:\n{}",
        reported(&output)
    );
    let refusal = reported(&output);
    assert!(
        refusal.contains("/assets/level1/one.asset")
            && refusal.contains("/assets/level1/two.asset"),
        "the refusal names both Bundles that hold the name: {refusal}"
    );
}

#[test]
fn a_bundle_that_does_not_open_is_reported_beside_the_name_that_it_may_hold() {
    let project = Project::new();
    project.bundle(
        "level1/one",
        [(id("one"), named_data("skin", &shader(0x01)))],
    );
    let mut bytes = bundle([(id("two"), named_data("skin", &shader(0x02)))]);
    bytes[..4].fill(0);
    project.write("assets/level1/two.asset", &bytes);

    let output = run(&project, &["inspect", "--asset", "skin"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a Bundle that does not open may hold the name, so the command answers neither Bundle:\n{}",
        reported(&output)
    );
    let refusal = reported(&output);
    assert!(
        refusal.contains("/assets/level1/two.asset"),
        "the refusal names the Bundle that it could not read: {refusal}"
    );
    assert!(
        !printed(&output).contains(&id("one").to_string()),
        "the command prints no Member of the Bundle that it did read:\n{}",
        printed(&output)
    );
}

#[test]
fn a_bundle_whose_payload_is_corrupt_still_reports_its_member_table() {
    let project = Project::new();
    let mut bytes = bundle([(id("skin"), data(&image()))]);
    bytes[..4].fill(0);
    project.write("assets/skin.asset", &bytes);

    let output = run(&project, &["inspect", "skin", "--flat"]);

    assert_eq!(
        exit_code(&output),
        0,
        "inspection reads the tables and not the payload:\n{}",
        reported(&output)
    );
    let text = printed(&output);
    let cells = row(&text, id("skin"));
    assert_eq!(
        cells[4], "zstd",
        "the row reports the storage of the Member:\n{text}"
    );
    assert_eq!(
        cells[2],
        ImageAsset::TYPE.to_string(),
        "the row reports the Asset Type Id of the Member:\n{text}"
    );
    assert_eq!(
        cells[3],
        ImageAsset::VERSION.to_string(),
        "the row reports the payload version of the Member:\n{text}"
    );

    let tree = run(&project, &["inspect", "skin"]);
    assert_eq!(
        exit_code(&tree),
        0,
        "a Bundle whose payload is corrupt still reaches its tree:\n{}",
        reported(&tree)
    );
    assert!(
        printed(&tree).contains(&id("skin").to_string()),
        "the tree names the Member that the payload does not decode:\n{}",
        printed(&tree)
    );
}

#[test]
fn the_flat_view_names_every_member_of_the_bundle() {
    let fixture = ModelProject::new();

    let output = run(&fixture.project, &["inspect", "level1/hero", "--flat"]);

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let text = printed(&output);
    let head = line(&text, "asset id");
    assert!(
        head.contains("asset type") && head.contains("storage"),
        "the table names its columns: {head}"
    );
    for member in [fixture.hero, fixture.body, fixture.base, fixture.normal] {
        assert!(
            row(&text, member).len() >= 7,
            "the table holds the row of {member}:\n{text}"
        );
    }
    let cells = row(&text, fixture.hero);
    assert_eq!(
        cells[0], "hero",
        "the row of a named Member carries its name:\n{text}"
    );
    assert_eq!(
        row(&text, fixture.body)[0],
        "-",
        "the row of a Member that no name reaches carries no name:\n{text}"
    );
}

#[test]
fn a_bundle_name_that_holds_no_bundle_is_a_usage_error() {
    let project = Project::new();

    let output = run(&project, &["inspect", "level1/ghost"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a Bundle Name that holds no Bundle is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("/assets/level1/ghost.asset"),
        "the refusal names the path that holds no Bundle: {}",
        reported(&output)
    );
}

#[test]
fn a_member_that_the_bundle_does_not_hold_is_a_usage_error() {
    let fixture = ModelProject::new();

    let output = run(
        &fixture.project,
        &["inspect", "level1/hero", "--asset", "ghost"],
    );

    assert_eq!(
        exit_code(&output),
        2,
        "a Member that the Bundle does not hold is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("ghost"),
        "the refusal names the Member: {}",
        reported(&output)
    );

    let absent = id("absent");
    let output = run(
        &fixture.project,
        &["inspect", "--asset", &absent.to_string()],
    );
    assert_eq!(
        exit_code(&output),
        2,
        "an Asset Id that no Bundle of the Output Tree holds is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains(&absent.to_string()),
        "the refusal names the Asset Id: {}",
        reported(&output)
    );
}

#[test]
fn a_reference_to_a_member_that_the_bundle_does_not_hold_still_prints_the_tree() {
    let project = Project::new();
    let hero = id("hero");
    let body = id("body");
    let missing = id("missing");
    project.bundle(
        "broken",
        [
            (hero, named_data("hero", &collection(&[("mesh", body)]))),
            (body, data(&model(missing, missing))),
        ],
    );

    let output = run(&project, &["inspect", "broken"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the tree reports what the Bundle holds:\n{}",
        reported(&output)
    );
    let text = printed(&output);
    let absent = line(&text, &missing.to_string());
    assert!(
        absent.contains("no Member holds this Asset Id"),
        "a reference that no Member answers is reported: {absent}"
    );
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
fn the_machine_readable_form_holds_the_member_tree() {
    let fixture = ModelProject::new();

    let output = run(&fixture.project, &["inspect", "level1/hero", "--json"]);

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let document = document(&output);
    assert_eq!(
        document["command"], "inspect",
        "the document names its command"
    );
    assert_eq!(document["view"], "tree", "the document names its view");
    assert!(
        document["member"].is_null(),
        "a Member Tree reports no Member of its own: {document}"
    );
    let bundles = document["bundles"]
        .as_array()
        .expect("the document holds the header of every form that it read");
    assert_eq!(
        bundles.len(),
        1,
        "one form is read unless the caller asks for both: {document}"
    );
    assert_eq!(
        bundles[0]["form"], "Bundle file",
        "the header names the form"
    );
    assert_eq!(
        bundles[0]["path"], "/assets/level1/hero.asset",
        "the header names the path that the command read"
    );
    assert_eq!(bundles[0]["members"], 4, "the header counts the Members");

    let rows = document["rows"]
        .as_array()
        .expect("the document holds the rows of the tree");
    let root = rows
        .iter()
        .find(|row| row["name"] == "hero")
        .unwrap_or_else(|| panic!("the tree holds the Root Asset: {document}"));
    assert_eq!(
        root["depth"], 0,
        "the Root Asset sits at the top of the tree"
    );
    assert_eq!(root["asset_type"], "Model Collection Asset", "{root}");
    assert_eq!(
        root["id"],
        fixture.hero.to_string(),
        "an Asset Id prints in 32 hex characters: {root}"
    );

    let base = rows
        .iter()
        .find(|row| row["id"] == fixture.base.to_string())
        .unwrap_or_else(|| panic!("the tree holds the Image of a material slot: {document}"));
    assert_eq!(
        base["depth"], 2,
        "the Image sits two levels below the Root Asset: {base}"
    );
    assert_eq!(
        base["slot"], "paint/base_color_map",
        "an edge is labelled with the slot that reached the Member: {base}"
    );
    assert_eq!(base["storage"], "zstd", "a row reports the storage: {base}");
    assert!(
        base["stored"].is_number() && base["uncompressed"].is_number(),
        "a row reports the byte sizes: {base}"
    );
}

#[test]
fn the_machine_readable_form_holds_the_flat_table() {
    let fixture = ModelProject::new();

    let output = run(
        &fixture.project,
        &["inspect", "level1/hero", "--flat", "--json"],
    );

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let document = document(&output);
    assert_eq!(document["view"], "table", "the document names its view");
    let rows = document["rows"]
        .as_array()
        .expect("the document holds the rows of the table");
    assert_eq!(rows.len(), 4, "the table names every Member: {document}");
    for row in rows {
        assert_eq!(row["depth"], 0, "a table row sits at the top: {row}");
        assert!(row["slot"].is_null(), "a table row has no slot: {row}");
        assert!(
            row["version"].is_number(),
            "a table row reports a version: {row}"
        );
        assert!(
            row["asset_type"].is_string(),
            "a table row reports a type: {row}"
        );
    }
}

#[test]
fn the_machine_readable_form_holds_one_member() {
    let fixture = ModelProject::new();
    let body = fixture.body.to_string();

    let output = run(
        &fixture.project,
        &["inspect", "level1/hero", "--asset", &body, "--json"],
    );

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let one = document(&output);
    assert_eq!(one["view"], "member", "the document names its view");
    let member = &one["member"];
    assert_eq!(member["id"], body, "the Member is named by its Asset Id");
    assert_eq!(member["asset_type"], "Model Asset", "{member}");
    assert!(
        member["decode_error"].is_null(),
        "a payload that decodes reports no failure: {member}"
    );
    let fields = member["fields"]
        .as_array()
        .expect("the document holds the payload fields");
    assert_eq!(
        fields[0]["name"], "vertices",
        "the payload fields are the view of the asset type: {fields:?}"
    );
    assert_eq!(
        member["settings"]["state"], "requested",
        "a processor requested the Member, so no config declares it: {member}"
    );
    assert_eq!(
        member["settings"]["by"]["id"],
        fixture.hero.to_string(),
        "the settings say which Member requested it: {member}"
    );
    assert_eq!(
        member["settings"]["by"]["slot"], "mesh",
        "the settings say which slot reached it: {member}"
    );
    let references = member["references"]
        .as_array()
        .expect("the document holds the Members that the payload references");
    assert_eq!(references.len(), 2, "{references:?}");
    assert_eq!(
        references[0]["slot"], "paint/base_color_map",
        "{references:?}"
    );
    assert_eq!(
        references[0]["id"],
        fixture.base.to_string(),
        "{references:?}"
    );
    let referrers = member["referrers"]
        .as_array()
        .expect("the document holds the Members that reference it");
    assert_eq!(
        referrers[0]["id"],
        fixture.hero.to_string(),
        "{referrers:?}"
    );
    assert_eq!(referrers[0]["slot"], "mesh", "{referrers:?}");

    // A Member that no Bundle Config declares and that no payload references
    // reports the settings that it has, which are none.
    let output = run(
        &fixture.project,
        &["inspect", "level1/hero", "--asset", "hero", "--json"],
    );

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let plain = document(&output);
    assert_eq!(
        plain["member"]["settings"]["state"], "none",
        "a Member that no config declares reports no settings: {plain}"
    );
}
