// SPDX-License-Identifier: GPL-3.0-or-later

//! The `inspect` command: the Member Tree of a Bundle, the flat table of its
//! Members, and one Member of it.
//!
//! An inspection answers a document, so a test asserts the document that the
//! command hands out. The program stays the seam of the command line alone: the
//! exit code, the stream that each form goes to, and the refusal of an argument.

mod common;

use assets::{Asset, AssetId, ImageAsset};
use cook::ToolError;
use cook::inspect::{Document, Request, View};
use cook::json::Report as _;
use cook::project::Forms;

use common::{
    Project, bundle, collection, data, exit_code, id, image, image_config, line, model, named_data,
    png, printed, reported, run, shader,
};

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
            "hero",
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

/// Returns the document of the inspection that `request` asks for.
fn inspected(project: &Project, request: &Request<'_>) -> Document {
    cook::inspect::run(&project.opened(), request).expect("the inspection succeeds")
}

/// Returns the reason that the inspection of `request` answers nothing.
fn refused(project: &Project, request: &Request<'_>) -> ToolError {
    cook::inspect::run(&project.opened(), request).expect_err("the inspection is refused")
}

/// Returns the request of the Member Tree of the Bundle `name`.
fn tree(name: &str) -> Request<'_> {
    Request {
        name: Some(name),
        asset: None,
        forms: Forms::Default,
        dedup: false,
        view: View::Tree,
    }
}

/// Returns the request of the flat table of the Bundle `name`.
fn table(name: &str) -> Request<'_> {
    Request {
        view: View::Table,
        ..tree(name)
    }
}

/// Returns the request of one Member: `name` reads it inside one Bundle, and no
/// name reads it across the Output Tree.
fn one<'a>(name: Option<&'a str>, asset: &'a str) -> Request<'a> {
    Request {
        name,
        asset: Some(asset),
        forms: Forms::Default,
        dedup: false,
        view: View::Tree,
    }
}

/// Returns the machine-readable form of `document`.
fn value(document: &Document) -> serde_json::Value {
    serde_json::to_value(document).expect("the document serializes as JSON")
}

