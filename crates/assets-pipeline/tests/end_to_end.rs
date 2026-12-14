// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::BTreeMap, io::Cursor, path::PathBuf, sync::Arc};

use assets::{AssetId, AudioAsset, ImageAssetPurpose, ShaderAssetType};
use assets_pipeline::{
    AssetImportError, AssetProcessingError,
    content::{
        AudioImporter, ContentImporter, GeometryImporter, ImageImporter, Reads, ShaderImporter,
    },
    dependency::DependencyContext,
    processor::{
        AudioQuality, Bitrate, Channel, ContentProcessor, ImageProcessor, ImageSettings,
        ModelProcessor, ModelSettings, OpusProcessor, OpusSampleRate, OpusSettings, PcmProcessor,
        PcmSampleRate, PcmSettings, ShaderProcessor, ShaderSettings,
    },
};
use backend::{ImageSize, vk};
use image::{DynamicImage, ImageFormat, RgbaImage};
use vfs::{MemorySource, Mount, MountPoint, Vfs, VfsPath};

const SPIRV_MAGIC: [u8; 4] = [0x03, 0x02, 0x23, 0x07];

fn dependencies() -> DependencyContext {
    DependencyContext::new(
        VfsPath::new("/content/source.gltf").unwrap(),
        AssetId::of(&[b"source"]),
    )
}

fn pcm_settings() -> PcmSettings {
    PcmSettings {
        sample_rate: PcmSampleRate::new(48_000).unwrap(),
        channel: Channel::Source,
    }
}

fn opus_settings() -> OpusSettings {
    OpusSettings {
        sample_rate: OpusSampleRate::Hz48000,
        channel: Channel::Source,
        bitrate: Bitrate::Kbit96,
        audio_quality: AudioQuality::Quality6,
    }
}

fn writable_vfs() -> Vfs {
    let source = Arc::new(MemorySource::new());
    let mut builder = Vfs::builder("assets-pipeline-tests", "assets-pipeline").unwrap();
    builder.mount(Mount {
        point: MountPoint::new("/").unwrap(),
        sources: vec![source],
    });
    builder.build()
}

fn save(vfs: &Vfs, path: &str, data: Vec<u8>) -> VfsPath {
    let path = VfsPath::new(path).unwrap();
    vfs.save(&path, &data).unwrap();
    path
}

fn sound_fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .join("data/sound")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut json = json.as_bytes().to_vec();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut bin = bin.to_vec();
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let has_bin = !bin.is_empty();

    let total = 12 + 8 + json.len() + if has_bin { 8 + bin.len() } else { 0 };
    let mut data = Vec::with_capacity(total);
    data.extend_from_slice(b"glTF");
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(&(total as u32).to_le_bytes());
    data.extend_from_slice(&(json.len() as u32).to_le_bytes());
    data.extend_from_slice(b"JSON");
    data.extend_from_slice(&json);
    if has_bin {
        data.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        data.extend_from_slice(b"BIN\0");
        data.extend_from_slice(&bin);
    }
    data
}

