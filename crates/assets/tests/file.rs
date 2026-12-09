//! The asset file: the layout the writer produces and the reader accepts.

use assets::file::{self, AssetFile, DecodeError, OpenError, Part, write_asset_file};
use assets::{Asset, Compression, GeometryAsset, ImageAsset, ShaderAsset, ShaderAssetType};
use speedy::{Readable, Writable};
use uuid::Uuid;

/// Bytes of the boundary that a payload and the table start on.
const ALIGNMENT: usize = 4096;

/// Bytes of the trailer: magic, format version, table offset, table size, entry
/// count.
const TRAILER_LEN: usize = 32;

/// Bytes of one table entry: Asset Type Id, type version, payload offset,
/// storage.
const ENTRY_LEN: usize = 37;

/// Bytes of an entry before its storage: Asset Type Id, type version, payload
/// offset.
const ENTRY_HEAD_LEN: usize = 28;

/// Bytes of a compressed entry: the head, the storage tag, and the two sizes.
const ZSTD_ENTRY_LEN: usize = 45;

/// A record of the test content, stored as it is.
#[derive(Debug, PartialEq, Eq, Readable, Writable)]
struct StoredRecord {
    bytecode: Vec<u8>,
}

impl Asset for StoredRecord {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0010);
    const VERSION: u32 = 1;
}

/// The same record, stored as one zstd frame.
#[derive(Debug, PartialEq, Eq, Readable, Writable)]
struct CompressedRecord {
    bytecode: Vec<u8>,
}

impl Asset for CompressedRecord {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0011);
    const VERSION: u32 = 1;
    const COMPRESSION: Compression = Compression::Zstd { level: 3 };
}

/// The same record and the same type, declared with the other storage, so a
/// file written with it holds a stored payload of a type that asks for zstd.
#[derive(Debug, PartialEq, Eq, Readable, Writable)]
struct LooseRecord {
    bytecode: Vec<u8>,
}

impl Asset for LooseRecord {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0011);
    const VERSION: u32 = 1;
}

fn shader(byte: u8) -> ShaderAsset {
    ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![byte, 0x03, 0x07, 0x00],
    }
}

fn payload(asset: &ShaderAsset) -> Vec<u8> {
    asset.write_to_vec().unwrap()
}

fn geometry(indices: Vec<u8>) -> GeometryAsset {
    GeometryAsset {
        positions: Vec::new(),
        attributes: Vec::new(),
        collision_vertices: Vec::new(),
        collision_indices: Vec::new(),
        indices,
        materials: Vec::new(),
        material_names: Vec::new(),
        meshlet_bounds: Vec::new(),
        meshlets: Vec::new(),
        details: Vec::new(),
        meshes: Vec::new(),
        bounds: Vec::new(),
        collision_groups: Vec::new(),
        collision_meshes: Vec::new(),
        models: Vec::new(),
        model_names: Vec::new(),
    }
}

fn trailer(bytes: &[u8]) -> &[u8] {
    &bytes[bytes.len() - TRAILER_LEN..]
}

fn table_offset(bytes: &[u8]) -> usize {
    u64::from_le_bytes(trailer(bytes)[12..20].try_into().unwrap()) as usize
}

fn entry_start(bytes: &[u8], index: usize) -> usize {
    table_offset(bytes) + index * ENTRY_LEN
}

fn entry_offset(bytes: &[u8], index: usize) -> u64 {
    let start = entry_start(bytes, index) + 20;
    u64::from_le_bytes(bytes[start..start + 8].try_into().unwrap())
}

fn set_entry_offset(bytes: &mut [u8], index: usize, offset: u64) {
    let start = entry_start(bytes, index) + 20;
    bytes[start..start + 8].copy_from_slice(&offset.to_le_bytes());
}

fn set_entry_size(bytes: &mut [u8], index: usize, size: u64) {
    let start = entry_start(bytes, index) + 29;
    bytes[start..start + 8].copy_from_slice(&size.to_le_bytes());
}

fn set_entry_version(bytes: &mut [u8], index: usize, version: u32) {
    let start = entry_start(bytes, index) + 16;
    bytes[start..start + 4].copy_from_slice(&version.to_le_bytes());
}

