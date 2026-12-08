use std::collections::BTreeMap;

use assets::ShaderAssetType;
use assets_pipeline::{
    AssetProcessingError,
    content::ShaderContent,
    processor::{ContentProcessor, ShaderProcessor},
};

const MAGIC: [u8; 4] = [0x03, 0x02, 0x23, 0x07];

const FRAGMENT: &str =
    "[shader(\"fragment\")]\nfloat4 main() : SV_Target { return float4(1.0); }\n";

const COMPUTE: &str = "[numthreads(1,1,1)]\nvoid main() { }\n";

#[test]
fn a_valid_shader_compiles_to_a_spirv_module() {
    let asset = ShaderProcessor::new(ShaderAssetType::Fragment)
        .process(ShaderContent::new(FRAGMENT))
        .unwrap();

    assert_eq!(asset.bytecode.get(..4), Some(MAGIC.as_slice()));
    assert_eq!(asset.stage, ShaderAssetType::Fragment);
}

#[test]
fn a_compute_shader_compiles_to_a_module_for_its_stage() {
    let asset = ShaderProcessor::new(ShaderAssetType::Compute)
        .process(ShaderContent::new(COMPUTE))
        .unwrap();

    assert_eq!(asset.bytecode.get(..4), Some(MAGIC.as_slice()));
    assert_eq!(asset.stage, ShaderAssetType::Compute);
}

#[test]
fn defines_reach_the_compiler() {
    let text = "#if !defined(FLAG)\n#error FLAG is not defined\n#endif\n\
                [shader(\"fragment\")]\n\
                float4 main() : SV_Target { return float4(1.0); }\n";

    let asset = ShaderProcessor::new(ShaderAssetType::Fragment)
        .with_defines(BTreeMap::from([("FLAG".to_owned(), None)]))
        .process(ShaderContent::new(text))
        .unwrap();
    assert_eq!(asset.bytecode.get(..4), Some(MAGIC.as_slice()));

    let error = ShaderProcessor::new(ShaderAssetType::Fragment)
        .process(ShaderContent::new(text))
        .unwrap_err();
    assert!(matches!(error, AssetProcessingError::InvalidContent));
}

#[test]
fn a_define_value_reaches_the_compiler() {
    let text = "#if VALUE != 2\n#error VALUE is not 2\n#endif\n\
                [shader(\"fragment\")]\n\
                float4 main() : SV_Target { return float4(1.0); }\n";

    let asset = ShaderProcessor::new(ShaderAssetType::Fragment)
        .with_defines(BTreeMap::from([("VALUE".to_owned(), Some("2".to_owned()))]))
        .process(ShaderContent::new(text))
        .unwrap();

    assert_eq!(asset.bytecode.get(..4), Some(MAGIC.as_slice()));
}

#[test]
fn a_rejected_shader_reports_invalid_content() {
    let error = ShaderProcessor::new(ShaderAssetType::Fragment)
        .process(ShaderContent::new(
            "[shader(\"fragment\")]\nfloat4 main() : SV_Target { return missing; }\n",
        ))
        .unwrap_err();

    assert!(matches!(error, AssetProcessingError::InvalidContent));
}
