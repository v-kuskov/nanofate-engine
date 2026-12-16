// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use assets::{
    Asset, AssetId, AudioAsset, FontAsset, ImageAsset, ImageAssetPurpose, ModelAsset,
    ModelCollectionAsset, ShaderAsset, ShaderAssetType,
};
use assets_pipeline::{
    dependency::DependencyContext,
    processor::{
        AudioQuality, Channel, ContentProcessor, FieldDescriptor, FieldKind, FontSettings,
        ImageSettings, ModelCollectionSettings, ModelSettings, OpusSettings, PcmSettings,
        Processor, ProcessorEntry, ProcessorRegistry, ProcessorSettings, SettingValue,
        SettingsError, ShaderSettings,
    },
};
use backend::vk;
use vfs::VfsPath;

fn dependencies() -> DependencyContext {
    DependencyContext::new(
        VfsPath::new("/content/source.gltf").unwrap(),
        AssetId::of(&[b"source"]),
    )
}

fn keys(fields: &[FieldDescriptor]) -> Vec<&'static str> {
    fields.iter().map(FieldDescriptor::key).collect()
}

fn field<'a>(fields: &'a [FieldDescriptor], key: &str) -> &'a FieldDescriptor {
    fields
        .iter()
        .find(|field| field.key() == key)
        .unwrap_or_else(|| panic!("the settings declare no field named {key}"))
}