fn noise(len: usize) -> Vec<u8> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect()
}

fn zstd_entry_start(bytes: &[u8], index: usize) -> usize {
    table_offset(bytes) + index * ZSTD_ENTRY_LEN
}

fn uncompressed_at(bytes: &[u8], start: usize) -> u64 {
    u64::from_le_bytes(bytes[start + 29..start + 37].try_into().unwrap())
}

fn compressed_at(bytes: &[u8], start: usize) -> u64 {
    u64::from_le_bytes(bytes[start + 37..start + 45].try_into().unwrap())
}

fn set_uncompressed(bytes: &mut [u8], start: usize, uncompressed: u64) {
    bytes[start + 29..start + 37].copy_from_slice(&uncompressed.to_le_bytes());
}

fn set_compressed(bytes: &mut [u8], start: usize, compressed: u64) {
    bytes[start + 37..start + 45].copy_from_slice(&compressed.to_le_bytes());
}

fn set_offset(bytes: &mut [u8], start: usize, offset: u64) {
    bytes[start + 20..start + 28].copy_from_slice(&offset.to_le_bytes());
}

fn set_trailer(bytes: &mut [u8], start: usize, value: &[u8]) {
    let start = bytes.len() - TRAILER_LEN + start;
    bytes[start..start + value.len()].copy_from_slice(value);
}

#[test]
fn the_payload_starts_at_the_first_byte_and_the_table_on_a_boundary() {
    let asset = shader(0x2a);
    let bytes = write_asset_file(&[Part::new(&asset)]);

    assert_eq!(&bytes[..payload(&asset).len()], &payload(&asset)[..]);
    assert_eq!(table_offset(&bytes), ALIGNMENT);

    let long = ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![0x11; ALIGNMENT + 1000],
    };
    let bytes = write_asset_file(&[Part::new(&long)]);

    assert_eq!(table_offset(&bytes), 2 * ALIGNMENT);
}

#[test]
fn the_trailer_ends_the_file_with_the_magic_the_version_the_table_and_the_count() {
    let bytes = write_asset_file(&[Part::new(&shader(0x2a))]);
    let trailer = trailer(&bytes);

    assert_eq!(&trailer[..8], b"DCASSET\0");
    assert_eq!(u32::from_le_bytes(trailer[8..12].try_into().unwrap()), 2);
    assert_eq!(
        u64::from_le_bytes(trailer[12..20].try_into().unwrap()),
        ALIGNMENT as u64
    );
    assert_eq!(
        u64::from_le_bytes(trailer[20..28].try_into().unwrap()),
        ENTRY_LEN as u64
    );
    assert_eq!(u32::from_le_bytes(trailer[28..32].try_into().unwrap()), 1);
    assert_eq!(bytes.len(), ALIGNMENT + ENTRY_LEN + TRAILER_LEN);
}

#[test]
fn the_entry_names_the_asset_type_its_version_and_the_payload_offset() {
    let asset = shader(0x2a);
    let bytes = write_asset_file(&[Part::new(&asset)]);
    let start = entry_start(&bytes, 0);
    let entry = &bytes[start..start + ENTRY_LEN];

    assert_eq!(&entry[..16], ShaderAsset::TYPE.as_bytes());
    assert_eq!(
        u32::from_le_bytes(entry[16..20].try_into().unwrap()),
        ShaderAsset::VERSION
    );
    assert_eq!(entry_offset(&bytes, 0), 0);
    assert_eq!(entry[28], 0, "the stored variant");
    assert_eq!(
        u64::from_le_bytes(entry[29..37].try_into().unwrap()),
        payload(&asset).len() as u64
    );
}

#[test]
fn a_written_main_asset_reads_back() {
    let asset = shader(0x2a);
    let bytes = write_asset_file(&[Part::new(&asset)]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 1);
    let loaded: ShaderAsset = file.decode(0).unwrap();
    assert_eq!(loaded.stage, ShaderAssetType::Compute);
    assert_eq!(loaded.bytecode, asset.bytecode);
}

