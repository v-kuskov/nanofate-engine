// SPDX-License-Identifier: GPL-3.0-or-later

//! The Asset Script: a project whose assets.lua declares its Bundles.

mod common;

use common::{Project, exit_code, line, png, printed, reported, run};

/// The Asset Script that declares one Image Root Asset named `skin` of the
/// Bundle `hero` and chooses its settings from `DEBUG`.
fn debug_script() -> &'static str {
    r#"
build("hero", {
  skin = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = DEBUG,
    compression = not DEBUG,
  },
})
"#
}

/// The Asset Script that declares one Image Root Asset named `skin` of the
/// Bundle `hero`.
fn image_script() -> &'static str {
    r#"
build("hero", {
  skin = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
"#
}

#[test]
fn an_asset_script_cooks_its_bundle() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the project cooks:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/hero.asset"),
        "the cook writes the Bundle that the script declares: {:?}",
        project.output().keys()
    );
}

#[test]
fn inspect_shows_the_members_and_settings_of_an_asset_script_bundle() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    let cooked = run(&project, &["--all"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let output = run(&project, &["inspect", "--asset", "skin", "hero"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the inspection succeeds:\n{}",
        reported(&output)
    );
    let text = printed(&output);
    let settings = line(&text, "settings  /assets.lua");
    assert!(
        settings.contains("root skin"),
        "the settings name the Root Asset that the script declares: {settings}"
    );
    assert!(
        settings.contains("mips=false"),
        "the settings hold the value that the script declares: {settings}"
    );
}

#[test]
fn validate_checks_the_plan_that_the_asset_script_declares() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    let cooked = run(&project, &["--debug", "--all"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let sound = run(&project, &["validate", "hero", "--debug"]);
    assert_eq!(
        exit_code(&sound),
        0,
        "the Bundle matches the plan of the Asset Script:\n{}",
        printed(&sound)
    );

    project.write(
        "assets.lua",
        image_script()
            .replace("mips = false", "mips = true")
            .as_bytes(),
    );
    let stale = run(&project, &["validate", "hero", "--debug"]);
    assert_eq!(
        exit_code(&stale),
        1,
        "a settings change that no cook followed is a defect:\n{}",
        printed(&stale)
    );
    assert!(
        printed(&stale).contains("defect"),
        "the report names the defect of the changed plan: {}",
        printed(&stale)
    );
}

#[test]
fn the_asset_script_requires_a_build_script() {
    let project = Project::new();
    project.image("hero", &png());
    project.write(
        "build-scripts/texture.lua",
        br#"return function(source)
  return {
    source = source,
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  }
end
"#,
    );
    project.write(
        "assets.lua",
        br#"
local texture = require("texture")

build("hero", {
  skin = texture("/content/hero.png"),
})
"#,
    );

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the Asset Script reaches the Build Script through require:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/hero.asset"),
        "the cook writes the Bundle that the required Build Script declares: {:?}",
        project.output().keys()
    );
}

#[test]
fn a_build_script_requires_another_build_script() {
    let project = Project::new();
    project.image("hero", &png());
    project.write(
        "build-scripts/base.lua",
        br#"return function(source)
  return {
    source = source,
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  }
end
"#,
    );
    project.write(
        "build-scripts/texture.lua",
        br#"local base = require("base")

return function(source, mips)
  local declaration = base(source)
  declaration.mips = mips
  return declaration
end
"#,
    );
    project.write(
        "assets.lua",
        br#"
local texture = require("texture")

build("hero", {
  skin = texture("/content/hero.png", true),
})
"#,
    );

    let cooked = run(&project, &["--all"]);
    assert_eq!(
        exit_code(&cooked),
        0,
        "the Build Script reaches another Build Script through require:\n{}",
        reported(&cooked)
    );

    let output = run(&project, &["inspect", "--asset", "skin", "hero"]);
    assert_eq!(
        exit_code(&output),
        0,
        "the inspection succeeds:\n{}",
        reported(&output)
    );
    let text = printed(&output);
    let settings = line(&text, "settings  /assets.lua");
    assert!(
        settings.contains("mips=true"),
        "the declaration carries the value that the derived Build Script set: {settings}"
    );
}

#[test]
fn a_required_build_script_does_not_load_by_itself() {
    let project = Project::new();
    project.image("hero", &png());
    project.write(
        "build-scripts/unused.lua",
        br#"error("the Build Script loaded without require")
"#,
    );
    project.write("assets.lua", image_script().as_bytes());

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        0,
        "an unrequired Build Script does not load:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/hero.asset"),
        "the cook writes the Bundle of the Asset Script: {:?}",
        project.output().keys()
    );
}

