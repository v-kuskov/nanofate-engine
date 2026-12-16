// SPDX-License-Identifier: GPL-3.0-or-later

//! The `validate` command: every Bundle Defect of a Bundle, every Bundle that it
//! names, and whether the sources of a Debug Bundle are current.
//!
//! A validation answers a document, so a test asserts the document that the
//! command hands out. The program stays the seam of the command line alone: the
//! exit code, the stream that each form goes to, and the order in which a run
//! reports every Bundle before it refuses one.
//!
//! A Bundle that carries a defect is written by the test and not cooked, because
//! the writer of `assets` is public: a layout, a packed payload and an Asset Ref
//! of a named type are a few lines of setup. The one check that needs the Asset Id
//! that a Root Declaration implies asks the Asset Script for it, because the
//! script is the one source of truth for that id.

mod common;

use assets::file::{EXTENSION as ASSET_EXTENSION, TRAILER_LEN};
use assets::{Asset, AssetRef, ImageAsset, ModelAsset};
use cook::ToolError;
use cook::json::Report as _;
use cook::project::Forms;
use cook::validate::{Document, Outcome, Request};
use speedy::{Readable, Writable};

use common::{
    Project, bundle, collection, collection_config, data, defects, exit_code, id, image,
    image_config, implied_id, line, named_data, normal_model, printed, reported, run, shader,
    solid_png,
};

/// Returns the request of a validation of the Bundles `names`.
fn named(names: &[String]) -> Request<'_> {
    Request {
        names,
        all: false,
        forms: Forms::Default,
    }
}

/// Returns the request of a validation of every Bundle of the project.
fn every() -> Request<'static> {
    Request {
        names: &[],
        all: true,
        forms: Forms::Default,
    }
}

/// Returns the document of the validation that `request` asks for.
fn validated(project: &Project, request: &Request<'_>) -> Document {
    match cook::validate::run(&project.opened(), request) {
        Outcome::Reported(document) => document,
        Outcome::Refused { reason, .. } => panic!("the validation is refused: {reason}"),
        Outcome::Unresolved(reason) => panic!("the validation is unresolved: {reason}"),
    }
}

/// Returns the reason that the validation of `request` answers nothing.
fn unresolved(project: &Project, request: &Request<'_>) -> ToolError {
    match cook::validate::run(&project.opened(), request) {
        Outcome::Unresolved(reason) => reason,
        Outcome::Reported(document) => {
            panic!("the validation resolves every name: {document:?}")
        }
        Outcome::Refused { reason, .. } => panic!("the validation is refused: {reason}"),
    }
}

/// Returns the machine-readable form of `document`.
fn value(document: &Document) -> serde_json::Value {
    serde_json::to_value(document).expect("the document serializes as JSON")
}

#[test]
fn an_asset_ref_that_resolves_to_nothing_names_the_member_and_the_slot() {
    let project = Project::new();
    project.config("hero", &common::model_config("hero", "content/hero.gltf"));
    let hero = implied_id(&project, "hero");
    let absent = id("absent");
    project.bundle("hero", [(hero, named_data("hero", &normal_model(absent)))]);

    let document = validated(&project, &named(&[String::from("hero")]));
    assert!(!document.sound, "a Bundle that holds a defect is not sound");
    let text = document.text();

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

    let text = validated(&project, &named(&[String::from("hero")])).text();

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

    let text = validated(&project, &named(&[String::from("hero")])).text();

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

    let text = validated(&project, &named(&[String::from("hero")])).text();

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

    let text = validated(&project, &named(&[String::from("hero")])).text();

    let defect = line(&text, "defect");
    assert!(defect.contains("does not open"), "{text}");
    assert!(defect.contains("magic"), "{text}");
    assert!(line(&text, "freshness").contains("not checked"), "{text}");
}

