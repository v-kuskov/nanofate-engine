use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Once};

use assets::ShaderAssetType;
use assets_pipeline::{
    AssetProcessingError,
    config::{ConfigChain, ConfigChains, ContentConfig},
    content::ShaderContent,
    dependency::DependencyContext,
    processor::{ContentProcessor, ProcessorRegistry, ShaderProcessor, ShaderSettings},
};
use vfs::{Vfs, VfsPath};

const MAGIC: [u8; 4] = [0x03, 0x02, 0x23, 0x07];

const VERSION_1_5: u32 = 0x0001_0500;

static RECORDS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static CAPTURE: Once = Once::new();

fn dependencies() -> DependencyContext {
    DependencyContext::new(
        Arc::new(ConfigChains::new(
            Arc::new(
                Vfs::builder("assets-pipeline-tests", "assets-pipeline")
                    .unwrap()
                    .build(),
            ),
            VfsPath::new("/content").unwrap(),
        )),
        VfsPath::new("/assets").unwrap(),
        ConfigChain::new(
            ContentConfig::parse(VfsPath::new("/content/assets.toml").unwrap(), "version = 1")
                .unwrap(),
        ),
        ProcessorRegistry::new(),
        vec![VfsPath::new("/content/source.gltf").unwrap()],
    )
}

struct Recorder;

impl log::Log for Recorder {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        RECORDS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(record.args().to_string());
    }

    fn flush(&self) {}
}

fn capture_records() {
    CAPTURE.call_once(|| {
        log::set_logger(&Recorder).expect("the logger is installed once per test binary");
        log::set_max_level(log::LevelFilter::Error);
    });
}

fn clear_records() {
    RECORDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

fn records() -> Vec<String> {
    RECORDS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn processor(stage: ShaderAssetType) -> ShaderProcessor {
    ShaderProcessor::new(ShaderSettings::new(stage)).expect("the settings name a stage")
}

const FRAGMENT: &str =
    "[shader(\"fragment\")]\nfloat4 main() : SV_Target { return float4(1.0); }\n";

const COMPUTE: &str = "[numthreads(1,1,1)]\nvoid main() { }\n";

#[test]
fn a_valid_shader_compiles_to_a_spirv_module() {
    let asset = processor(ShaderAssetType::Fragment)
        .process(ShaderContent::new(FRAGMENT), &mut dependencies())
        .unwrap();

    assert_eq!(asset.bytecode.get(..4), Some(MAGIC.as_slice()));
    assert_eq!(
        asset
            .bytecode
            .get(4..8)
            .and_then(|word| <[u8; 4]>::try_from(word).ok())
            .map(u32::from_le_bytes),
        Some(VERSION_1_5)
    );
    assert_eq!(asset.stage, ShaderAssetType::Fragment);
}

#[test]
fn a_compute_shader_compiles_to_a_module_for_its_stage() {
    let asset = processor(ShaderAssetType::Compute)
        .process(ShaderContent::new(COMPUTE), &mut dependencies())
        .unwrap();

    assert_eq!(asset.bytecode.get(..4), Some(MAGIC.as_slice()));
    assert_eq!(asset.stage, ShaderAssetType::Compute);
}

#[test]
fn defines_reach_the_compiler() {
    let text = "#if !defined(FLAG)\n#error FLAG is not defined\n#endif\n\
                [shader(\"fragment\")]\n\
                float4 main() : SV_Target { return float4(1.0); }\n";

    let asset = ShaderProcessor::new(ShaderSettings {
        defines: BTreeMap::from([("FLAG".to_owned(), None)]),
        ..ShaderSettings::new(ShaderAssetType::Fragment)
    })
    .unwrap()
    .process(ShaderContent::new(text), &mut dependencies())
    .unwrap();
    assert_eq!(asset.bytecode.get(..4), Some(MAGIC.as_slice()));

    let error = processor(ShaderAssetType::Fragment)
        .process(ShaderContent::new(text), &mut dependencies())
        .unwrap_err();
    assert!(matches!(error, AssetProcessingError::InvalidContent));
}

#[test]
fn a_define_value_reaches_the_compiler() {
    let text = "#if VALUE != 2\n#error VALUE is not 2\n#endif\n\
                [shader(\"fragment\")]\n\
                float4 main() : SV_Target { return float4(1.0); }\n";

    let asset = ShaderProcessor::new(ShaderSettings {
        defines: BTreeMap::from([("VALUE".to_owned(), Some("2".to_owned()))]),
        ..ShaderSettings::new(ShaderAssetType::Fragment)
    })
    .unwrap()
    .process(ShaderContent::new(text), &mut dependencies())
    .unwrap();

    assert_eq!(asset.bytecode.get(..4), Some(MAGIC.as_slice()));
}

#[test]
fn empty_content_reports_empty() {
    for text in ["", "  \n\t\n "] {
        let error = processor(ShaderAssetType::Fragment)
            .process(ShaderContent::new(text), &mut dependencies())
            .unwrap_err();

        assert!(matches!(error, AssetProcessingError::Empty), "{text:?}");
    }
}

#[test]
fn a_rejected_shader_reports_invalid_content() {
    let error = processor(ShaderAssetType::Fragment)
        .process(
            ShaderContent::new(
                "[shader(\"fragment\")]\nfloat4 main() : SV_Target { return missing; }\n",
            ),
            &mut dependencies(),
        )
        .unwrap_err();

    assert!(matches!(error, AssetProcessingError::InvalidContent));
}

#[test]
fn a_warning_reports_invalid_content() {
    capture_records();
    clear_records();

    let error = processor(ShaderAssetType::Fragment)
        .process(ShaderContent::new(
            "[shader(\"fragment\")]\nfloat4 main() : SV_Target { int x = 1.5; return float4(x); }\n",
        ), &mut dependencies())
        .unwrap_err();

    assert!(matches!(error, AssetProcessingError::InvalidContent));
    let records = records();
    assert!(
        records.iter().any(|record| record.contains("E30081")),
        "the build failed on another diagnostic: {records:?}"
    );
}

#[test]
fn content_with_an_include_reports_invalid_content() {
    let error = processor(ShaderAssetType::Fragment)
        .process(
            ShaderContent::new(
                "#include \"/shaders/other.slang\"\n\
             [shader(\"fragment\")]\n\
             float4 main() : SV_Target { return float4(1.0); }\n",
            ),
            &mut dependencies(),
        )
        .unwrap_err();

    assert!(matches!(error, AssetProcessingError::InvalidContent));
}

#[test]
fn a_diagnostic_names_the_anchored_file_and_line() {
    capture_records();
    clear_records();

    let text = "#line 1 \"/shaders/main.slang\"\n\
                [shader(\"fragment\")]\n\
                #line 1 \"/shaders/bad.slang\"\n\
                float bad() { return absent; }\n\
                #line 3 \"/shaders/main.slang\"\n\
                float4 main() : SV_Target { return bad(); }\n";

    let error = processor(ShaderAssetType::Fragment)
        .process(ShaderContent::new(text), &mut dependencies())
        .unwrap_err();
    assert!(matches!(error, AssetProcessingError::InvalidContent));

    let records = records();
    assert!(
        records
            .iter()
            .any(|record| record.contains("/shaders/bad.slang:1")),
        "no record names the anchored file and line: {records:?}"
    );
}
