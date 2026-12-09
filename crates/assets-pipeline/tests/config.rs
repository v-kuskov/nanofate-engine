use std::{collections::BTreeMap, sync::Arc};

use assets::ImageAssetPurpose;
use assets_pipeline::{
    config::{ConfigChain, ConfigError, ContentConfig, Resolution},
    processor::{
        Channel, ImageSettings, PcmSettings, Processor, ProcessorRegistry, ProcessorSettings,
    },
};
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

const ROOT: &str = "/content/assets.toml";
const UI: &str = "/content/ui/assets.toml";

fn writable_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    builder.build()
}

fn save(vfs: &Vfs, path: &str, text: &str) {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, text.as_bytes()).unwrap();
}

fn parse(path: &str, text: &str) -> ContentConfig {
    ContentConfig::parse(VfsPath::new(path).unwrap(), text)
        .unwrap_or_else(|error| panic!("{path} does not parse: {error}"))
}

fn chain(files: &[(&str, &str)]) -> ConfigChain {
    let mut files = files.iter();
    let (path, text) = files.next().expect("a chain holds a root config");
    let mut chain = ConfigChain::new(parse(path, text));
    for (path, text) in files {
        chain.push(parse(path, text));
    }
    chain
}

fn resolve(files: &[(&str, &str)], source: &str) -> Result<Option<Resolution>, ConfigError> {
    chain(files).resolve(&ProcessorRegistry::new(), &VfsPath::new(source).unwrap())
}

fn settings(files: &[(&str, &str)], source: &str) -> ProcessorSettings {
    resolve(files, source)
        .unwrap_or_else(|error| panic!("{source} does not resolve: {error}"))
        .unwrap_or_else(|| panic!("{source} names no processor"))
        .settings()
        .clone()
}

fn error(files: &[(&str, &str)], source: &str) -> ConfigError {
    resolve(files, source).expect_err("the source does not resolve")
}

fn error_of(text: &str, source: &str) -> ConfigError {
    let path = VfsPath::new(ROOT).unwrap();
    let config = match ContentConfig::parse(path, text) {
        Ok(config) => config,
        Err(error) => return error,
    };
    ConfigChain::new(config)
        .resolve(&ProcessorRegistry::new(), &VfsPath::new(source).unwrap())
        .expect_err("the config does not resolve")
}

fn assert_names(error: &ConfigError, names: &[&str]) {
    let message = error.to_string();
    for name in names {
        assert!(message.contains(name), "{message} does not name {name}");
    }
}

fn image(purpose: ImageAssetPurpose, mips: bool, compression: bool) -> ProcessorSettings {
    ProcessorSettings::Image(ImageSettings {
        purpose,
        mips,
        compression,
    })
}

#[test]
fn the_extension_table_selects_the_processor() {
    let files = [(
        ROOT,
        r#"
version = 1

[[rule]]
match = "**/*.slang"
stage = "vertex"
"#,
    )];
    let cases = [
        ("/content/a.gltf", "geometry"),
        ("/content/a.glb", "geometry"),
        ("/content/a.png", "image"),
        ("/content/a.jpeg", "image"),
        ("/content/a.tga", "image"),
        ("/content/a.slang", "shader"),
        ("/content/a.wav", "opus"),
        ("/content/a.flac", "opus"),
    ];
    for (source, processor) in cases {
        assert_eq!(settings(&files, source).name(), processor, "{source}");
    }

    assert!(resolve(&files, "/content/notes.md").unwrap().is_none());
    assert!(
        resolve(&files, "/content/no_extension").unwrap().is_none(),
        "a source without an extension is ignored"
    );
}

#[test]
fn a_rule_names_the_processor_of_an_extension_the_table_does_not_hold() {
    let files = [(
        ROOT,
        r#"
version = 1

[[rule]]
match = "**/*.bin"
processor = "image"
"#,
    )];

    let resolution = resolve(&files, "/content/a.bin").unwrap().unwrap();
    assert!(matches!(resolution.processor(), Processor::Image(_)));
    assert_eq!(resolution.settings().name(), "image");
}

#[test]
fn a_deeper_config_overrides_the_root() {
    let files = [
        (
            ROOT,
            r#"
version = 1

[default.image]
mips = true
"#,
        ),
        (
            UI,
            r#"
version = 1

[default.image]
compression = true
"#,
        ),
    ];

    assert_eq!(
        settings(&files, "/content/ui/icon.png"),
        image(ImageAssetPurpose::Texture, true, true)
    );
    assert_eq!(
        settings(&files[..1], "/content/icon.png"),
        image(ImageAssetPurpose::Texture, true, false),
        "the config of a sibling directory covers no source"
    );
}