fn values<const N: usize>(pairs: [(&str, SettingValue); N]) -> BTreeMap<String, SettingValue> {
    pairs
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

fn image_values() -> BTreeMap<String, SettingValue> {
    values([
        ("purpose", SettingValue::Text("texture".to_owned())),
        ("mips", SettingValue::Bool(false)),
        ("compression", SettingValue::Bool(false)),
    ])
}

fn model_values() -> BTreeMap<String, SettingValue> {
    values([
        ("cone_weight", SettingValue::Float(0.5)),
        ("root", SettingValue::Text("__ROOT__".to_owned())),
    ])
}

fn shader_values() -> BTreeMap<String, SettingValue> {
    values([
        ("stage", SettingValue::Text("fragment".to_owned())),
        ("defines", SettingValue::Table(BTreeMap::new())),
    ])
}

fn opus_values() -> BTreeMap<String, SettingValue> {
    values([
        ("sample_rate", SettingValue::Text("48000".to_owned())),
        ("channel", SettingValue::Text("source".to_owned())),
        ("bitrate", SettingValue::Text("96000".to_owned())),
        ("quality", SettingValue::Integer(6)),
    ])
}

fn pcm_values() -> BTreeMap<String, SettingValue> {
    values([
        ("sample_rate", SettingValue::Integer(48_000)),
        ("channel", SettingValue::Text("source".to_owned())),
    ])
}

fn font_values() -> BTreeMap<String, SettingValue> {
    values([
        ("size", SettingValue::Integer(32)),
        (
            "zones",
            SettingValue::Table(BTreeMap::from([(
                "latin".to_owned(),
                Some("U+0020..U+007E".to_owned()),
            )])),
        ),
        ("correct_error", SettingValue::Bool(false)),
    ])
}

#[test]
fn font_settings_declare_the_fields_an_editor_draws() {
    let fields = FontSettings::FIELDS;

    assert_eq!(keys(fields), ["size", "zones", "correct_error"]);
    assert_eq!(
        field(fields, "size").kind(),
        FieldKind::Integer { min: 8, max: 40 }
    );
    assert_eq!(field(fields, "zones").kind(), FieldKind::Table);
    assert_eq!(field(fields, "correct_error").kind(), FieldKind::Bool);
}

#[test]
fn image_settings_declare_the_fields_an_editor_draws() {
    let fields = ImageSettings::FIELDS;

    assert_eq!(keys(fields), ["purpose", "mips", "compression"]);
    assert_eq!(
        field(fields, "purpose").kind(),
        FieldKind::Choice(&["texture", "non_color", "normal"])
    );
    assert_eq!(field(fields, "mips").kind(), FieldKind::Bool);
    assert_eq!(field(fields, "compression").kind(), FieldKind::Bool);
}

#[test]
fn geometry_settings_declare_the_fields_an_editor_draws() {
    let fields = ModelSettings::FIELDS;

    assert_eq!(keys(fields), ["cone_weight", "root"]);
    assert_eq!(
        field(fields, "cone_weight").kind(),
        FieldKind::Float { min: 0.0, max: 1.0 }
    );
    assert_eq!(field(fields, "root").kind(), FieldKind::Text);
}

#[test]
fn collection_settings_declare_the_fields_an_editor_draws() {
    let fields = ModelCollectionSettings::FIELDS;

    assert_eq!(keys(fields), ["cone_weight"]);
    assert_eq!(
        field(fields, "cone_weight").kind(),
        FieldKind::Float { min: 0.0, max: 1.0 }
    );
}

#[test]
fn shader_settings_declare_a_stage_and_a_table_of_defines() {
    let fields = ShaderSettings::FIELDS;

    assert_eq!(keys(fields), ["stage", "defines"]);
    let stage = field(fields, "stage");
    let FieldKind::Choice(stages) = stage.kind() else {
        panic!("the stage is not a choice: {:?}", stage.kind());
    };
    assert_eq!(
        stages,
        [
            "vertex",
            "fragment",
            "task",
            "mesh",
            "compute",
            "ray_gen",
            "any_hit",
            "closest_hit",
            "miss",
            "intersection",
            "callable",
        ]
    );
    assert_eq!(field(fields, "defines").kind(), FieldKind::Table);
}

#[test]
fn opus_settings_declare_the_fields_an_editor_draws() {
    let fields = OpusSettings::FIELDS;

    assert_eq!(
        keys(fields),
        ["sample_rate", "channel", "bitrate", "quality"]
    );
    assert_eq!(
        field(fields, "sample_rate").kind(),
        FieldKind::Choice(&["8000", "12000", "16000", "24000", "48000"])
    );
    assert_eq!(
        field(fields, "channel").kind(),
        FieldKind::Choice(&["source", "mono", "stereo"])
    );
    assert_eq!(
        field(fields, "bitrate").kind(),
        FieldKind::Choice(&[
            "16000", "24000", "32000", "48000", "64000", "96000", "128000", "192000", "256000",
        ])
    );
    assert_eq!(
        field(fields, "quality").kind(),
        FieldKind::Integer { min: 0, max: 10 }
    );
}

#[test]
fn pcm_settings_declare_the_fields_an_editor_draws() {
    let fields = PcmSettings::FIELDS;

    assert_eq!(keys(fields), ["sample_rate", "channel"]);
    assert_eq!(
        field(fields, "sample_rate").kind(),
        FieldKind::Integer {
            min: 1,
            max: i64::from(u32::MAX)
        }
    );
    assert_eq!(
        field(fields, "channel").kind(),
        FieldKind::Choice(&["source", "mono", "stereo"])
    );
}

#[test]
fn image_settings_build_from_every_stated_value() {
    let settings = ImageSettings::from_values(values([
        ("purpose", SettingValue::Text("normal".to_owned())),
        ("mips", SettingValue::Bool(true)),
        ("compression", SettingValue::Bool(true)),
    ]))
    .unwrap();

    assert_eq!(settings.purpose, ImageAssetPurpose::Normal);
    assert!(settings.mips, "the mips value did not reach the field");
    assert!(
        settings.compression,
        "the compression value did not reach the field"
    );
}

#[test]
fn a_stage_value_sets_the_stage_of_a_shader() {
    let mut map = shader_values();
    map.insert("stage".to_owned(), SettingValue::Text("ray_gen".to_owned()));

    let settings = ShaderSettings::from_values(map).unwrap();

    assert_eq!(settings.stage, ShaderAssetType::RayGen);
}

#[test]
fn a_defines_value_sets_the_defines_of_a_shader() {
    let mut map = shader_values();
    map.insert(
        "defines".to_owned(),
        SettingValue::Table(BTreeMap::from([("FLAG".to_owned(), None)])),
    );

    let settings = ShaderSettings::from_values(map).unwrap();

    assert_eq!(
        settings.defines,
        BTreeMap::from([("FLAG".to_owned(), None)])
    );
}

#[test]
fn a_quality_level_sets_the_audio_quality() {
    let mut map = opus_values();
    map.insert("quality".to_owned(), SettingValue::Integer(10));

    let settings = OpusSettings::from_values(map).unwrap();

    assert_eq!(settings.audio_quality, AudioQuality::Quality10);
}

#[test]
fn every_setting_of_every_processor_is_required() {
    let registry = ProcessorRegistry::new();
    let complete = [
        ("image", image_values()),
        ("model", model_values()),
        (
            "model_collection",
            values([("cone_weight", SettingValue::Float(0.5))]),
        ),
        ("shader", shader_values()),
        ("opus", opus_values()),
        ("pcm", pcm_values()),
        ("font", font_values()),
    ];

    assert_eq!(registry.entries().count(), complete.len());
    for (name, full) in &complete {
        let entry = registry
            .get(name)
            .unwrap_or_else(|| panic!("the registry holds no {name} processor"));
        assert_eq!(
            entry
                .settings(full.clone())
                .expect("every setting is stated")
                .name(),
            *name
        );
        for field in entry.fields() {
            let mut missing = full.clone();
            missing.remove(field.key());
            let error = entry
                .settings(missing)
                .expect_err("a missing setting is rejected");
            assert!(
                matches!(&error, SettingsError::MissingField { key, .. } if key == field.key()),
                "{name}.{}: {error:?}",
                field.key()
            );
            assert!(error.to_string().contains(field.key()), "{error}");
        }
    }
}

#[test]
fn a_missing_setting_names_the_field() {
    let mut map = image_values();
    map.remove("compression");

    let error = ImageSettings::from_values(map).unwrap_err();

    assert_eq!(
        error.to_string(),
        "the field compression of the image Processor Settings is required and holds no value"
    );
}

#[test]
fn an_unknown_key_is_rejected_with_its_name() {
    let mut map = image_values();
    map.insert(
        "puropse".to_owned(),
        SettingValue::Text("normal".to_owned()),
    );

    let error = ImageSettings::from_values(map).unwrap_err();

    assert!(
        matches!(error, SettingsError::UnknownField { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("puropse"), "{error}");
}

#[test]
fn a_value_of_the_wrong_kind_is_rejected_with_the_name_of_the_key() {
    let mut map = image_values();
    map.insert("mips".to_owned(), SettingValue::Text("yes".to_owned()));

    let error = ImageSettings::from_values(map).unwrap_err();

    assert!(
        matches!(error, SettingsError::WrongKind { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("mips"), "{error}");
}

#[test]
fn a_name_outside_a_closed_set_is_rejected_with_the_key_and_the_set() {
    let mut map = shader_values();
    map.insert("stage".to_owned(), SettingValue::Text("pixel".to_owned()));

    let error = ShaderSettings::from_values(map).unwrap_err();

    assert!(
        matches!(error, SettingsError::UnknownChoice { .. }),
        "{error:?}"
    );
    let message = error.to_string();
    assert!(message.contains("stage"), "{message}");
    assert!(message.contains("pixel"), "{message}");
    assert!(message.contains("fragment"), "{message}");
}

#[test]
fn a_value_of_the_wrong_kind_names_the_kind_of_the_field_and_the_kind_it_got() {
    let mut map = image_values();
    map.insert("mips".to_owned(), SettingValue::Integer(1));
    let error = ImageSettings::from_values(map).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the field mips of the image Processor Settings holds a yes or no value, not a whole number"
    );

    let mut map = image_values();
    map.insert("purpose".to_owned(), SettingValue::Bool(true));
    let error = ImageSettings::from_values(map).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the field purpose of the image Processor Settings holds a name, not a yes or no value"
    );

    let mut map = shader_values();
    map.insert("defines".to_owned(), SettingValue::Text("FLAG".to_owned()));
    let error = ShaderSettings::from_values(map).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the field defines of the shader Processor Settings holds a table of names to values, not a name"
    );
}

#[test]
fn a_value_outside_the_range_of_a_field_is_rejected_with_the_name_of_the_key() {
    let mut map = model_values();
    map.insert("cone_weight".to_owned(), SettingValue::Float(1.5));

    let error = ModelSettings::from_values(map).unwrap_err();

    assert!(
        matches!(error, SettingsError::OutOfRange { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("cone_weight"), "{error}");
}

#[test]
fn the_registry_builds_the_settings_of_the_processor_it_names() {
    let mut map = pcm_values();
    map.insert("channel".to_owned(), SettingValue::Text("mono".to_owned()));

    let settings = ProcessorRegistry::new()
        .get("pcm")
        .unwrap()
        .settings(map)
        .unwrap();

    assert_eq!(
        settings,
        ProcessorSettings::Pcm(PcmSettings {
            sample_rate: assets_pipeline::processor::PcmSampleRate::new(48_000).unwrap(),
            channel: Channel::Mono,
        })
    );
}

/// Returns values of the kind that `field` declares: both ends of its range,
/// every name of its closed set, or an empty table beside a table of one name.
fn probes(field: &FieldDescriptor) -> Vec<SettingValue> {
    match field.kind() {
        FieldKind::Bool => vec![SettingValue::Bool(true), SettingValue::Bool(false)],
        FieldKind::Float { min, max } => vec![SettingValue::Float(min), SettingValue::Float(max)],
        FieldKind::Integer { min, max } => {
            vec![SettingValue::Integer(min), SettingValue::Integer(max)]
        }
        FieldKind::Choice(names) => names
            .iter()
            .map(|name| SettingValue::Text((*name).to_owned()))
            .collect(),
        FieldKind::Table => vec![
            SettingValue::Table(BTreeMap::new()),
            SettingValue::Table(BTreeMap::from([("SAMPLE".to_owned(), None)])),
        ],
        FieldKind::Text => vec![
            SettingValue::Text("SAMPLE".to_owned()),
            SettingValue::Text("OTHER".to_owned()),
        ],
    }
}

/// Returns a value of the kind that `field` declares.
fn value_of(field: &FieldDescriptor) -> SettingValue {
    match field.kind() {
        FieldKind::Bool => SettingValue::Bool(true),
        FieldKind::Float { min, .. } => SettingValue::Float(min),
        FieldKind::Integer { max, .. } => SettingValue::Integer(max),
        FieldKind::Choice(names) => SettingValue::Text(names[names.len() - 1].to_owned()),
        FieldKind::Table => SettingValue::Table(BTreeMap::from([("SAMPLE".to_owned(), None)])),
        FieldKind::Text => SettingValue::Text("SAMPLE".to_owned()),
    }
}

/// Returns a complete map of values for every field of `entry`.
fn complete(entry: &ProcessorEntry) -> BTreeMap<String, SettingValue> {
    entry
        .fields()
        .iter()
        .map(|field| (field.key().to_owned(), value_of(field)))
        .collect()
}

#[test]
fn the_registry_names_the_asset_type_of_every_processor() {
    let registry = ProcessorRegistry::new();

    assert_eq!(
        registry.get("image").unwrap().asset_type(),
        ImageAsset::TYPE
    );
    assert_eq!(
        registry.get("model").unwrap().asset_type(),
        ModelAsset::TYPE
    );
    assert_eq!(
        registry.get("shader").unwrap().asset_type(),
        ShaderAsset::TYPE
    );
    assert_eq!(registry.get("opus").unwrap().asset_type(), AudioAsset::TYPE);
    assert_eq!(registry.get("pcm").unwrap().asset_type(), AudioAsset::TYPE);
    assert!(
        registry.get("mesh").is_none(),
        "the registry holds no mesh processor"
    );
}

/// A report prints the label of the entry of the Asset Type Id that a Member
/// carries, so two entries that write one asset type give it one label, and no
/// entry leaves its label out.
#[test]
fn the_registry_labels_the_asset_type_of_every_processor() {
    let registry = ProcessorRegistry::new();
    let entries: Vec<ProcessorEntry> = registry.entries().cloned().collect();

    for (index, entry) in entries.iter().enumerate() {
        assert!(
            !entry.label().is_empty(),
            "the {} entry holds no label",
            entry.name()
        );
        for other in &entries[index + 1..] {
            if entry.asset_type() == other.asset_type() {
                assert_eq!(
                    entry.label(),
                    other.label(),
                    "the {} and {} entries write one asset type under two labels",
                    entry.name(),
                    other.name()
                );
            }
        }
    }
}

/// One declaration per processor emits the entry, so the registry holds one
/// entry per processor and no two entries claim one name.
///
/// The Asset Type Id names the payload and not the processor, so the Opus and
/// the PCM processor both write the Audio Asset and share its type. A distinct
/// Asset Type Id per processor is therefore not a criterion, because it cannot
/// hold: the six entries name the five Asset types that the crate declares.
#[test]
fn the_registry_holds_one_entry_per_processor_under_a_name_of_its_own() {
    let registry = ProcessorRegistry::new();
    let names: Vec<&str> = registry.entries().map(ProcessorEntry::name).collect();
    let distinct: BTreeSet<&str> = names.iter().copied().collect();

    assert_eq!(
        names,
        [
            "image",
            "model",
            "model_collection",
            "shader",
            "opus",
            "pcm",
            "font"
        ],
        "the registry does not hold one entry per processor"
    );
    assert_eq!(distinct.len(), names.len(), "two entries share one name");

    let written: BTreeSet<_> = [
        ImageAsset::TYPE,
        ModelAsset::TYPE,
        ModelCollectionAsset::TYPE,
        ShaderAsset::TYPE,
        AudioAsset::TYPE,
        FontAsset::TYPE,
    ]
    .into_iter()
    .collect();
    let named: BTreeSet<_> = registry.entries().map(ProcessorEntry::asset_type).collect();

    assert_eq!(
        named, written,
        "an entry names an Asset Type Id that no Asset of the pipeline declares"
    );
}

#[test]
fn every_field_of_every_processor_takes_a_value_of_the_kind_that_it_declares() {
    let registry = ProcessorRegistry::new();

    for entry in registry.entries() {
        for field in entry.fields() {
            let mut map = complete(entry);
            map.insert(field.key().to_owned(), value_of(field));
            entry.settings(map).unwrap_or_else(|error| {
                panic!(
                    "the {} processor rejects {}: {error}",
                    entry.name(),
                    field.key()
                )
            });
        }
    }
}

#[test]
fn every_name_of_a_closed_set_selects_one_value_of_the_field() {
    let registry = ProcessorRegistry::new();

    for entry in registry.entries() {
        for field in entry.fields() {
            let FieldKind::Choice(names) = field.kind() else {
                continue;
            };
            let mut selected = Vec::new();
            for name in names {
                let mut map = complete(entry);
                map.insert(
                    field.key().to_owned(),
                    SettingValue::Text((*name).to_owned()),
                );
                let settings = entry.settings(map).unwrap_or_else(|error| {
                    panic!(
                        "the {} processor rejects {}={name}: {error}",
                        entry.name(),
                        field.key()
                    )
                });
                assert!(
                    !selected.contains(&settings),
                    "two names of {} select one value",
                    field.key()
                );
                selected.push(settings);
            }
        }
    }
}

#[test]
fn a_whole_number_field_takes_the_range_that_its_descriptor_declares() {
    let registry = ProcessorRegistry::new();

    for entry in registry.entries() {
        for field in entry.fields() {
            let FieldKind::Integer { min, max } = field.kind() else {
                continue;
            };
            for value in [min, max] {
                let mut map = complete(entry);
                map.insert(field.key().to_owned(), SettingValue::Integer(value));
                entry.settings(map).unwrap_or_else(|error| {
                    panic!(
                        "the {} processor rejects {}={value}: {error}",
                        entry.name(),
                        field.key()
                    )
                });
            }
            for value in [min.checked_sub(1), max.checked_add(1)]
                .into_iter()
                .flatten()
            {
                let mut map = complete(entry);
                map.insert(field.key().to_owned(), SettingValue::Integer(value));
                let error = entry
                    .settings(map)
                    .expect_err("a value outside the range is rejected");
                assert!(
                    matches!(error, SettingsError::OutOfRange { .. }),
                    "{error:?}"
                );
                assert!(error.to_string().contains(field.key()), "{error}");
            }
        }
    }
}

/// Two requests share one Member when their settings read the same, so the
/// canonical text of the settings must name every field that they declare.
#[test]
fn the_canonical_text_of_the_settings_names_every_field() {
    let registry = ProcessorRegistry::new();

    for entry in registry.entries() {
        for field in entry.fields() {
            let mut texts = Vec::new();
            for value in probes(field) {
                let mut map = complete(entry);
                map.insert(field.key().to_owned(), value);
                let settings = entry.settings(map).unwrap_or_else(|error| {
                    panic!(
                        "the {} processor rejects {}: {error}",
                        entry.name(),
                        field.key()
                    )
                });
                let text = settings.canonical();
                if !texts.contains(&text) {
                    texts.push(text);
                }
            }
            assert!(
                texts.len() > 1,
                "the canonical text of the {} settings omits {}",
                entry.name(),
                field.key()
            );
        }
    }
}

/// Equal settings produce equal text and settings that differ in every field
/// produce different text, so one text never stands for two Members.
#[test]
fn image_settings_that_differ_in_every_field_produce_different_text() {
    let settings = ImageSettings {
        purpose: ImageAssetPurpose::Normal,
        mips: true,
        compression: true,
    };
    let same = ImageSettings {
        purpose: ImageAssetPurpose::Normal,
        mips: true,
        compression: true,
    };
    let other = ImageSettings {
        purpose: ImageAssetPurpose::Texture,
        mips: false,
        compression: false,
    };

    assert_eq!(
        settings.canonical(),
        same.canonical(),
        "equal settings produce different text"
    );
    assert_ne!(
        settings.canonical(),
        other.canonical(),
        "settings that differ in every field produce one text"
    );
}

#[test]
fn a_shader_without_a_stage_fails_to_build_settings() {
    let registry = ProcessorRegistry::new();
    let entry = registry.get("shader").unwrap();
    let mut map = shader_values();
    map.remove("stage");

    let error = entry.settings(map).unwrap_err();

    assert!(
        matches!(error, SettingsError::MissingField { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("stage"), "{error}");
}

#[test]
fn the_registry_builds_a_processor_that_works_with_the_settings_it_is_given() {
    let registry = ProcessorRegistry::new();
    let settings = registry
        .get("image")
        .unwrap()
        .settings(values([
            ("purpose", SettingValue::Text("texture".to_owned())),
            ("mips", SettingValue::Bool(true)),
            ("compression", SettingValue::Bool(true)),
        ]))
        .unwrap();

    let Processor::Image(processor) = registry.get("image").unwrap().construct(settings) else {
        panic!("the registry built another processor than the image processor");
    };
    let image = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        8,
        8,
        image::Rgba([10, 20, 30, 255]),
    ));
    let asset = processor
        .process(Arc::new(image.into()), &mut dependencies())
        .unwrap();

    assert_eq!(asset.format(), vk::Format::BC7_SRGB_BLOCK);
    assert_eq!(asset.mip_count(), 4);
}

#[test]
#[should_panic(expected = "reserved Root Declaration key")]
fn a_processor_setting_field_may_not_carry_the_source_key() {
    let _ = FieldDescriptor::new("source", FieldKind::Bool);
}

#[test]
#[should_panic(expected = "reserved Root Declaration key")]
fn a_processor_setting_field_may_not_carry_the_cook_key() {
    let _ = FieldDescriptor::new("cook", FieldKind::Bool);
}
