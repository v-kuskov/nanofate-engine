// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::BTreeMap, sync::Arc};

use assets::ImageAssetPurpose;
use assets_pipeline::{
    bundle::{BundleConfig, ConfigError, EXTENSION, FORMAT_VERSION},
    processor::{ImageSettings, Processor, ProcessorRegistry, ProcessorSettings},
};
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

const CONFIG: &str = "/bundles/level1.toml";

fn writable_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    builder.build()
}

fn parse(text: &str) -> Result<BundleConfig, ConfigError> {
    BundleConfig::parse(VfsPath::new(CONFIG).unwrap(), text)
}

fn roots(text: &str) -> Vec<assets_pipeline::bundle::RootAsset> {
    parse(text)
        .unwrap_or_else(|error| panic!("the config does not parse: {error}"))
        .roots(&ProcessorRegistry::new())
        .unwrap_or_else(|error| panic!("the config does not resolve: {error}"))
}

fn error(text: &str) -> ConfigError {
    let registry = ProcessorRegistry::new();
    match parse(text) {
        Ok(config) => config
            .roots(&registry)
            .expect_err("the config does not resolve"),
        Err(error) => error,
    }
}

fn assert_names(error: &ConfigError, names: &[&str]) {
    let message = error.to_string();
    for name in names {
        assert!(message.contains(name), "{message} does not name {name}");
    }
}

#[test]
fn the_config_declares_one_root_per_table() {
    let roots = roots(
        r#"
version = 1

[[root]]
name = "hero"
source = "content/hero.gltf"

[root.settings.model]
cone_weight = 0.5
root = "body"

[[root]]
name = "sky"
source = "content/sky.png"

[root.settings.image]
purpose = "texture"
mips = true
compression = false
"#,
    );

    assert_eq!(roots.len(), 2, "the config declares two roots");
    assert_eq!(roots[0].name(), "hero");
    assert_eq!(roots[0].source().as_str(), "/content/hero.gltf");
    assert!(matches!(roots[0].processor(), Processor::Model(_)));
    assert_eq!(roots[0].settings().name(), "model");
    assert_eq!(roots[1].name(), "sky");
    assert_eq!(roots[1].source().as_str(), "/content/sky.png");
    assert!(matches!(roots[1].processor(), Processor::Image(_)));
    assert_eq!(
        roots[1].settings().clone(),
        ProcessorSettings::Image(ImageSettings {
            purpose: ImageAssetPurpose::Texture,
            mips: true,
            compression: false,
        }),
        "the block states every setting of its processor"
    );
}

#[test]
fn the_settings_block_names_the_processor_and_the_extension_selects_nothing() {
    let roots = roots(
        r#"
version = 1

[[root]]
name = "atlas"
source = "content/atlas.bin"

[root.settings.image]
purpose = "texture"
mips = true
compression = false

[[root]]
name = "blip"
source = "content/blip.png"

[root.settings.pcm]
sample_rate = 48000
channel = "source"
"#,
    );

    assert_eq!(
        roots[0].settings().name(),
        "image",
        "a block selects the processor of a source whose extension selects nothing"
    );
    assert_eq!(
        roots[1].settings().name(),
        "pcm",
        "the extension of a source selects no processor"
    );
}