#[test]
fn a_project_without_build_scripts_cooks() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the absent build-scripts directory is fine:\n{}",
        reported(&output)
    );
    assert!(project.holds("assets/hero.asset"));
}

#[test]
fn a_mount_serves_a_root_declaration_source_and_the_project_root_stays_mounted() {
    let project = Project::new();
    project.write("alt/hero.png", &png());
    project.image("backdrop", &png());
    project.write(
        "assets.lua",
        br#"
mount("/mounted", "alt")
build("hero", {
  mounted = {
    source = "/mounted/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
  rooted = {
    source = "/content/backdrop.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
"#,
    );

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the mounted source and the source below the project root cook:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/hero.asset"),
        "the cook writes the Bundle whose sources the mounts serve: {:?}",
        project.output().keys()
    );
}

#[test]
fn a_mount_after_a_build_call_serves_the_source_of_that_declaration() {
    let project = Project::new();
    project.write("alt/hero.png", &png());
    project.write(
        "assets.lua",
        br#"
build("hero", {
  skin = {
    source = "/mounted/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
mount("/mounted", "alt")
"#,
    );

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the Mount that follows the build call serves the source:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/hero.asset"),
        "the cook writes the Bundle of the declaration: {:?}",
        project.output().keys()
    );
}

#[test]
fn an_unserved_source_fails_before_any_write_and_before_the_sweep() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    let cooked = run(&project, &["--all"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));
    let before = project.output();

    project.write(
        "assets.lua",
        br#"
build("other", {
  missing = {
    source = "/content/missing.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
"#,
    );
    let failed = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&failed),
        1,
        "a source that the mounts do not serve fails the run:\n{}",
        reported(&failed)
    );
    assert!(
        reported(&failed).contains("not served"),
        "the failure names the unserved source: {}",
        reported(&failed)
    );
    assert_eq!(
        project.output(),
        before,
        "the failed run writes no file and sweeps none of the old output"
    );
}

#[test]
fn a_mount_that_the_vfs_rejects_fails_before_any_write_and_before_the_sweep() {
    for mount in [
        r#"mount("/mounted", "missing")"#,
        r#"mount("mounted", "alt")"#,
    ] {
        let project = Project::new();
        project.write("alt/hero.png", &png());
        project.image("hero", &png());
        project.write("assets.lua", image_script().as_bytes());
        let cooked = run(&project, &["--all"]);
        assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));
        let before = project.output();

        project.write(
            "assets.lua",
            format!(
                r#"
{mount}
build("mounted", {{
  skin = {{
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  }},
}})
"#
            )
            .as_bytes(),
        );
        let failed = run(&project, &["--all"]);

        assert_eq!(
            exit_code(&failed),
            1,
            "the VFS rejects {mount}:\n{}",
            reported(&failed)
        );
        assert!(
            reported(&failed).contains("does not hold"),
            "the failure comes from the VFS validation of {mount}: {}",
            reported(&failed)
        );
        assert_eq!(
            project.output(),
            before,
            "the rejected mount {mount} writes no file and sweeps none of the old output"
        );
    }
}

/// Returns the Asset Script that declares the one Image Root Asset `skin` of
/// the Bundle `hero`, with every setting stated as `settings` gives them.
fn image_script_with(settings: &str) -> String {
    format!(
        r#"
build("hero", {{
  skin = {{
    source = "/content/hero.png",
    cook = Cook.image,
{settings}  }},
}})
"#
    )
}

#[test]
fn a_syntax_error_in_the_asset_script_stops_the_cook_before_any_write_or_sweep() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    let cooked = run(&project, &["--all"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));
    let debug = run(&project, &["--debug", "--all"]);
    assert_eq!(exit_code(&debug), 0, "{}", reported(&debug));
    let before = project.output();

    project.write("assets.lua", b"build(\"hero\", {");

    let failed = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&failed),
        1,
        "the syntax error fails the cook:\n{}",
        reported(&failed)
    );
    assert!(
        reported(&failed).contains("/assets.lua"),
        "the failure names the Asset Script: {}",
        reported(&failed)
    );
    assert!(
        reported(&failed).contains("does not execute"),
        "the failure says that the script does not execute: {}",
        reported(&failed)
    );
    assert_eq!(
        project.output(),
        before,
        "the failed cook writes no file and sweeps none of the old output"
    );
}