fn triangle_positions() -> [[f32; 3]; 3] {
    [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
}

fn tetrahedron_positions() -> [[f32; 3]; 4] {
    [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ]
}

fn floats(positions: &[[f32; 3]]) -> Vec<u8> {
    let mut data = Vec::with_capacity(positions.len() * 12);
    for position in positions {
        for component in position {
            data.extend_from_slice(&component.to_le_bytes());
        }
    }
    data
}

fn indices(indices: &[u32]) -> Vec<u8> {
    let mut data = Vec::with_capacity(indices.len() * 4);
    for index in indices {
        data.extend_from_slice(&index.to_le_bytes());
    }
    data
}

fn model_glb() -> Vec<u8> {
    let visual_positions = floats(&triangle_positions());
    let visual_indices = indices(&[0, 1, 2]);
    let collider_positions = floats(&tetrahedron_positions());
    let collider_indices = indices(&[0, 1, 2, 0, 1, 3, 0, 2, 3, 1, 2, 3]);

    let mut bin = Vec::new();
    let visual_position_offset = bin.len();
    bin.extend_from_slice(&visual_positions);
    let visual_index_offset = bin.len();
    bin.extend_from_slice(&visual_indices);
    let collider_position_offset = bin.len();
    bin.extend_from_slice(&collider_positions);
    let collider_index_offset = bin.len();
    bin.extend_from_slice(&collider_indices);

    let json = format!(
        concat!(
            r#"{{"asset":{{"version":"2.0"}},"#,
            r#""buffers":[{{"byteLength":{length}}}],"#,
            r#""bufferViews":["#,
            r#"{{"buffer":0,"byteOffset":{visual_position_offset},"byteLength":{visual_position_length}}},"#,
            r#"{{"buffer":0,"byteOffset":{visual_index_offset},"byteLength":{visual_index_length}}},"#,
            r#"{{"buffer":0,"byteOffset":{collider_position_offset},"byteLength":{collider_position_length}}},"#,
            r#"{{"buffer":0,"byteOffset":{collider_index_offset},"byteLength":{collider_index_length}}}],"#,
            r#""accessors":["#,
            r#"{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0.0,0.0,0.0],"max":[1.0,1.0,0.0]}},"#,
            r#"{{"bufferView":1,"componentType":5125,"count":3,"type":"SCALAR"}},"#,
            r#"{{"bufferView":2,"componentType":5126,"count":4,"type":"VEC3","min":[0.0,0.0,0.0],"max":[1.0,1.0,1.0]}},"#,
            r#"{{"bufferView":3,"componentType":5125,"count":12,"type":"SCALAR"}}],"#,
            r#""materials":[{{"name":"paint","pbrMetallicRoughness":"#,
            r#"{{"baseColorFactor":[0.2,0.4,0.6,1.0],"metallicFactor":0.5,"roughnessFactor":0.25}}}}],"#,
            r#""meshes":["#,
            r#"{{"name":"triangle","primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":0}}]}},"#,
            r#"{{"name":"box","primitives":[{{"attributes":{{"POSITION":2}},"indices":3}}]}}],"#,
            r#""nodes":[{{"name":"root","mesh":0,"children":[1]}},{{"name":"COL-box","mesh":1}}],"#,
            r#""scenes":[{{"nodes":[0]}}],"scene":0}}"#
        ),
        length = bin.len(),
        visual_position_offset = visual_position_offset,
        visual_position_length = visual_positions.len(),
        visual_index_offset = visual_index_offset,
        visual_index_length = visual_indices.len(),
        collider_position_offset = collider_position_offset,
        collider_position_length = collider_positions.len(),
        collider_index_offset = collider_index_offset,
        collider_index_length = collider_indices.len(),
    );
    glb(&json, &bin)
}

fn missing_buffer_glb() -> Vec<u8> {
    let json = concat!(
        r#"{"asset":{"version":"2.0"},"#,
        r#""buffers":[{"uri":"missing.bin","byteLength":48}],"#,
        r#""nodes":[{"name":"root"}],"scenes":[{"nodes":[0]}],"scene":0}"#
    );
    glb(json, &[])
}

fn rgba_image() -> RgbaImage {
    RgbaImage::from_fn(4, 4, |x, y| {
        image::Rgba([(x * 64) as u8, (y * 64) as u8, 7, 255])
    })
}

fn png(image: DynamicImage) -> Vec<u8> {
    let mut data = Cursor::new(Vec::new());
    image.write_to(&mut data, ImageFormat::Png).unwrap();
    data.into_inner()
}

#[test]
fn a_gltf_file_goes_to_a_model_asset() {
    let vfs = writable_vfs();
    let path = save(&vfs, "/models/triangle.glb", model_glb());

    let content = GeometryImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();
    let asset = ModelProcessor::new(ModelSettings {
        cone_weight: 0.5,
        root: String::from("__ROOT__"),
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    assert_eq!(asset.node_names[0], "__ROOT__");
    assert_eq!(
        asset.nodes.len(),
        3,
        "the root, the scene root, and its child"
    );
    assert_eq!(asset.node_meshes.len(), 1);

    assert_eq!(asset.meshes.len(), 1);
    assert_eq!(asset.details.len(), 1);
    assert_eq!(asset.details[0].threshold.get(), 0);
    assert!(asset.details[0].lod.is_some());
    assert_eq!(asset.meshlets.len(), 1);
    assert_eq!(asset.meshlet_bounds.len(), 1);

    assert_eq!(asset.material_names, ["paint", "triangle_material_default"]);
    assert_eq!(asset.materials[0].base_color, [0.2, 0.4, 0.6, 1.0]);
    assert_eq!(asset.materials[0].metallic, 0.5);
    assert_eq!(asset.materials[0].roughness, 0.25);

    assert_eq!(asset.node_colliders.len(), 1);
    assert_eq!(asset.collision_groups.len(), 1);
    assert_eq!(asset.collision_meshes.len(), 1);
    assert_eq!(asset.collision_vertices.len(), 4);
    assert_eq!(asset.collision_indices.len(), 12);
}

#[test]
fn image_goes_from_a_png_file_to_a_payload() {
    let vfs = writable_vfs();
    let source = rgba_image();
    let texels = source.as_raw().clone();
    let path = save(
        &vfs,
        "/textures/albedo.png",
        png(DynamicImage::ImageRgba8(source)),
    );

    let content = ImageImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();
    let asset = ImageProcessor::new(ImageSettings {
        purpose: ImageAssetPurpose::Texture,
        mips: true,
        compression: false,
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    assert_eq!(asset.format(), vk::Format::R8G8B8A8_SRGB);
    assert_eq!(asset.size(), ImageSize::image2d(4, 4));
    assert_eq!(asset.mip_count(), 3);
    assert_eq!(asset.get(0, 0).unwrap(), texels.as_slice());
    assert_eq!(asset.get(0, 1).unwrap().len(), 2 * 2 * 4);
    assert_eq!(asset.get(0, 2).unwrap().len(), 4);
}

#[test]
fn shader_goes_from_a_slang_file_to_a_payload() {
    let vfs = writable_vfs();
    save(
        &vfs,
        "/shaders/color.slang",
        b"float4 tint() { return float4(1.0, 0.5, 0.25, 1.0); }\n".to_vec(),
    );
    let path = save(
        &vfs,
        "/shaders/main.slang",
        "#include \"color.slang\"\n\n\
         [shader(\"fragment\")]\n\
         float4 main() : SV_Target { return tint(); }\n"
            .as_bytes()
            .to_vec(),
    );

    let content = ShaderImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();
    let asset = ShaderProcessor::new(ShaderSettings {
        stage: ShaderAssetType::Fragment,
        defines: BTreeMap::new(),
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap();

    assert_eq!(asset.bytecode.get(..4), Some(SPIRV_MAGIC.as_slice()));
    assert_eq!(asset.stage, ShaderAssetType::Fragment);
}

#[test]
fn audio_goes_from_a_wav_file_to_a_payload() {
    let vfs = writable_vfs();
    let path = save(
        &vfs,
        "/sound/tone.wav",
        sound_fixture("tone_mono_44100.wav"),
    );

    let content = AudioImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();
    let asset = PcmProcessor::new(pcm_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let AudioAsset::Pcm {
        sample_rate,
        channel_count,
        frames,
    } = asset
    else {
        panic!("the processor wrote the Opus variant");
    };
    assert_eq!(sample_rate, 48000);
    assert_eq!(channel_count, 1);
    assert_eq!(frames.len(), 24000);
}

#[test]
fn audio_goes_from_a_wav_file_to_opus_packets() {
    let vfs = writable_vfs();
    let path = save(
        &vfs,
        "/sound/tone.wav",
        sound_fixture("tone_mono_44100.wav"),
    );

    let content = AudioImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();
    let asset = OpusProcessor::new(opus_settings())
        .process(Arc::new(content), &mut dependencies())
        .unwrap();

    let AudioAsset::Opus {
        channel_count,
        pre_skip,
        frame_count,
        packets,
    } = asset
    else {
        panic!("the processor wrote the PCM variant");
    };
    assert_eq!(channel_count, 1);
    assert_eq!(frame_count, 24000);
    assert!(pre_skip > 0, "the asset carries no pre-skip");
    assert!(!packets.is_empty(), "the asset holds no packets");
}

#[test]
fn a_shader_the_compiler_rejects_fails_processing() {
    let vfs = writable_vfs();
    let path = save(
        &vfs,
        "/shaders/broken.slang",
        "[shader(\"fragment\")]\n\
         float4 main() : SV_Target { return absent; }\n"
            .as_bytes()
            .to_vec(),
    );

    let content = ShaderImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap();
    let error = ShaderProcessor::new(ShaderSettings {
        stage: ShaderAssetType::Fragment,
        defines: BTreeMap::new(),
    })
    .process(Arc::new(content), &mut dependencies())
    .unwrap_err();

    assert!(
        matches!(error, AssetProcessingError::InvalidContent),
        "{error:?}"
    );
}

#[test]
fn a_source_that_names_a_missing_buffer_fails_import() {
    let vfs = writable_vfs();
    let path = save(&vfs, "/models/broken.glb", missing_buffer_glb());

    let error = GeometryImporter::new(&vfs)
        .import(&path, &Reads::new())
        .unwrap_err();

    assert!(matches!(error, AssetImportError::MissingData), "{error:?}");
}

#[test]
fn an_image_with_a_zero_extent_fails_processing() {
    let image = DynamicImage::ImageRgba8(RgbaImage::new(0, 0));

    let error = ImageProcessor::new(ImageSettings {
        purpose: ImageAssetPurpose::Texture,
        mips: false,
        compression: false,
    })
    .process(Arc::new(image.into()), &mut dependencies())
    .unwrap_err();

    assert!(matches!(error, AssetProcessingError::Empty), "{error:?}");
}