#[test]
fn every_part_of_the_list_gets_its_own_entry() {
    let main = shader(0x01);
    let subasset = shader(0x02);
    let bytes = write_asset_file(&[Part::new(&main), Part::new(&subasset)]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 2);
    assert_eq!(entry_offset(&bytes, 0), 0);
    assert_eq!(entry_offset(&bytes, 1), ALIGNMENT as u64);

    let loaded: ShaderAsset = file.decode(1).unwrap();
    assert_eq!(loaded.bytecode, subasset.bytecode);
}

#[test]
fn a_file_without_a_part_opens_with_no_entry() {
    let bytes = write_asset_file(&[]);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(file.is_empty());
    assert_eq!(file.len(), 0);
    assert!(matches!(
        file.decode::<ShaderAsset>(0),
        Err(DecodeError::Index { index: 0 })
    ));
}

#[test]
fn the_same_parts_written_twice_give_the_same_bytes() {
    let first = write_asset_file(&[Part::new(&shader(0x01)), Part::new(&shader(0x02))]);
    let second = write_asset_file(&[Part::new(&shader(0x01)), Part::new(&shader(0x02))]);

    assert_eq!(first, second);
}

#[test]
fn open_rejects_a_file_that_ends_before_its_trailer() {
    let bytes = write_asset_file(&[Part::new(&shader(0x2a))]);

    assert!(matches!(
        AssetFile::open(&bytes[..TRAILER_LEN - 1]),
        Err(OpenError::Truncated)
    ));
    assert!(matches!(AssetFile::open(&[]), Err(OpenError::Truncated)));
}

#[test]
fn open_rejects_another_magic() {
    let mut bytes = write_asset_file(&[Part::new(&shader(0x2a))]);
    set_trailer(&mut bytes, 0, b"DCASSEX\0");

    assert!(matches!(AssetFile::open(&bytes), Err(OpenError::BadMagic)));
}

#[test]
fn open_rejects_another_format_version() {
    let bytes = write_asset_file(&[Part::new(&shader(0x2a))]);

    let mut older = bytes.clone();
    set_trailer(&mut older, 8, &1u32.to_le_bytes());
    assert!(
        matches!(
            AssetFile::open(&older),
            Err(OpenError::FormatVersion { found: 1 })
        ),
        "a file of the layout before the ref carried its type id is not read"
    );

    let mut newer = bytes.clone();
    set_trailer(&mut newer, 8, &3u32.to_le_bytes());
    assert!(matches!(
        AssetFile::open(&newer),
        Err(OpenError::FormatVersion { found: 3 })
    ));
}

#[test]
fn open_rejects_a_trailer_that_does_not_match_the_file_length() {
    let bytes = write_asset_file(&[Part::new(&shader(0x2a))]);

    let mut longer = bytes.clone();
    set_trailer(&mut longer, 20, &(ENTRY_LEN as u64 + 1).to_le_bytes());
    assert!(matches!(
        AssetFile::open(&longer),
        Err(OpenError::Truncated)
    ));

    let mut away = bytes.clone();
    set_trailer(&mut away, 12, &u64::MAX.to_le_bytes());
    assert!(matches!(AssetFile::open(&away), Err(OpenError::Truncated)));
}

#[test]
fn open_rejects_a_table_that_does_not_hold_the_entry_count() {
    let bytes = write_asset_file(&[Part::new(&shader(0x2a))]);

    let mut counted = bytes.clone();
    set_trailer(&mut counted, 28, &2u32.to_le_bytes());
    assert!(matches!(
        AssetFile::open(&counted),
        Err(OpenError::TableSize)
    ));
}

#[test]
fn open_rejects_a_storage_that_the_file_does_not_know() {
    let mut bytes = write_asset_file(&[Part::new(&shader(0x2a))]);
    let tag = entry_start(&bytes, 0) + 28;
    bytes[tag] = 9;

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::Storage { index: 0, tag: 9 })
    ));
}

#[test]
fn open_rejects_a_payload_that_leaves_the_data_region() {
    let bytes = write_asset_file(&[Part::new(&shader(0x2a))]);

    let mut sized = bytes.clone();
    set_entry_size(&mut sized, 0, ALIGNMENT as u64 + 1);
    assert!(matches!(
        AssetFile::open(&sized),
        Err(OpenError::PayloadRange { index: 0 })
    ));
}

