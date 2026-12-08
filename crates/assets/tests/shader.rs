use assets::{Asset, ShaderAsset, ShaderAssetType};
use speedy::{Readable, Writable};

fn round_trip(asset: ShaderAsset) -> ShaderAsset {
    let payload = asset.write_to_vec().unwrap();
    ShaderAsset::read_from_buffer_copying_data(&payload).unwrap()
}

#[test]
fn round_trip_preserves_stage_and_bytes() {
    let loaded = round_trip(ShaderAsset {
        stage: ShaderAssetType::Fragment,
        bytecode: vec![0x03, 0x02, 0x23],
    });

    assert_eq!(loaded.stage, ShaderAssetType::Fragment);
    assert_eq!(loaded.bytecode, vec![0x03, 0x02, 0x23]);
}

#[test]
fn type_identifier_and_version() {
    assert_eq!(ShaderAsset::EXTENSION, "shader");
    assert_eq!(
        ShaderAsset::TYPE.to_string(),
        "0f4c026f-e30b-420a-a0de-eec1cf64e698"
    );
    assert_eq!(ShaderAsset::VERSION, 1);
}

#[test]
fn every_stage_round_trips() {
    let stages = [
        ShaderAssetType::Vertex,
        ShaderAssetType::Fragment,
        ShaderAssetType::Task,
        ShaderAssetType::Mesh,
        ShaderAssetType::Compute,
        ShaderAssetType::RayGen,
        ShaderAssetType::AnyHit,
        ShaderAssetType::ClosestHit,
        ShaderAssetType::Miss,
        ShaderAssetType::Intersection,
        ShaderAssetType::Callable,
    ];
    assert_eq!(stages.len(), 11);

    for (index, stage) in stages.into_iter().enumerate() {
        let loaded = round_trip(ShaderAsset {
            stage,
            bytecode: vec![index as u8, 0x07],
        });

        assert_eq!(loaded.stage, stage);
        assert_eq!(loaded.bytecode, vec![index as u8, 0x07]);
    }
}