#[test]
fn a_table_setting_reads_its_names_and_values() {
    let roots = roots(
        r#"
version = 1

[[root]]
name = "sky"
source = "content/sky.slang"

[root.settings.shader]
stage = "vertex"
defines = { FLAG = true, VALUE = "2" }
"#,
    );

    let ProcessorSettings::Shader(settings) = roots[0].settings() else {
        panic!("the block selects the shader processor");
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
fn a_root_with_no_settings_block_names_no_processor() {
    let error = error(
        r#"
version = 1

[[root]]
name = "hero"
source = "content/hero.gltf"
"#,
    );

    assert_names(&error, &[CONFIG, "hero"]);
    assert!(
        matches!(error, ConfigError::NoProcessor { .. }),
        "{error:?}"
    );
}

#[test]
fn a_root_with_two_settings_blocks_names_two_processors() {
    let error = error(
        r#"
version = 1

[[root]]
name = "hero"
source = "content/hero.gltf"

[root.settings.model]
cone_weight = 0.5
root = "body"

[root.settings.image]
purpose = "texture"
mips = true
compression = false
"#,
    );

    assert_names(&error, &[CONFIG, "hero", "model", "image"]);
    assert!(
        matches!(error, ConfigError::TwoProcessors { .. }),
        "{error:?}"
    );
}

#[test]
fn a_settings_block_that_names_an_unknown_processor_is_an_error() {
    let error = error(
        r#"
version = 1

[[root]]
name = "hero"
source = "content/hero.gltf"

[root.settings.video]
mips = true
"#,
    );

    assert_names(&error, &[CONFIG, "hero", "video"]);
    assert!(
        matches!(error, ConfigError::UnknownProcessor { .. }),
        "{error:?}"
    );
}

#[test]
fn a_setting_that_its_processor_does_not_hold_is_an_error() {
    let error = error(
        r#"
version = 1

[[root]]
name = "sky"
source = "content/sky.png"

[root.settings.image]
mip = true
"#,
    );

    assert_names(&error, &[CONFIG, "sky", "mip"]);
    assert!(matches!(error, ConfigError::Settings { .. }), "{error:?}");
}

#[test]
fn a_setting_that_a_declaration_omits_is_an_error() {
    let error = error(
        r#"
version = 1

[[root]]
name = "sky"
source = "content/sky.png"

[root.settings.image]
purpose = "texture"
mips = false
"#,
    );

    assert_names(&error, &[CONFIG, "sky", "compression"]);
    assert!(matches!(error, ConfigError::Settings { .. }), "{error:?}");
}

#[test]
fn a_required_setting_that_holds_no_value_is_an_error() {
    let error = error(
        r#"
version = 1

[[root]]
name = "sky"
source = "content/sky.slang"

[root.settings.shader]
defines = { FLAG = true }
"#,
    );

    assert_names(&error, &[CONFIG, "sky", "stage"]);
    assert!(matches!(error, ConfigError::Settings { .. }), "{error:?}");
}

#[test]
fn a_setting_of_the_wrong_kind_is_an_error() {
    let error = error(
        r#"
version = 1

[[root]]
name = "sky"
source = "content/sky.png"

[root.settings.image]
purpose = "texture"
mips = "yes"
compression = false
"#,
    );

    assert_names(&error, &[CONFIG, "sky", "mips"]);
}

#[test]
fn a_version_that_this_crate_does_not_read_is_an_error() {
    let error = error("version = 2");
    assert_names(&error, &[CONFIG, "version 2"]);
    assert!(matches!(error, ConfigError::Version { found: 2, .. }));
}

#[test]
fn a_config_that_declares_no_root_is_an_error() {
    let error = error("version = 1");
    assert_names(&error, &[CONFIG]);
    assert!(matches!(error, ConfigError::Empty { .. }), "{error:?}");
}

#[test]
fn a_config_that_holds_an_unknown_key_is_an_error() {
    let error = error(
        r#"
version = 1
mode = "fast"
"#,
    );
    assert_names(&error, &[CONFIG, "mode"]);
    assert!(matches!(error, ConfigError::Invalid { .. }), "{error:?}");
}

#[test]
fn a_config_without_a_version_is_an_error() {
    let error = error(
        r#"
[[root]]
name = "hero"
source = "content/hero.gltf"
"#,
    );
    assert_names(&error, &[CONFIG, "version"]);
}

#[test]
fn a_source_that_does_not_name_a_virtual_path_is_an_error() {
    let error = error(
        r#"
version = 1

[[root]]
name = "hero"
source = "content/Hero Model.gltf"

[root.settings.model]
cone_weight = 0.5
root = "body"
"#,
    );

    assert_names(&error, &["hero", "/content/Hero Model.gltf"]);
    assert!(matches!(error, ConfigError::Source { .. }), "{error:?}");
}

#[test]
fn a_config_loads_from_the_vfs() {
    let vfs = writable_vfs();
    let path = VfsPath::new(CONFIG).unwrap();
    vfs.save(
        &path,
        br#"
version = 1

[[root]]
name = "hero"
source = "content/hero.gltf"

[root.settings.model]
cone_weight = 0.5
root = "body"
"#,
    )
    .unwrap();

    let config = BundleConfig::load(&vfs, &path).expect("the config loads");
    assert_eq!(config.path(), &path);
    let roots = config
        .roots(&ProcessorRegistry::new())
        .expect("the config resolves");
    assert_eq!(roots[0].name(), "hero");
}

#[test]
fn a_config_that_the_vfs_does_not_hold_does_not_load() {
    let vfs = writable_vfs();
    let error = BundleConfig::load(&vfs, &VfsPath::new(CONFIG).unwrap())
        .expect_err("the file is not there");

    assert_names(&error, &[CONFIG]);
    assert!(matches!(error, ConfigError::Read { .. }), "{error:?}");
}

#[test]
fn a_config_file_carries_the_toml_extension_and_version_one() {
    assert_eq!(EXTENSION, "toml");
    assert_eq!(FORMAT_VERSION, 1);
}