#[test]
fn a_settings_edit_that_no_cook_followed_is_reported() {
    let project = Project::new();
    project.image("hero", &common::png());
    let config = image_config("hero", "content/hero.png");
    project.config("hero", &config);
    let cooked = run(&project, &["hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    // The settings change, and no cook follows them, so the Bundle holds the
    // Member of the settings that it was cooked with.
    project.config("hero", &config.replace("mips = false", "mips = true"));

    let text = validated(&project, &named(&[String::from("hero")])).text();
    assert!(
        line(&text, "Root Asset hero").contains("holds no Member of that Asset Id"),
        "{text}"
    );
}

#[test]
fn a_source_that_changed_after_a_debug_cook_is_freshness_and_not_a_defect() {
    let project = Project::new();
    project.image("hero", &common::png());
    project.config("hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["--debug", "hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    // The source changes, and no cook follows it.
    project.image("hero", &solid_png(2, [200, 40, 9, 255]));

    let document = validated(
        &project,
        &Request {
            forms: Forms::Debug,
            ..named(&[String::from("hero")])
        },
    );
    assert!(
        document.sound,
        "freshness is no Bundle Defect, so the Bundle is sound"
    );
    let text = document.text();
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
    project.image("hero", &common::png());
    project.config("hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let text = validated(
        &project,
        &Request {
            forms: Forms::File,
            ..named(&[String::from("hero")])
        },
    )
    .text();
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
    let wrong = AssetRef::new::<ModelAsset>(one)
        .write_to_vec()
        .expect("the ref serializes");
    body.materials[0].base_color_map = Some(
        AssetRef::<ImageAsset>::read_from_buffer_copying_data(&wrong)
            .expect("a ref reads any stored type"),
    );
    project.bundle(
        "one",
        [
            (one, named_data("one", &image())),
            (id("body"), named_data("body", &body)),
        ],
    );
    project.bundle("two", [(two, named_data("two", &image()))]);

    let text = validated(
        &project,
        &named(&[String::from("one"), String::from("two")]),
    )
    .text();

    assert_eq!(defects(&text), 3, "{text}");
    assert!(text.contains("/assets/one.asset"), "{text}");
    assert!(text.contains("/assets/two.asset"), "{text}");
    assert!(
        line(&text, "/assets/two.asset").contains("members 1"),
        "the sound Bundle is reported too:\n{text}"
    );
}

#[test]
fn a_sound_project_is_sound_and_all_runs_the_same_checks() {
    let project = Project::new();
    project.config("one", &image_config("one", "content/one.png"));
    project.config("two", &image_config("two", "content/two.png"));
    let one = implied_id(&project, "one");
    let two = implied_id(&project, "two");
    project.bundle("one", [(one, named_data("one", &image()))]);
    project.bundle("two", [(two, named_data("two", &image()))]);

    let document = validated(&project, &every());
    assert!(document.sound, "a sound project is sound");
    let text = document.text();
    assert_eq!(defects(&text), 0, "{text}");
    assert!(text.contains("/assets/one.asset"), "{text}");
    assert!(text.contains("/assets/two.asset"), "{text}");
    assert_eq!(text.matches("freshness").count(), 2, "{text}");
}

#[test]
fn both_reports_the_bundle_file_and_the_debug_bundle() {
    let project = Project::new();
    project.image("hero", &common::png());
    project.config("hero", &image_config("hero", "content/hero.png"));
    let release = run(&project, &["hero"]);
    assert_eq!(exit_code(&release), 0, "{}", reported(&release));
    let debug = run(&project, &["--debug", "hero"]);
    assert_eq!(exit_code(&debug), 0, "{}", reported(&debug));

    let text = validated(
        &project,
        &Request {
            forms: Forms::Both,
            ..named(&[String::from("hero")])
        },
    )
    .text();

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
fn a_name_that_no_script_answers_is_unresolved() {
    let project = Project::new();

    let reason = unresolved(&project, &named(&[String::from("nope")])).to_string();
    assert!(
        reason.contains("declares no Bundle named nope"),
        "the refusal names the Bundle Name: {reason}"
    );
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

    let document = value(&validated(
        &project,
        &named(&[String::from("one"), String::from("two")]),
    ));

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
    project.image("hero", &common::png());
    project.config("hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["--debug", "hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let current = value(&validated(
        &project,
        &Request {
            forms: Forms::Debug,
            ..named(&[String::from("hero")])
        },
    ));
    assert_eq!(
        current["bundles"][0]["freshness"]["state"], "current",
        "a Debug Bundle whose sources did not change is current: {current}"
    );

    // The source changes, and no cook follows it.
    project.image("hero", &solid_png(2, [200, 40, 9, 255]));

    let document = value(&validated(
        &project,
        &Request {
            forms: Forms::Debug,
            ..named(&[String::from("hero")])
        },
    ));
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

#[test]
fn a_bundle_defect_exits_one_and_the_report_goes_to_the_standard_output() {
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

    assert_eq!(
        exit_code(&output),
        1,
        "a Bundle Defect is a failed validation:\n{}",
        reported(&output)
    );
    assert!(
        printed(&output).contains("defect"),
        "the report of the validation reaches the standard output: {}",
        printed(&output)
    );
    assert!(
        reported(&output).is_empty(),
        "a validation writes no progress line: {}",
        reported(&output)
    );
}

#[test]
fn an_artifact_that_the_output_tree_does_not_hold_is_a_usage_error() {
    let project = Project::new();
    project.image("hero", &common::png());
    project.image("foe", &common::png());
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
fn a_name_that_no_script_answers_is_refused() {
    let project = Project::new();

    let output = run(&project, &["validate", "nope"]);
    assert_eq!(exit_code(&output), 2, "{}", printed(&output));
    assert!(reported(&output).contains("declares no Bundle named nope"));
    assert!(
        printed(&output).is_empty(),
        "a name that no script answers writes no document: {}",
        printed(&output)
    );
}

#[test]
fn a_run_without_a_name_and_without_all_is_a_usage_error() {
    let project = Project::new();

    let output = run(&project, &["validate"]);
    assert_eq!(exit_code(&output), 2);
    assert!(reported(&output).contains("Usage"));
}
