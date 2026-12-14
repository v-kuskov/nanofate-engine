// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use assets::{
    Asset, AssetId, AudioAsset, ImageAsset, ImageAssetPurpose, ModelAsset, ModelCollectionAsset,
    ShaderAsset, ShaderAssetType,
};
use assets_pipeline::{
    dependency::DependencyContext,
    processor::{
        AudioQuality, Bitrate, Channel, ContentProcessor, FieldDefault, FieldDescriptor, FieldKind,
        ImageSettings, ModelCollectionSettings, ModelSettings, OpusSampleRate, OpusSettings,
        PcmSettings, Processor, ProcessorEntry, ProcessorRegistry, ProcessorSettings, SettingValue,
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

#[test]
fn image_settings_default_to_a_texture_without_mips_or_compression() {
    let settings = ImageSettings::default();

    assert_eq!(settings.purpose, ImageAssetPurpose::Texture);
    assert!(!settings.mips, "the Mip Levels are on by default");
    assert!(!settings.compression, "compression is on by default");
}

#[test]
fn geometry_settings_default_to_the_balanced_cone_weight() {
    assert_eq!(ModelSettings::default().cone_weight, 0.5);
    assert_eq!(
        ModelSettings::default().root,
        None,
        "no name cooks the whole scene"
    );
}

#[test]
fn shader_settings_default_to_no_stage_and_no_defines() {
    let settings = ShaderSettings::default();

    assert_eq!(settings.stage, None, "a default stage would be a guess");
    assert!(settings.defines.is_empty());
}

#[test]
fn opus_settings_default_to_48000_hz_at_the_source_channels_96_kbit_and_quality_6() {
    let settings = OpusSettings::default();

    assert_eq!(settings.sample_rate, OpusSampleRate::Hz48000);
    assert_eq!(settings.channel, Channel::Source);
    assert_eq!(settings.bitrate, Bitrate::Kbit96);
    assert_eq!(settings.audio_quality, AudioQuality::Quality6);
}

#[test]
fn pcm_settings_default_to_48000_hz_at_the_source_channels() {
    let settings = PcmSettings::default();

    assert_eq!(settings.sample_rate.hertz(), 48000);
    assert_eq!(settings.channel, Channel::Source);
}

#[test]
fn image_settings_declare_the_fields_an_editor_draws() {
    let fields = ImageSettings::FIELDS;

    assert_eq!(keys(fields), ["purpose", "mips", "compression"]);
    assert_eq!(
        field(fields, "purpose").kind(),
        FieldKind::Choice(&["texture", "non_color", "normal"])
    );
    assert_eq!(
        field(fields, "purpose").default(),
        Some(FieldDefault::Choice("texture"))
    );
    assert_eq!(field(fields, "mips").kind(), FieldKind::Bool);
    assert_eq!(
        field(fields, "mips").default(),
        Some(FieldDefault::Bool(false))
    );
    assert_eq!(
        field(fields, "compression").default(),
        Some(FieldDefault::Bool(false))
    );
    assert!(
        fields.iter().all(|field| !field.is_required()),
        "an image field holds no default"
    );
}

#[test]
fn geometry_settings_declare_the_fields_an_editor_draws() {
    let fields = ModelSettings::FIELDS;

    assert_eq!(keys(fields), ["cone_weight", "root"]);
    assert_eq!(
        field(fields, "cone_weight").kind(),
        FieldKind::Float { min: 0.0, max: 1.0 }
    );
    assert_eq!(
        field(fields, "cone_weight").default(),
        Some(FieldDefault::Float(0.5))
    );
    assert!(!field(fields, "cone_weight").is_required());
    assert_eq!(field(fields, "root").kind(), FieldKind::Text);
    assert!(
        field(fields, "root").is_required(),
        "a root with a default would be a guess"
    );
}

#[test]
fn shader_settings_declare_a_required_stage_and_an_empty_table_of_defines() {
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
    assert_eq!(
        stage.default(),
        None,
        "a stage with a default would be a guess"
    );
    assert!(stage.is_required(), "the stage is not required");
    assert_eq!(field(fields, "defines").kind(), FieldKind::Table);
    assert_eq!(
        field(fields, "defines").default(),
        Some(FieldDefault::Table)
    );
    assert!(!field(fields, "defines").is_required());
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
        field(fields, "sample_rate").default(),
        Some(FieldDefault::Choice("48000"))
    );
    assert_eq!(
        field(fields, "channel").kind(),
        FieldKind::Choice(&["source", "mono", "stereo"])
    );
    assert_eq!(
        field(fields, "channel").default(),
        Some(FieldDefault::Choice("source"))
    );
    assert_eq!(
        field(fields, "bitrate").kind(),
        FieldKind::Choice(&[
            "16000", "24000", "32000", "48000", "64000", "96000", "128000", "192000", "256000",
        ])
    );
    assert_eq!(
        field(fields, "bitrate").default(),
        Some(FieldDefault::Choice("96000"))
    );
    assert_eq!(
        field(fields, "quality").kind(),
        FieldKind::Integer { min: 0, max: 10 }
    );
    assert_eq!(
        field(fields, "quality").default(),
        Some(FieldDefault::Integer(6))
    );
    assert!(fields.iter().all(|field| !field.is_required()));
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
        field(fields, "sample_rate").default(),
        Some(FieldDefault::Integer(48_000))
    );
    assert_eq!(
        field(fields, "channel").kind(),
        FieldKind::Choice(&["source", "mono", "stereo"])
    );
    assert!(fields.iter().all(|field| !field.is_required()));
}