#[test]
fn a_rule_matches_a_glob() {
    let files = [(
        ROOT,
        r#"
version = 1

[[rule]]
match = "ui/**/*.png"
mips = true
"#,
    )];

    assert_eq!(
        settings(&files, "/content/ui/icons/a.png"),
        image(ImageAssetPurpose::Texture, true, false)
    );
    assert_eq!(
        settings(&files, "/content/world/a.png"),
        image(ImageAssetPurpose::Texture, false, false)
    );
    assert_eq!(
        settings(&files, "/content/a.png"),
        image(ImageAssetPurpose::Texture, false, false)
    );
}

#[test]
fn the_last_matching_rule_wins_field_by_field() {
    let files = [(
        ROOT,
        r#"
version = 1

[[rule]]
match = "**/*.png"
mips = true
compression = true

[[rule]]
match = "ui/*.png"
mips = false
"#,
    )];

    assert_eq!(
        settings(&files, "/content/ui/a.png"),
        image(ImageAssetPurpose::Texture, false, true)
    );
    assert_eq!(
        settings(&files, "/content/a.png"),
        image(ImageAssetPurpose::Texture, true, true)
    );
}

#[test]
fn a_rule_patches_only_the_keys_it_names() {
    let files = [(
        ROOT,
        r#"
version = 1

[default.image]
mips = true
compression = true

[[rule]]
match = "ui/*.png"
purpose = "normal"
"#,
    )];

    assert_eq!(
        settings(&files, "/content/ui/a.png"),
        image(ImageAssetPurpose::Normal, true, true)
    );
}

#[test]
fn a_table_setting_reads_its_names_and_values() {
    let files = [(
        ROOT,
        r#"
version = 1

[[rule]]
match = "**/*.slang"
stage = "vertex"
defines = { FLAG = true, VALUE = "2" }
"#,
    )];

    let ProcessorSettings::Shader(settings) = settings(&files, "/content/a.slang") else {
        panic!("a rule selects the shader processor");
    };
    assert_eq!(
        settings.defines,
        BTreeMap::from([
            ("FLAG".to_owned(), None),
            ("VALUE".to_owned(), Some("2".to_owned())),
        ])
    );
}

#[test]
fn a_rule_that_names_another_processor_resets_the_settings() {
    let files = [(
        ROOT,
        r#"
version = 1

[default.image]
mips = true
compression = true

[default.pcm]
channel = "mono"

[[rule]]
match = "**/*.png"
processor = "pcm"
"#,
    )];

    let settings = settings(&files, "/content/a.png");
    assert_eq!(
        settings,
        ProcessorSettings::Pcm(PcmSettings {
            channel: Channel::Mono,
            ..PcmSettings::default()
        }),
        "a switch drops every setting of the processor before it"
    );
}

#[test]
fn a_rule_that_names_the_selected_processor_patches_it() {
    let files = [(
        ROOT,
        r#"
version = 1

[default.image]
mips = true

[[rule]]
match = "**/*.png"
processor = "image"
compression = true
"#,
    )];

    assert_eq!(
        settings(&files, "/content/a.png"),
        image(ImageAssetPurpose::Texture, true, true)
    );
}

#[test]
fn an_unknown_setting_names_the_file_and_the_key() {
    let files = [(
        ROOT,
        r#"
version = 1

[[rule]]
match = "**/*.png"
mip = true
"#,
    )];

    let error = error(&files, "/content/a.png");
    assert_names(&error, &["/content/assets.toml", "mip"]);
}

#[test]
fn a_value_outside_a_closed_set_names_the_file_and_the_key() {
    let files = [(
        ROOT,
        r#"
version = 1

[[rule]]
match = "**/*.png"
purpose = "specular"
"#,
    )];

    let error = error(&files, "/content/a.png");
    assert_names(
        &error,
        &[
            "/content/assets.toml",
            "purpose",
            "texture, non_color, normal",
        ],
    );
}

#[test]
fn an_unset_required_field_names_the_file_and_the_key() {
    let files = [(
        ROOT,
        r#"
version = 1

[[rule]]
match = "**/*.slang"
processor = "shader"
"#,
    )];

    let error = error(&files, "/content/a.slang");
    assert_names(&error, &["/content/assets.toml", "stage"]);
}

#[test]
fn a_version_that_the_cooker_does_not_read_is_an_error() {
    let error = error(&[(ROOT, "version = 2")], "/content/a.png");
    assert_names(&error, &["/content/assets.toml", "version 2"]);
}