#[test]
fn a_runtime_error_in_the_asset_script_stops_the_cook_before_any_write_or_sweep() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    let cooked = run(&project, &["--all"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));
    let debug = run(&project, &["--debug", "--all"]);
    assert_eq!(exit_code(&debug), 0, "{}", reported(&debug));
    let before = project.output();

    project.write("assets.lua", b"error(\"the script failed\")");

    for args in [&["hero"][..], &["--all"][..]] {
        let failed = run(&project, args);

        assert_eq!(
            exit_code(&failed),
            1,
            "the runtime error fails the cook of {args:?}:\n{}",
            reported(&failed)
        );
        let stderr = reported(&failed);
        assert!(
            stderr.contains("/assets.lua"),
            "the failure names the Asset Script: {stderr}"
        );
        assert!(
            stderr.contains("the script failed"),
            "the failure carries the runtime error: {stderr}"
        );
        assert_eq!(
            project.output(),
            before,
            "the failed cook of {args:?} writes no file and sweeps none of the old output"
        );
    }
}

#[test]
fn a_rejected_root_declaration_names_the_bundle_root_and_field_without_writing() {
    let settings = "    purpose = \"texture\",\n    mips = false,\n    compression = false,\n";
    let cases = [
        (
            "compression",
            image_script_with("    purpose = \"texture\",\n    mips = false,\n"),
        ),
        (
            "bogus",
            image_script_with(&format!("{settings}    bogus = true,\n")),
        ),
        (
            "mips",
            image_script_with(&settings.replace("mips = false,", "mips = \"yes\",")),
        ),
    ];

    for (field, script) in cases {
        let project = Project::new();
        project.image("hero", &png());
        project.write("assets.lua", image_script().as_bytes());
        let cooked = run(&project, &["--all"]);
        assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));
        let before = project.output();

        project.write("assets.lua", script.as_bytes());
        let failed = run(&project, &["--all"]);

        assert_eq!(
            exit_code(&failed),
            1,
            "the rejected declaration of {field} fails the cook:\n{}",
            reported(&failed)
        );
        let stderr = reported(&failed);
        assert!(
            stderr.contains("Bundle hero"),
            "the failure names the Bundle: {stderr}"
        );
        assert!(
            stderr.contains("Root Declaration of skin"),
            "the failure names the Root Asset: {stderr}"
        );
        assert!(
            stderr.contains(field),
            "the failure names the field {field}: {stderr}"
        );
        assert_eq!(
            project.output(),
            before,
            "the rejected declaration of {field} writes no file and sweeps none of the old output"
        );
    }
}

#[test]
fn a_repeated_root_asset_name_stops_the_cook_before_any_write_or_sweep() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    let cooked = run(&project, &["--all"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));
    let before = project.output();

    project.write(
        "assets.lua",
        br#"
build("one", {
  skin = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
build("two", {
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

    let failed = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&failed),
        1,
        "the repeated Root Asset name fails the cook:\n{}",
        reported(&failed)
    );
    let stderr = reported(&failed);
    assert!(
        stderr.contains("Root Asset skin") && stderr.contains("one") && stderr.contains("two"),
        "the failure names the Root Asset and both Bundles: {stderr}"
    );
    assert_eq!(
        project.output(),
        before,
        "the failed cook writes no file and sweeps none of the old output"
    );
}

#[test]
fn a_repeated_bundle_name_stops_the_cook_before_any_write_or_sweep() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    let cooked = run(&project, &["--all"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));
    let before = project.output();

    project.write(
        "assets.lua",
        br#"
build("hero", {
  skin = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
build("hero", {
  copy = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = true,
    compression = false,
  },
})
"#,
    );

    let failed = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&failed),
        1,
        "the repeated Bundle Name fails the cook:\n{}",
        reported(&failed)
    );
    let stderr = reported(&failed);
    assert!(
        stderr.contains("Bundle hero") && stderr.contains("more than once"),
        "the failure names the Bundle Name that repeats: {stderr}"
    );
    assert_eq!(
        project.output(),
        before,
        "the failed cook writes no file and sweeps none of the old output"
    );
}

