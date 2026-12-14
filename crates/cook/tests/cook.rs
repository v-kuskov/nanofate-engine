// SPDX-License-Identifier: GPL-3.0-or-later

//! The cook program: the Bundles that it writes for the project that it is given.
//!
//! The cook is a command of the program and no function of the library, so its
//! tests run the program: they assert the exit code, the stream that each form
//! goes to, and the files of the Output Tree that the cook writes.

mod common;

use std::ffi::OsString;

use assets::ImageAsset;
use assets::file::AssetFile;

use common::{
    Project, document, exit_code, image_config, png, printed, reported, run, run_in, solid_png,
};

/// The Image Asset that the Bundle of `path` holds under `name`.
fn image_of(project: &Project, path: &str, name: &str) -> ImageAsset {
    let bytes = project.read(path);
    let file = AssetFile::open(&bytes).expect("the file is a Bundle");
    let reference = file
        .find(name)
        .unwrap_or_else(|| panic!("the Bundle holds an asset named {name}"));
    file.load(reference).expect("the asset decodes")
}

#[test]
fn a_run_without_a_name_and_without_all_is_a_usage_error() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    let output = run(&project, &[]);

    assert_eq!(
        exit_code(&output),
        2,
        "a run that names no Bundle is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("Usage"),
        "the program prints how it is used: {}",
        reported(&output)
    );
    assert!(
        project.output().is_empty(),
        "a usage error cooks nothing: {:?}",
        project.output().keys()
    );
}

#[test]
fn a_name_that_no_config_answers_is_refused_before_any_work() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );

    project.write("content/hero.png", &solid_png(2, [1, 2, 3, 255]));
    project.write("assets/stray.asset", b"a file that no config names");
    let before = project.output();

    let output = run(&project, &["level1/ghost"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a name that no config answers is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("level1/ghost"),
        "the refusal names the Bundle Name: {}",
        reported(&output)
    );
    let after = project.output();
    assert!(
        after.keys().eq(before.keys()),
        "a name that no config answers sweeps nothing: {:?} against {:?}",
        after.keys(),
        before.keys()
    );
    assert!(
        after.get("assets/level1/hero.asset") == before.get("assets/level1/hero.asset"),
        "a name that no config answers cooks nothing"
    );
}

#[test]
fn a_name_that_the_script_does_not_declare_is_a_usage_error_even_when_its_spelling_differs() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    let output = run(&project, &["Level1/Hero"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a name that the script does not declare is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("Level1/Hero"),
        "the refusal names the Bundle Name: {}",
        reported(&output)
    );
    assert!(
        project.output().is_empty(),
        "a name that the script does not declare cooks nothing: {:?}",
        project.output().keys()
    );
}

#[test]
fn a_named_cook_leaves_an_unnamed_bundle_intact() {
    let project = Project::new();
    project.image("hero", &png());
    project.image("foe", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );
    assert!(
        project.holds("assets/level1/hero.asset") && project.holds("assets/level1/foe.asset"),
        "a cook of every Bundle writes the Bundle of every config: {:?}",
        project.output().keys()
    );
    let before = project.output();

    project.write("content/hero.png", &solid_png(2, [4, 5, 6, 255]));
    project.write("content/foe.png", &solid_png(2, [9, 8, 7, 255]));
    let output = run(&project, &["level1/hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the named Bundle cooks:\n{}",
        reported(&output)
    );
    let after = project.output();
    assert!(
        after.get("assets/level1/hero.asset") != before.get("assets/level1/hero.asset"),
        "a named cook writes the Bundle of the config that it names"
    );
    assert!(
        after.get("assets/level1/foe.asset") == before.get("assets/level1/foe.asset"),
        "a named cook leaves the Bundle that it does not name intact"
    );
    assert!(
        after.keys().eq(before.keys()),
        "a named cook leaves every other file of the Output Tree in place: {:?} against {:?}",
        after.keys(),
        before.keys()
    );
}

#[test]
fn cooks_the_bundle_of_the_name_that_it_is_given() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    let output = run(&project, &["level1/hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the cook of a Bundle that reads succeeds:\n{}",
        reported(&output)
    );
    assert!(
        printed(&output).is_empty(),
        "a cook writes no progress line to stdout: {}",
        printed(&output)
    );
    assert!(
        reported(&output).contains("assets/level1/hero.asset"),
        "the progress of the cook names the Bundle that it wrote: {}",
        reported(&output)
    );

    let image = image_of(&project, "assets/level1/hero.asset", "hero");
    assert_eq!(
        image.mip_count(),
        1,
        "the Bundle holds the image that its config declares"
    );
}

#[test]
fn cooks_every_bundle_of_the_project() {
    let project = Project::new();
    project.image("hero", &png());
    project.image("foe", &png());
    project.image("sky", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));
    project.config("sky", &image_config("sky", "content/sky.png"));

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        0,
        "a cook of every Bundle succeeds:\n{}",
        reported(&output)
    );
    for name in ["level1/hero", "level1/foe", "sky"] {
        let image = image_of(
            &project,
            &format!("assets/{name}.asset"),
            name.rsplit('/').next().expect("the name holds a part"),
        );
        assert_eq!(
            image.mip_count(),
            1,
            "a cook of every Bundle writes the Bundle of {name}"
        );
    }
    assert!(
        project.holds("assets/level1/hero.asset"),
        "the Bundle of a nested config keeps the directory of its config: {:?}",
        project.output().keys()
    );
}