#[test]
fn open_rejects_two_payloads_that_overlap() {
    let bytes = write_asset_file(&[Part::new(&shader(0x01)), Part::new(&shader(0x02))]);

    let mut overlapping = bytes.clone();
    set_entry_offset(&mut overlapping, 1, 0);
    assert!(matches!(
        AssetFile::open(&overlapping),
        Err(OpenError::Overlap { index: 1 })
    ));
}

#[test]
fn decode_rejects_another_asset_type() {
    let bytes = write_asset_file(&[Part::new(&shader(0x2a))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode::<ImageAsset>(0),
        Err(DecodeError::Type { found }) if found == ShaderAsset::TYPE
    ));
}

#[test]
fn decode_rejects_another_type_version() {
    let mut bytes = write_asset_file(&[Part::new(&shader(0x2a))]);
    set_entry_version(&mut bytes, 0, ShaderAsset::VERSION + 1);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode::<ShaderAsset>(0),
        Err(DecodeError::TypeVersion { found }) if found == ShaderAsset::VERSION + 1
    ));
}

#[test]
fn decode_rejects_an_index_past_the_table() {
    let bytes = write_asset_file(&[Part::new(&shader(0x2a))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode::<ShaderAsset>(1),
        Err(DecodeError::Index { index: 1 })
    ));
}

#[test]
fn decode_rejects_a_payload_that_does_not_decode() {
    let mut bytes = write_asset_file(&[Part::new(&shader(0x2a))]);
    set_entry_size(&mut bytes, 0, 0);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode::<ShaderAsset>(0),
        Err(DecodeError::Payload(_))
    ));
}

#[test]
fn a_compressed_payload_is_one_zstd_frame_that_reads_back() {
    let asset = geometry(vec![0x11; 4096]);
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write_asset_file(&[Part::new(&asset)]);

    assert_eq!(
        &bytes[..4],
        &[0x28, 0xb5, 0x2f, 0xfd],
        "the payload is one zstd frame"
    );
    let start = zstd_entry_start(&bytes, 0);
    assert_eq!(bytes[start + ENTRY_HEAD_LEN], 1, "the compressed variant");
    assert_eq!(uncompressed_at(&bytes, start), uncompressed);
    assert!(compressed_at(&bytes, start) < uncompressed);

    let file = AssetFile::open(&bytes).unwrap();
    let loaded: GeometryAsset = file.decode(0).unwrap();
    assert_eq!(loaded.indices, asset.indices);
}

#[test]
fn a_table_holds_entries_of_both_widths() {
    let stored = shader(0x2a);
    let compressed = geometry(vec![0x11; 1024]);
    let bytes = write_asset_file(&[Part::new(&stored), Part::new(&compressed)]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 2);
    assert_eq!(
        u64::from_le_bytes(trailer(&bytes)[20..28].try_into().unwrap()),
        (ENTRY_LEN + ZSTD_ENTRY_LEN) as u64,
        "a stored entry is 37 bytes and a compressed one is 45"
    );

    let start = table_offset(&bytes) + ENTRY_LEN;
    assert_eq!(bytes[start + ENTRY_HEAD_LEN], 1, "the compressed variant");
    assert_eq!(
        u64::from_le_bytes(bytes[start + 20..start + 28].try_into().unwrap()),
        ALIGNMENT as u64
    );

    let loaded: ShaderAsset = file.decode(0).unwrap();
    assert_eq!(loaded.bytecode, stored.bytecode);
    let loaded: GeometryAsset = file.decode(1).unwrap();
    assert_eq!(loaded.indices, compressed.indices);
}

#[test]
fn a_compressed_payload_written_twice_gives_the_same_bytes() {
    let first = write_asset_file(&[Part::new(&geometry(noise(64 * 1024)))]);
    let second = write_asset_file(&[Part::new(&geometry(noise(64 * 1024)))]);

    assert_eq!(first, second);
}