#[test]
fn inspect_and_validate_execute_the_asset_script_before_their_own_work() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    let cooked = run(&project, &["--all"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    for broken in ["this is not Lua", "error(\"the script failed\")"] {
        project.write("assets.lua", broken.as_bytes());

        for args in [
            &["inspect", "hero"][..],
            &["inspect", "--asset", "skin", "hero"][..],
            &["validate", "hero"][..],
            &["validate", "--all"][..],
        ] {
            let output = run(&project, args);

            assert_eq!(
                exit_code(&output),
                2,
                "{args:?} reports the failed Asset Script:\n{}",
                reported(&output)
            );
            assert!(
                printed(&output).is_empty(),
                "{args:?} prints no document when the Asset Script fails: {}",
                printed(&output)
            );
            let stderr = reported(&output);
            assert!(
                stderr.contains("/assets.lua") && stderr.contains("does not execute"),
                "{args:?} reports the Asset Script failure first: {stderr}"
            );
        }
    }
}

#[test]
fn debug_is_false_under_a_release_cook_and_true_under_a_debug_cook() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", debug_script().as_bytes());

    let release = run(&project, &["--all"]);
    assert_eq!(exit_code(&release), 0, "{}", reported(&release));
    let release_view = run(
        &project,
        &["inspect", "--release", "--asset", "skin", "hero"],
    );
    assert_eq!(
        exit_code(&release_view),
        0,
        "the Release inspection succeeds:\n{}",
        reported(&release_view)
    );
    let release_text = printed(&release_view);
    let release_settings = line(&release_text, "settings  /assets.lua");
    assert!(
        release_settings.contains("mips=false"),
        "DEBUG is false under a Release cook, so mips is false: {release_settings}"
    );
    assert!(
        release_settings.contains("compression=true"),
        "DEBUG is false under a Release cook, so compression is true: {release_settings}"
    );
    let release_format = line(&release_text, "  format  ");
    assert!(
        release_format.contains("BC7"),
        "the Release cook follows the derived compression setting: {release_format}"
    );
    assert!(
        line(&release_text, "  mip count  ").contains("  1"),
        "the Release cook follows the derived mip setting: {release_text}"
    );

    let debug = run(&project, &["--debug", "--all"]);
    assert_eq!(exit_code(&debug), 0, "{}", reported(&debug));
    let debug_view = run(&project, &["inspect", "--debug", "--asset", "skin", "hero"]);
    assert_eq!(
        exit_code(&debug_view),
        0,
        "the Debug inspection succeeds:\n{}",
        reported(&debug_view)
    );
    let debug_text = printed(&debug_view);
    let debug_settings = line(&debug_text, "settings  /assets.lua");
    assert!(
        debug_settings.contains("mips=true"),
        "DEBUG is true under a Debug cook, so mips is true: {debug_settings}"
    );
    assert!(
        debug_settings.contains("compression=false"),
        "DEBUG is true under a Debug cook, so compression is false: {debug_settings}"
    );
    let debug_format = line(&debug_text, "  format  ");
    assert!(
        debug_format.contains("R8G8B8A8"),
        "the Debug cook follows the derived compression setting: {debug_format}"
    );
    assert!(
        line(&debug_text, "  mip count  ").contains("  3"),
        "the Debug cook follows the derived mip setting: {debug_text}"
    );
}

#[test]
fn a_debug_cook_follows_the_compression_setting() {
    let project = Project::new();
    project.image("hero", &png());
    project.write(
        "assets.lua",
        br#"
build("hero", {
  skin = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = true,
  },
})
"#,
    );

    let cooked = run(&project, &["--debug", "--all"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));
    let view = run(&project, &["inspect", "--debug", "--asset", "skin", "hero"]);
    assert_eq!(
        exit_code(&view),
        0,
        "the Debug inspection succeeds:\n{}",
        reported(&view)
    );
    let text = printed(&view);
    let format = line(&text, "  format  ");
    assert!(
        format.contains("BC7"),
        "a Debug cook block-compresses when the settings ask for compression: {format}"
    );
}

#[test]
fn every_processor_resolves_from_a_root_declaration() {
    let project = Project::new();
    project.write(
        "assets.lua",
        br#"
build("all", {
  img = { source = "/content/a.png", cook = Cook.image, purpose = "texture", mips = false, compression = false },
  modl = { source = "/content/a.gltf", cook = Cook.model, cone_weight = 0.5, root = "body" },
  coll = { source = "/content/a.gltf", cook = Cook.model_collection, cone_weight = 0.5 },
  shad = { source = "/content/a.slang", cook = Cook.shader, stage = "fragment", defines = { FOO = "BAR", BAZ = true } },
  opus = { source = "/content/a.wav", cook = Cook.opus, sample_rate = "48000", channel = "source", bitrate = "96000", quality = 6 },
  pcm = { source = "/content/a.wav", cook = Cook.pcm, sample_rate = 48000, channel = "source" },
})
"#,
    );

    let output = run(&project, &["validate", "--all"]);

    let stderr = reported(&output);
    assert!(
        !stderr.contains("rejects") && !stderr.contains("does not execute"),
        "every processor resolves from the script:\n{stderr}"
    );
    assert!(
        stderr.contains("no Bundle lies at"),
        "the plan reaches the missing Bundle of the script: {stderr}"
    );
}