#[test]
fn a_version_that_differs_from_the_root_is_an_error() {
    let files = [(ROOT, "version = 1"), (UI, "version = 2")];
    let error = error(&files, "/content/ui/a.png");
    assert_names(&error, &["/content/ui/assets.toml", "version 2"]);
}

#[test]
fn a_config_without_a_version_is_an_error() {
    let error = ContentConfig::parse(VfsPath::new(ROOT).unwrap(), "")
        .expect_err("a config without a version does not parse");
    assert_names(&error, &["/content/assets.toml", "version"]);
}

#[test]
fn a_missing_root_config_is_an_error() {
    let vfs = writable_vfs();
    save(&vfs, UI, "version = 1");

    let error = ConfigChain::load(
        &vfs,
        &VfsPath::new("/content").unwrap(),
        &VfsPath::new("/content/ui").unwrap(),
    )
    .expect_err("a content root without a config does not load");

    assert_names(&error, &["/content", "assets.toml"]);
}

#[test]
fn a_chain_loads_from_the_root_down_to_the_source_directory() {
    let vfs = writable_vfs();
    save(
        &vfs,
        ROOT,
        r#"
version = 1

[default.image]
mips = true
"#,
    );
    save(
        &vfs,
        UI,
        r#"
version = 1

[default.image]
compression = true
"#,
    );

    let registry = ProcessorRegistry::new();
    let root = ConfigChain::load(
        &vfs,
        &VfsPath::new("/content").unwrap(),
        &VfsPath::new("/content").unwrap(),
    )
    .unwrap();
    assert_eq!(
        root.resolve(&registry, &VfsPath::new("/content/a.png").unwrap())
            .unwrap()
            .unwrap()
            .settings()
            .clone(),
        image(ImageAssetPurpose::Texture, true, false)
    );

    let ui = ConfigChain::load(
        &vfs,
        &VfsPath::new("/content").unwrap(),
        &VfsPath::new("/content/ui").unwrap(),
    )
    .unwrap();
    assert_eq!(
        ui.resolve(&registry, &VfsPath::new("/content/ui/a.png").unwrap())
            .unwrap()
            .unwrap()
            .settings()
            .clone(),
        image(ImageAssetPurpose::Texture, true, true)
    );
}

#[test]
fn a_rule_can_stop_a_file_from_being_a_source_of_its_own() {
    let files = [(
        ROOT,
        r#"
version = 1

[[rule]]
match = "shared/**"
cook = false
"#,
    )];

    let resolution = resolve(&files, "/content/shared/tex.png").unwrap().unwrap();
    assert!(!resolution.cook());
    assert_eq!(resolution.settings().name(), "image");

    let resolution = resolve(&files, "/content/world/tex.png").unwrap().unwrap();
    assert!(resolution.cook());
}

#[test]
fn a_config_that_does_not_hold_is_an_error() {
    let cases = [
        (
            r#"version = 1
mode = "fast""#,
            "/content/a.png",
            ["assets.toml", "mode"].as_slice(),
        ),
        (
            r#"version = 1

[[rule]]
processor = "image""#,
            "/content/a.png",
            ["assets.toml", "match"].as_slice(),
        ),
        (
            r#"version = 1

[[rule]]
match = "a["
"#,
            "/content/a.png",
            ["assets.toml", "a["].as_slice(),
        ),
        (
            r#"version = 1

[[rule]]
match = "**/*.png"
processor = "video""#,
            "/content/a.png",
            ["assets.toml", "video"].as_slice(),
        ),
        (
            r#"version = 1

[[rule]]
match = "**/*.png"
mips = "yes""#,
            "/content/a.png",
            ["assets.toml", "mips"].as_slice(),
        ),
        (
            r#"version = 1

[[rule]]
match = "**/*.bin"
mips = true"#,
            "/content/a.bin",
            ["assets.toml", ".bin", "mips"].as_slice(),
        ),
        (
            r#"version = 1

[default.video]
mips = true"#,
            "/content/a.png",
            ["assets.toml", "video"].as_slice(),
        ),
    ];

    for (text, source, names) in cases {
        let error = error_of(text, source);
        assert_names(&error, names);
    }
}

#[test]
fn a_resolution_names_the_config_that_selected_the_processor() {
    let files = [
        (ROOT, "version = 1"),
        (
            UI,
            r#"
version = 1

[[rule]]
match = "*.gltf"
processor = "geometry"
"#,
        ),
    ];

    let resolution = resolve(&files, "/content/ui/a.gltf")
        .expect("the source resolves")
        .expect("a rule selects the processor");

    assert_eq!(resolution.config(), &VfsPath::new(UI).unwrap());
}