#[test]
fn a_payload_that_compression_did_not_shrink_is_still_compressed() {
    let asset = geometry(noise(64 * 1024));
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write_asset_file(&[Part::new(&asset)]);
    let start = zstd_entry_start(&bytes, 0);

    assert_eq!(
        bytes[start + ENTRY_HEAD_LEN],
        1,
        "the tag decides, not the size"
    );
    assert_eq!(uncompressed_at(&bytes, start), uncompressed);
    assert!(compressed_at(&bytes, start) >= uncompressed);

    let file = AssetFile::open(&bytes).unwrap();
    let loaded: GeometryAsset = file.decode(0).unwrap();
    assert_eq!(loaded.indices, asset.indices);
}

#[test]
fn decode_rejects_a_frame_that_decodes_to_another_size() {
    let asset = geometry(vec![0x11; 4096]);
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write_asset_file(&[Part::new(&asset)]);
    let start = zstd_entry_start(&bytes, 0);

    let mut longer = bytes.clone();
    set_uncompressed(&mut longer, start, uncompressed + 1);
    let file = AssetFile::open(&longer).unwrap();
    assert!(matches!(
        file.decode::<GeometryAsset>(0),
        Err(DecodeError::UncompressedSize { recorded, decoded })
            if recorded == uncompressed + 1 && decoded == uncompressed
    ));

    let mut shorter = bytes.clone();
    set_uncompressed(&mut shorter, start, uncompressed - 1);
    let file = AssetFile::open(&shorter).unwrap();
    assert!(matches!(
        file.decode::<GeometryAsset>(0),
        Err(DecodeError::Frame(_))
    ));
}

#[test]
fn decode_rejects_a_payload_that_is_not_a_frame() {
    let mut bytes = write_asset_file(&[Part::new(&geometry(vec![0x11; 4096]))]);
    let start = zstd_entry_start(&bytes, 0);
    let compressed = compressed_at(&bytes, start) as usize;
    bytes[..compressed].fill(0);

    let file = AssetFile::open(&bytes).unwrap();
    assert!(matches!(
        file.decode::<GeometryAsset>(0),
        Err(DecodeError::Frame(_))
    ));
}

#[test]
fn a_stored_payload_and_a_compressed_payload_of_the_same_asset_decode_equal() {
    let bytecode = vec![0x07; 512];
    let bytes = write_asset_file(&[
        Part::new(&StoredRecord {
            bytecode: bytecode.clone(),
        }),
        Part::new(&CompressedRecord {
            bytecode: bytecode.clone(),
        }),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let stored: StoredRecord = file.decode(0).unwrap();
    let compressed: CompressedRecord = file.decode(1).unwrap();

    assert_eq!(stored.bytecode, bytecode);
    assert_eq!(compressed.bytecode, bytecode);
}

#[test]
fn a_stored_payload_of_a_type_that_asks_for_zstd_decodes() {
    let bytecode = vec![0x07; 512];
    let bytes = write_asset_file(&[Part::new(&LooseRecord {
        bytecode: bytecode.clone(),
    })]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(
        file.decode::<CompressedRecord>(0).unwrap(),
        CompressedRecord { bytecode }
    );
}

#[test]
fn open_rejects_a_compressed_payload_that_leaves_the_data_region() {
    let mut bytes = write_asset_file(&[Part::new(&geometry(vec![0x11; 4096]))]);
    let start = zstd_entry_start(&bytes, 0);
    set_compressed(&mut bytes, start, ALIGNMENT as u64 + 1);

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::PayloadRange { index: 0 })
    ));
}

#[test]
fn open_rejects_a_compressed_payload_that_overlaps_the_payload_before_it() {
    let mut bytes = write_asset_file(&[
        Part::new(&shader(0x01)),
        Part::new(&geometry(vec![0x11; 1024])),
    ]);
    let start = table_offset(&bytes) + ENTRY_LEN;
    set_offset(&mut bytes, start, 0);

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::Overlap { index: 1 })
    ));
}

#[test]
fn open_rejects_a_table_that_holds_bytes_beyond_its_entries() {
    let mut bytes = write_asset_file(&[Part::new(&shader(0x2a))]);
    set_trailer(&mut bytes, 28, &0u32.to_le_bytes());

    assert!(matches!(AssetFile::open(&bytes), Err(OpenError::TableSize)));
}

#[test]
fn every_asset_file_has_one_extension() {
    assert_eq!(file::EXTENSION, "asset");
}