/// The Asset Script that declares one Image Root Asset named `skin` of the
/// Bundle `other`.
fn alternate_script() -> &'static str {
    r#"
build("other", {
  skin = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
"#
}

#[test]
fn the_script_parameter_cooks_another_asset_script_in_place_of_assets_lua() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    project.write("alternate.lua", alternate_script().as_bytes());

    let output = run(&project, &["--all", "--script", "alternate.lua"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the project cooks with the named Asset Script:\n{}",
        reported(&output)
    );
    assert!(
        project.holds("assets/other.asset"),
        "the cook writes the Bundle that the named Asset Script declares: {:?}",
        project.output().keys()
    );
    assert!(
        !project.holds("assets/hero.asset"),
        "the cook ignores the declarations of assets.lua: {:?}",
        project.output().keys()
    );
}

#[test]
fn inspect_uses_the_declarations_of_the_script_parameter() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    project.write("alternate.lua", alternate_script().as_bytes());
    let cooked = run(&project, &["--all", "--script", "alternate.lua"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let output = run(&project, &["--script", "alternate.lua", "inspect", "other"]);

    assert_eq!(
        exit_code(&output),
        0,
        "the inspection reads the Bundle that the named Asset Script declares:\n{}",
        reported(&output)
    );
    assert!(
        printed(&output).contains("other"),
        "the inspection prints the named Bundle: {}",
        printed(&output)
    );
}

#[test]
fn validate_uses_the_declarations_of_the_script_parameter() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());
    project.write("alternate.lua", alternate_script().as_bytes());
    let cooked = run(&project, &["--debug", "--all", "--script", "alternate.lua"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let sound = run(
        &project,
        &["validate", "other", "--debug", "--script", "alternate.lua"],
    );
    assert_eq!(
        exit_code(&sound),
        0,
        "the Bundle matches the plan of the named Asset Script:\n{}",
        printed(&sound)
    );

    project.write(
        "alternate.lua",
        alternate_script()
            .replace("mips = false", "mips = true")
            .as_bytes(),
    );
    let stale = run(
        &project,
        &["validate", "other", "--debug", "--script", "alternate.lua"],
    );
    assert_eq!(
        exit_code(&stale),
        1,
        "a settings change of the named Asset Script that no cook followed is a defect:\n{}",
        printed(&stale)
    );
    assert!(
        printed(&stale).contains("defect"),
        "the report names the defect of the changed plan: {}",
        printed(&stale)
    );
}

#[test]
fn a_script_parameter_that_names_no_file_fails() {
    let project = Project::new();
    project.image("hero", &png());
    project.write("assets.lua", image_script().as_bytes());

    let output = run(&project, &["--all", "--script", "missing.lua"]);

    assert_eq!(
        exit_code(&output),
        1,
        "a script parameter that names no file fails the cook:\n{}",
        reported(&output)
    );
    assert!(
        reported(&output).contains("/missing.lua"),
        "the failure names the script that does not read: {}",
        reported(&output)
    );
}

#[test]
fn a_relative_source_is_rejected() {
    let project = Project::new();
    project.image("hero", &png());
    project.write(
        "assets.lua",
        br#"
build("hero", {
  skin = {
    source = "content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
"#,
    );

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        1,
        "a source that is not a Virtual Path fails the run:\n{}",
        reported(&output)
    );
    let stderr = reported(&output);
    assert!(
        stderr.contains("content/hero.png") && stderr.contains("not name a virtual path"),
        "the failure names the relative source: {stderr}"
    );
}

#[test]
fn a_bundle_name_that_is_a_path_is_rejected() {
    let project = Project::new();
    project.image("hero", &png());
    project.write(
        "assets.lua",
        br#"
build("level1/hero", {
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

    let output = run(&project, &["--all"]);

    assert_eq!(
        exit_code(&output),
        1,
        "a Bundle Name that is a path fails the run:\n{}",
        reported(&output)
    );
    let stderr = reported(&output);
    assert!(
        stderr.contains("level1/hero") && stderr.contains("not a path"),
        "the failure names the path as the reason: {stderr}"
    );
}

#[test]
fn validate_runs_only_the_mode_of_the_artifact_it_reads() {
    let project = Project::new();
    project.image("hero", &png());
    project.write(
        "assets.lua",
        br#"
if DEBUG then
  error("the Debug script fails")
end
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
    let cooked = run(&project, &["hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let validated = run(&project, &["validate", "hero"]);

    assert_eq!(
        exit_code(&validated),
        0,
        "a Release-only validation does not execute the Debug script:\n{}",
        printed(&validated)
    );
    assert!(
        !reported(&validated).contains("the Debug script fails"),
        "the Debug script did not run: {}",
        reported(&validated)
    );
}

#[test]
fn inspect_runs_the_script_for_each_mode_of_the_artifacts_it_reads() {
    let project = Project::new();
    project.image("hero", &png());
    project.write(
        "assets.lua",
        br#"
if not DEBUG then
  error("the Release script fails")
end
build("hero", {
  skin = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = DEBUG,
    compression = not DEBUG,
  },
})
"#,
    );
    let release = run(&project, &["hero"]);
    assert_eq!(exit_code(&release), 1, "the Release cook fails on purpose");

    let project = Project::new();
    project.image("hero", &png());
    project.write(
        "assets.lua",
        br#"
if DEBUG then
  error("the Debug script fails")
end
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
    let cooked = run(&project, &["hero"]);
    assert_eq!(exit_code(&cooked), 0, "{}", reported(&cooked));

    let inspected = run(&project, &["inspect", "hero", "--both"]);

    assert_eq!(
        exit_code(&inspected),
        2,
        "a Release-only Bundle does not read a Debug artifact:\n{}",
        reported(&inspected)
    );
    let stderr = reported(&inspected);
    assert!(
        stderr.contains("Debug Bundle") && !stderr.contains("the Debug script fails"),
        "the inspection resolved the artifact before it executed the Debug script: {stderr}"
    );
}

#[test]
fn inspect_both_reports_a_failure_of_either_mode_script() {
    let project = Project::new();
    project.bundle(
        "hero",
        [(
            common::id("hero"),
            common::named_data("hero", &common::image()),
        )],
    );
    project.debug(
        "hero",
        [(
            common::id("hero"),
            common::named_data("hero", &common::image()),
        )],
    );
    project.write(
        "assets.lua",
        br#"
if not DEBUG then
  error("the Release script fails")
end
build("hero", {
  skin = {
    source = "/content/placeholder.png",
    cook = Cook.image,
    purpose = "texture",
    mips = false,
    compression = false,
  },
})
"#,
    );

    let inspected = run(&project, &["inspect", "hero", "--both"]);

    assert_eq!(
        exit_code(&inspected),
        2,
        "the Release script failure of --both is reported:\n{}",
        reported(&inspected)
    );
    assert!(
        reported(&inspected).contains("the Release script fails"),
        "the failure comes from the Release mode: {}",
        reported(&inspected)
    );
}

#[test]
fn inspect_asset_uses_the_plan_of_the_mode_of_each_artifact() {
    let project = Project::new();
    project.image("hero", &png());
    project.image("other", &png());
    project.write(
        "assets.lua",
        br#"
build("rel", {
  rel = {
    source = "/content/hero.png",
    cook = Cook.image,
    purpose = "texture",
    mips = DEBUG,
    compression = not DEBUG,
  },
})
build("dbg", {
  dbg = {
    source = "/content/other.png",
    cook = Cook.image,
    purpose = "texture",
    mips = DEBUG,
    compression = not DEBUG,
  },
})
"#,
    );
    let release = run(&project, &["rel"]);
    assert_eq!(exit_code(&release), 0, "{}", reported(&release));
    let debug = run(&project, &["--debug", "dbg"]);
    assert_eq!(exit_code(&debug), 0, "{}", reported(&debug));

    let inspected = run(&project, &["inspect", "--asset", "rel"]);

    assert_eq!(
        exit_code(&inspected),
        0,
        "the inspection reads the Release artifact with the Release plan:\n{}",
        reported(&inspected)
    );
    let text = printed(&inspected);
    let settings = line(&text, "settings  /assets.lua");
    assert!(
        settings.contains("root rel") && settings.contains("mips=false"),
        "the settings come from the Release plan: {settings}"
    );
}