/// Returns the cells of the member row that the Asset Id `id` marks.
fn row(text: &str, id: AssetId) -> Vec<String> {
    line(text, &id.to_string())
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_tree_shows_a_collection_above_its_models_and_a_model_above_the_images_of_its_material_slots()
{
    let fixture = ModelProject::new();

    let text = inspected(&fixture.project, &tree("hero")).text();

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

    let document = inspected(&fixture.project, &tree("hero"));
    let text = document.text();
    let head = line(&text, "/assets/hero.asset");
    assert!(
        head.starts_with("Bundle file  /assets/hero.asset"),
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
    assert_eq!(
        document.bundles()[0].members,
        4,
        "the document counts the Members of the artifact that it read"
    );
}

#[test]
fn a_member_that_no_config_names_prints_as_its_asset_id() {
    let fixture = ModelProject::new();

    let text = inspected(&fixture.project, &tree("hero")).text();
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

    let text = inspected(&project, &tree("shared")).text();
    let reached = text
        .lines()
        .filter(|line| line.contains(&body.to_string()))
        .count();
    assert_eq!(
        reached, 2,
        "a Member that two parents reach prints below both of them:\n{text}"
    );

    let text = inspected(
        &project,
        &Request {
            dedup: true,
            ..tree("shared")
        },
    )
    .text();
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

    let text = inspected(&project, &tree("hero")).text();
    assert!(
        text.starts_with("Debug Bundle  /assets/hero"),
        "the default reads the Debug Bundle that lies at the location: {text}"
    );
    assert!(
        text.contains(&debug.to_string()) && !text.contains(&shipped.to_string()),
        "the default view is the Debug Bundle:\n{text}"
    );

    let text = inspected(
        &project,
        &Request {
            forms: Forms::File,
            ..tree("hero")
        },
    )
    .text();
    assert!(
        text.starts_with("Bundle file  /assets/hero.asset"),
        "--release reads the Bundle file alone: {text}"
    );
    assert!(
        text.contains(&shipped.to_string()) && !text.contains(&debug.to_string()),
        "--release reads the Bundle file alone:\n{text}"
    );

    let text = inspected(
        &project,
        &Request {
            forms: Forms::Debug,
            ..tree("hero")
        },
    )
    .text();
    assert!(
        text.starts_with("Debug Bundle  /assets/hero"),
        "--debug reads the Debug Bundle alone: {text}"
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

    let text = inspected(
        &project,
        &Request {
            forms: Forms::Both,
            ..tree("hero")
        },
    )
    .text();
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

    let text = inspected(&fixture.project, &one(None, &fixture.base.to_string())).text();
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

    let text = inspected(&fixture.project, &one(None, &fixture.body.to_string())).text();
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

    let text = inspected(
        &fixture.project,
        &one(Some("hero"), &fixture.base.to_string()),
    )
    .text();
    let requested = line(&text, "requested by");
    assert!(
        requested.contains(&fixture.body.to_string()) && requested.contains("paint/base_color_map"),
        "the report names the Member that asked for it and the slot: {requested}"
    );
    assert!(
        !text
            .lines()
            .any(|line| line.starts_with("settings  /assets.lua")),
        "a Member that a processor requested shows no settings block:\n{text}"
    );
}

#[test]
fn asset_by_name_prints_the_settings_that_the_asset_script_declares() {
    let project = Project::new();
    project.image("skin", &png());
    project.config("hero", &image_config("skin", "content/skin.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );

    let text = inspected(&project, &one(None, "skin")).text();
    let settings = line(&text, "settings  /assets.lua");
    assert!(
        settings.contains("root skin"),
        "the settings name the Root Asset that the script declares: {settings}"
    );
    assert!(
        settings.contains("mips=false"),
        "the settings hold the value that the script declares: {settings}"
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
fn asset_by_name_that_two_bundles_hold_is_refused_and_names_both() {
    let project = Project::new();
    project.bundle("one", [(id("one"), named_data("skin", &shader(0x01)))]);
    project.bundle("two", [(id("two"), named_data("skin", &shader(0x02)))]);

    let refusal = refused(&project, &one(None, "skin")).to_string();
    assert!(
        refusal.contains("/assets/one.asset") && refusal.contains("/assets/two.asset"),
        "the refusal names both Bundles that hold the name: {refusal}"
    );
}

#[test]
fn a_bundle_that_does_not_open_is_reported_beside_the_name_that_it_may_hold() {
    let project = Project::new();
    project.bundle("one", [(id("one"), named_data("skin", &shader(0x01)))]);
    project.declare("two");
    let mut bytes = common::bundle([(id("two"), named_data("skin", &shader(0x02)))]);
    bytes[..4].fill(0);
    project.write("assets/two.asset", &bytes);

    let refusal = refused(&project, &one(None, "skin")).to_string();
    assert!(
        refusal.contains("/assets/two.asset"),
        "the refusal names the Bundle that it could not read: {refusal}"
    );
}

#[test]
fn a_bundle_whose_payload_is_corrupt_still_reports_its_member_table() {
    let project = Project::new();
    project.declare("skin");
    let mut bytes = common::bundle([(id("skin"), data(&image()))]);
    bytes[..4].fill(0);
    project.write("assets/skin.asset", &bytes);

    let text = inspected(&project, &table("skin")).text();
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

    let text = inspected(&project, &tree("skin")).text();
    assert!(
        text.contains(&id("skin").to_string()),
        "the tree names the Member that the payload does not decode:\n{text}"
    );
}

#[test]
fn the_flat_view_names_every_member_of_the_bundle() {
    let fixture = ModelProject::new();

    let text = inspected(&fixture.project, &table("hero")).text();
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

    let refusal = refused(&project, &tree("ghost")).to_string();
    assert!(
        refusal.contains("declares no Bundle named ghost"),
        "the refusal names the Bundle Name that no declaration answers: {refusal}"
    );
}

#[test]
fn a_member_that_the_bundle_does_not_hold_is_a_usage_error() {
    let fixture = ModelProject::new();

    let refusal = refused(&fixture.project, &one(Some("hero"), "ghost")).to_string();
    assert!(
        refusal.contains("ghost"),
        "the refusal names the Member: {refusal}"
    );

    let absent = id("absent");
    let refusal = refused(&fixture.project, &one(None, &absent.to_string())).to_string();
    assert!(
        refusal.contains(&absent.to_string()),
        "the refusal names the Asset Id: {refusal}"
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

    let text = inspected(&project, &tree("broken")).text();
    let absent = line(&text, &missing.to_string());
    assert!(
        absent.contains("no Member holds this Asset Id"),
        "a reference that no Member answers is reported: {absent}"
    );
}

#[test]
fn the_machine_readable_form_holds_the_member_tree() {
    let fixture = ModelProject::new();

    let document = value(&inspected(&fixture.project, &tree("hero")));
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
        bundles[0]["path"], "/assets/hero.asset",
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

    let document = value(&inspected(&fixture.project, &table("hero")));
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

    let one_member = value(&inspected(&fixture.project, &one(Some("hero"), &body)));
    assert_eq!(one_member["view"], "member", "the document names its view");
    let member = &one_member["member"];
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

    // A Member that no Root Declaration declares and that no payload references
    // reports the settings that it has, which are none.
    let plain = value(&inspected(&fixture.project, &one(Some("hero"), "hero")));
    assert_eq!(
        plain["member"]["settings"]["state"], "none",
        "a Member that no Root Declaration declares reports no settings: {plain}"
    );
}

#[test]
fn the_inspection_reads_the_bundle_that_a_mount_serves() {
    let project = Project::new();
    project.bundle(
        "hero",
        [(id("rooted"), named_data("rooted", &shader(0x01)))],
    );
    project.write(
        "assets.lua",
        br#"
mount("/assets", "alt")
build("hero", {
  skin = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
"#,
    );
    project.write(
        "alt/hero.asset",
        &bundle([(id("mounted"), named_data("mounted", &shader(0x02)))]),
    );

    let output = run(&project, &["inspect", "hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the inspection of the Bundle that the Mount serves succeeds:\n{}",
        reported(&output)
    );
    assert!(
        printed(&output).contains("mounted"),
        "the inspection reads the Bundle from the Mount that serves its path: {}",
        printed(&output)
    );
    assert!(
        !printed(&output).contains("rooted"),
        "the inspection reads no Bundle below the project root at that path: {}",
        printed(&output)
    );
}

#[test]
fn the_program_prints_the_report_of_an_inspection_on_its_standard_output() {
    let fixture = ModelProject::new();

    let output = run(&fixture.project, &["inspect", "hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the inspection of a Bundle succeeds:\n{}",
        reported(&output)
    );
    assert!(
        printed(&output).contains("hero  Model Collection Asset"),
        "the report of the inspection reaches the standard output: {}",
        printed(&output)
    );
    assert!(
        reported(&output).is_empty(),
        "an inspection writes no progress line: {}",
        reported(&output)
    );
}

#[test]
fn the_machine_readable_form_of_an_inspection_is_one_document() {
    let fixture = ModelProject::new();

    let output = run(&fixture.project, &["inspect", "hero", "--json"]);

    assert_eq!(exit_code(&output), 0, "{}", reported(&output));
    let text = printed(&output);
    assert_eq!(
        text.lines().count(),
        1,
        "the machine-readable form is one document: {text}"
    );
    let document: serde_json::Value =
        serde_json::from_str(&text).expect("the document reads as JSON");
    assert_eq!(document["command"], "inspect", "{document}");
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
fn a_refusal_exits_two_and_writes_the_reason_on_the_standard_error() {
    let fixture = ModelProject::new();

    let output = run(&fixture.project, &["inspect", "ghost"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a Bundle Name that holds no Bundle is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("declares no Bundle named ghost"),
        "the refusal reaches the standard error: {}",
        reported(&output)
    );
    assert!(
        printed(&output).is_empty(),
        "a refusal writes no document: {}",
        printed(&output)
    );
}