#[test]
fn a_cook_with_one_worker_writes_the_bundle_of_the_name() {
    let project = Project::new();
    project.image("hero", &png());
    project.image("foe", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));

    let output = run(&project, &["--workers", "1", "level1/hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "a cook on one Worker succeeds:\n{}",
        reported(&output)
    );
    let image = image_of(&project, "assets/level1/hero.asset", "hero");
    assert_eq!(
        image.mip_count(),
        1,
        "a cook on one Worker writes the Bundle of the name"
    );
}

#[test]
fn a_debug_cook_writes_a_debug_bundle_and_leaves_the_bundle_file_in_place() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );
    let before = project.read("assets/level1/hero.asset");

    let output = run(&project, &["--debug", "level1/hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the Debug cook succeeds:\n{}",
        reported(&output)
    );
    assert!(
        project.read("assets/level1/hero.asset") == before,
        "a Debug cook leaves the Bundle file in place"
    );
    let index = project.read("assets/level1/hero/index.toml");
    let index = String::from_utf8(index).expect("the Name Index is text");
    assert!(
        index.contains("hero"),
        "the Debug Bundle names its Root Asset: {index}"
    );
    let assets = project
        .output()
        .into_keys()
        .filter(|path| {
            path.starts_with("assets/level1/hero/")
                && !path.ends_with("index.toml")
                && !path.ends_with("bundle.db")
        })
        .count();
    assert_eq!(
        assets, 1,
        "a Debug cook writes one Debug Mode Asset for the one Member of the Bundle"
    );
}

#[test]
fn a_bundle_that_fails_to_cook_exits_one_and_keeps_the_file_of_the_earlier_cook() {
    let project = Project::new();
    project.image("hero", &png());
    project.image("foe", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));
    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );
    let before = project.read("assets/level1/foe.asset");

    project.remove("content/foe.png");
    let output = run(&project, &["level1/foe"]);

    assert_eq!(
        exit_code(&output),
        1,
        "a Bundle that does not cook is a failed cook:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("content/foe.png"),
        "the failure names the source that does not read: {}",
        reported(&output)
    );
    assert!(
        project.read("assets/level1/foe.asset") == before,
        "a cook that fails keeps the file of the earlier cook"
    );
}

#[test]
fn a_debug_cook_in_which_a_member_fails_exits_one() {
    let project = Project::new();
    project.image("hero", &png());
    project.image("foe", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));
    let cooked = run(&project, &["--debug", "--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );

    project.remove("content/foe.png");
    let output = run(&project, &["--debug", "--all"]);

    assert_eq!(
        exit_code(&output),
        1,
        "a cook in which a Member failed exits 1:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("content/foe.png"),
        "the failure names the source that does not read: {}",
        reported(&output)
    );
    let assets = project
        .output()
        .into_keys()
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or_default();
            name.len() == 32 && name.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .count();
    assert_eq!(
        assets, 2,
        "a Debug cook keeps the Debug Mode Asset of the Member that failed"
    );
}

#[test]
fn cooks_the_project_of_the_current_directory_by_default() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    let output = run_in(project.path(), &[OsString::from("--all")]);

    assert_eq!(
        exit_code(&output),
        0,
        "a cook without a project cooks the current directory:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/level1/hero.asset"),
        "the cook writes into the project of the current directory: {:?}",
        project.output().keys()
    );
}