#[test]
fn applying_a_key_sets_the_field_of_the_settings() {
    let mut settings = ImageSettings::default();

    settings
        .apply("purpose", SettingValue::Text("normal".to_owned()))
        .unwrap();
    settings.apply("mips", SettingValue::Bool(true)).unwrap();

    assert_eq!(settings.purpose, ImageAssetPurpose::Normal);
    assert!(settings.mips, "the applied key did not reach the field");
}

#[test]
fn applying_a_stage_sets_the_stage_of_a_shader() {
    let mut settings = ShaderSettings::default();

    settings
        .apply("stage", SettingValue::Text("ray_gen".to_owned()))
        .unwrap();

    assert_eq!(settings.stage, Some(ShaderAssetType::RayGen));
}

#[test]
fn applying_defines_replaces_the_table() {
    let mut settings = ShaderSettings::default();

    settings
        .apply(
            "defines",
            SettingValue::Table(BTreeMap::from([("FLAG".to_owned(), None)])),
        )
        .unwrap();

    assert_eq!(
        settings.defines,
        BTreeMap::from([("FLAG".to_owned(), None)])
    );
}

#[test]
fn applying_a_quality_level_sets_the_audio_quality() {
    let mut settings = OpusSettings::default();

    settings
        .apply("quality", SettingValue::Integer(10))
        .unwrap();

    assert_eq!(settings.audio_quality, AudioQuality::Quality10);
}