#[test]
fn the_project_flag_selects_the_project_from_any_directory() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    let elsewhere = Project::new();

    let output = run_in(
        elsewhere.path(),
        &[
            OsString::from("--project"),
            project.path().as_os_str().to_owned(),
            OsString::from("--all"),
        ],
    );

    assert_eq!(
        exit_code(&output),
        0,
        "a cook of a project that the command line names succeeds:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/level1/hero.asset"),
        "the cook writes into the project that it is given: {:?}",
        project.output().keys()
    );
}

#[test]
fn the_machine_readable_form_holds_one_document() {
    let project = Project::new();
    project.image("hero", &png());
    project.image("foe", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));

    let output = run(&project, &["--all", "--json"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the cook succeeds:\n{}",
        reported(&output)
    );
    let document = document(&output);
    assert_eq!(
        document["command"], "cook",
        "the document names its command"
    );
    assert_eq!(
        document["mode"], "release",
        "the document names the Cook Mode"
    );
    assert_eq!(
        document["packed"], 2,
        "the document counts the Members that the cook packed: {document}"
    );
    assert_eq!(
        document["failures"].as_array().map(Vec::len),
        Some(0),
        "a cook that packs every Member reports no failure: {document}"
    );
    let bundles = document["bundles"]
        .as_array()
        .expect("the document holds the Bundles that the cook wrote");
    assert_eq!(
        bundles.len(),
        2,
        "the document holds every Bundle of the cook: {document}"
    );
    let mut outputs: Vec<&str> = bundles
        .iter()
        .filter_map(|bundle| bundle["output"].as_str())
        .collect();
    outputs.sort_unstable();
    assert_eq!(
        outputs,
        ["/assets/level1/foe.asset", "/assets/level1/hero.asset"],
        "a Bundle is named by the path of the form that the cook wrote"
    );
}

#[test]
fn a_failure_of_the_machine_readable_form_is_one_document() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    let cooked = run(&project, &["level1/hero"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the project cooks:\n{}",
        reported(&cooked)
    );
    project.write("content/hero.png", b"this is no image");

    // A Release cook imports every source before it packs, so a source that does
    // not read fails the Bundle and no Member of it.
    let output = run(&project, &["level1/hero", "--json"]);

    assert_eq!(
        exit_code(&output),
        1,
        "a Bundle that does not cook exits 1:\n{}",
        reported(&output)
    );
    let release = document(&output);
    let errors = release["errors"]
        .as_array()
        .expect("the document holds the failures of the cook");
    let error = errors
        .first()
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("the document reports the failure of the cook: {release}"));
    assert!(
        error.contains("/content/hero.png"),
        "a failure names the source that does not read: {error}"
    );
    assert_eq!(
        release["failures"].as_array().map(Vec::len),
        Some(0),
        "a Release cook fails no Member of its own: {release}"
    );

    // A Debug cook packs Member by Member, so the same source fails one Member
    // and the Bundle keeps what the earlier cook wrote.
    let output = run(&project, &["level1/hero", "--debug", "--json"]);

    assert_eq!(
        exit_code(&output),
        1,
        "a cook in which a Member did not cook exits 1, and the Bundle is kept:\n{}",
        reported(&output)
    );
    let debug = document(&output);
    let failures = debug["failures"]
        .as_array()
        .expect("the document holds the Members that did not cook");
    let failure = failures
        .first()
        .unwrap_or_else(|| panic!("the document reports the Member that did not cook: {debug}"));
    let id = failure["id"]
        .as_str()
        .expect("a failure names the Asset Id of its Member");
    assert_eq!(
        id.len(),
        32,
        "an Asset Id prints in 32 hex characters: {id}"
    );
    assert_eq!(
        failure["source"], "/content/hero.png",
        "a failure names the source that does not read: {failure}"
    );
}

#[test]
fn the_machine_readable_form_writes_no_color() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    for args in [vec!["level1/hero"], vec!["level1/hero", "--json"]] {
        let output = run(&project, &args);
        assert_eq!(
            exit_code(&output),
            0,
            "the cook succeeds:\n{}",
            reported(&output)
        );
        assert!(
            !printed(&output).contains('\u{1b}'),
            "the program writes no color when the standard output is not a terminal: {:?}",
            printed(&output)
        );
    }
}