#[test]
fn an_unknown_key_is_rejected_with_its_name() {
    let error = ImageSettings::default()
        .apply("puropse", SettingValue::Text("normal".to_owned()))
        .unwrap_err();

    assert!(
        matches!(error, SettingsError::UnknownField { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("puropse"), "{error}");
}

#[test]
fn a_value_of_the_wrong_kind_is_rejected_with_the_name_of_the_key() {
    let error = ImageSettings::default()
        .apply("mips", SettingValue::Text("yes".to_owned()))
        .unwrap_err();

    assert!(
        matches!(error, SettingsError::WrongKind { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("mips"), "{error}");
}

#[test]
fn a_name_outside_a_closed_set_is_rejected_with_the_key_and_the_set() {
    let error = ShaderSettings::default()
        .apply("stage", SettingValue::Text("pixel".to_owned()))
        .unwrap_err();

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
    let error = ImageSettings::default()
        .apply("mips", SettingValue::Integer(1))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the field mips holds a yes or no value, not a whole number"
    );

    let error = ImageSettings::default()
        .apply("purpose", SettingValue::Bool(true))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the field purpose holds a name, not a yes or no value"
    );

    let error = ShaderSettings::default()
        .apply("defines", SettingValue::Text("FLAG".to_owned()))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "the field defines holds a table of names to values, not a name"
    );
}

#[test]
fn a_value_outside_the_range_of_a_field_is_rejected_with_the_name_of_the_key() {
    let error = ModelSettings::default()
        .apply("cone_weight", SettingValue::Float(1.5))
        .unwrap_err();

    assert!(
        matches!(error, SettingsError::OutOfRange { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("cone_weight"), "{error}");
}

#[test]
fn the_settings_of_a_processor_apply_the_keys_of_that_processor() {
    let mut settings = ProcessorSettings::Pcm(PcmSettings::default());

    settings
        .apply("channel", SettingValue::Text("mono".to_owned()))
        .unwrap();

    assert_eq!(
        settings,
        ProcessorSettings::Pcm(PcmSettings {
            channel: Channel::Mono,
            ..PcmSettings::default()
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
            "pcm"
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
fn every_registry_entry_holds_the_default_settings_of_its_processor() {
    let registry = ProcessorRegistry::new();
    let expected = [
        ("image", ProcessorSettings::Image(ImageSettings::default())),
        ("model", ProcessorSettings::Model(ModelSettings::default())),
        (
            "model_collection",
            ProcessorSettings::Collection(ModelCollectionSettings::default()),
        ),
        (
            "shader",
            ProcessorSettings::Shader(ShaderSettings::default()),
        ),
        ("opus", ProcessorSettings::Opus(OpusSettings::default())),
        ("pcm", ProcessorSettings::Pcm(PcmSettings::default())),
    ];

    for (name, settings) in &expected {
        let entry = registry
            .get(name)
            .unwrap_or_else(|| panic!("the registry holds no {name} processor"));
        assert_eq!(entry.name(), *name);
        assert_eq!(entry.defaults(), settings, "the {name} defaults");
        assert_eq!(entry.defaults().name(), *name);
    }
    assert_eq!(registry.entries().count(), expected.len());
}

#[test]
fn every_field_of_every_processor_takes_a_value_of_the_kind_that_it_declares() {
    let registry = ProcessorRegistry::new();

    for entry in registry.entries() {
        for field in entry.fields() {
            let mut settings = entry.defaults().clone();
            settings
                .apply(field.key(), value_of(field))
                .unwrap_or_else(|error| {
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
                let mut settings = entry.defaults().clone();
                settings
                    .apply(field.key(), SettingValue::Text((*name).to_owned()))
                    .unwrap_or_else(|error| {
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
                let mut settings = entry.defaults().clone();
                settings
                    .apply(field.key(), SettingValue::Integer(value))
                    .unwrap_or_else(|error| {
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
                let mut settings = entry.defaults().clone();
                let error = settings
                    .apply(field.key(), SettingValue::Integer(value))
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
        let base = entry.defaults().clone();
        for field in entry.fields() {
            let mut texts = Vec::new();
            for value in probes(field) {
                let mut settings = base.clone();
                settings.apply(field.key(), value).unwrap_or_else(|error| {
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

    assert_eq!(
        settings.canonical(),
        same.canonical(),
        "equal settings produce different text"
    );
    assert_ne!(
        settings.canonical(),
        ImageSettings::default().canonical(),
        "settings that differ in every field produce one text"
    );
}

#[test]
fn a_shader_without_a_stage_fails_to_build_a_processor() {
    let registry = ProcessorRegistry::new();
    let entry = registry.get("shader").unwrap();

    let error = entry.construct(entry.defaults().clone()).unwrap_err();

    assert!(
        matches!(error, SettingsError::MissingField { .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("stage"), "{error}");
}

#[test]
fn the_registry_builds_a_processor_that_works_with_the_settings_it_is_given() {
    let registry = ProcessorRegistry::new();
    let mut settings = ProcessorSettings::Image(ImageSettings::default());
    settings.apply("mips", SettingValue::Bool(true)).unwrap();
    settings
        .apply("compression", SettingValue::Bool(true))
        .unwrap();

    let Processor::Image(processor) = registry.get("image").unwrap().construct(settings).unwrap()
    else {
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