#[test]
fn a_usage_error_of_the_machine_readable_form_writes_no_document() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));

    let output = run(&project, &["--json", "level1/ghost"]);

    assert_eq!(
        exit_code(&output),
        2,
        "a name that no config answers is a usage error:\n{}",
        reported(&output)
    );
    assert!(
        printed(&output).is_empty(),
        "a usage error writes no document: {}",
        printed(&output)
    );
}

#[test]
fn the_human_form_prints_the_duration_of_each_bundle_and_of_the_cook() {
    let project = Project::new();
    project.image("hero", &png());
    project.image("foe", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the cook succeeds:\n{}",
        reported(&output)
    );
    let err = reported(&output);
    assert!(
        err.contains("cook finished in"),
        "the human form prints how long the cook took: {err}"
    );
    assert!(
        err.lines()
            .any(|line| line.contains("finished with") && line.contains("Members in")),
        "the human form prints how long each Bundle took and how many Members it holds: {err}"
    );
}

#[test]
fn the_machine_readable_form_carries_the_time_of_each_bundle_and_of_the_cook() {
    let project = Project::new();
    project.image("hero", &png());
    project.image("foe", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    project.config("level1/foe", &image_config("foe", "content/foe.png"));

    let output = run(&project, &["--all", "--json"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the cook succeeds:\n{}",
        reported(&output)
    );
    let document = document(&output);
    let duration = document["duration_ms"]
        .as_u64()
        .unwrap_or_else(|| panic!("the document carries the duration of the cook: {document}"));
    let bundles = document["bundles"]
        .as_array()
        .expect("the document holds the Bundles that the cook wrote");
    assert_eq!(
        bundles.len(),
        2,
        "the document holds every Bundle: {document}"
    );
    for bundle in bundles {
        let took = bundle["duration_ms"]
            .as_u64()
            .unwrap_or_else(|| panic!("a Bundle carries its duration: {bundle}"));
        assert!(
            took <= duration,
            "a Bundle takes no longer than the cook: {bundle} against {duration}"
        );
        let packed = bundle["packed"]
            .as_u64()
            .expect("a Bundle counts what it packed");
        let current = bundle["current"]
            .as_u64()
            .expect("a Bundle counts what it kept current");
        let members = bundle["members"].as_u64().unwrap_or_else(|| {
            panic!("a Bundle carries the number of Members that it holds: {bundle}")
        });
        assert_eq!(
            members,
            packed + current,
            "the Member count of a Bundle is every Member that it settled: {bundle}"
        );
    }
}

#[test]
fn the_default_log_level_sends_the_pipeline_warning_to_the_standard_error() {
    let project = Project::new();
    project.image("hero", &png());
    project.config("level1/hero", &image_config("hero", "content/hero.png"));
    let debug = run(&project, &["--debug", "--all"]);
    assert_eq!(
        exit_code(&debug),
        0,
        "the Debug cook succeeds:\n{}",
        reported(&debug)
    );

    let quiet = run(&project, &["--all", "--json", "--quiet"]);
    assert_eq!(
        exit_code(&quiet),
        0,
        "the quiet cook succeeds:\n{}",
        reported(&quiet)
    );
    assert!(
        !reported(&quiet).contains("Debug Bundle"),
        "a quiet run prints no pipeline warning: {}",
        reported(&quiet)
    );

    let default = run(&project, &["--all", "--json"]);
    assert_eq!(
        exit_code(&default),
        0,
        "the default cook succeeds:\n{}",
        reported(&default)
    );
    assert!(
        reported(&default).contains("Debug Bundle"),
        "a default run sends the pipeline warning to the standard error: {}",
        reported(&default)
    );

    let verbose = run(&project, &["--all", "--json", "--verbose"]);
    assert_eq!(
        exit_code(&verbose),
        0,
        "the verbose cook succeeds:\n{}",
        reported(&verbose)
    );
    assert!(
        reported(&verbose).contains("Debug Bundle"),
        "a verbose run sends the pipeline warning to the standard error: {}",
        reported(&verbose)
    );
    let document = document(&verbose);
    assert_eq!(
        document["command"], "cook",
        "the standard output holds the document alone, with no log line: {document}"
    );
}
