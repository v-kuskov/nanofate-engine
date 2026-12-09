//! The asset file: the layout the writer produces and the reader accepts.

use assets::file::{self, AssetFile, DecodeError, OpenError, Part, write_asset_file};
use assets::{Asset, ImageAsset, ShaderAsset, ShaderAssetType};
use speedy::Writable;

/// Bytes of the boundary that a payload and the table start on.
const ALIGNMENT: usize = 4096;

/// Bytes of the trailer: magic, format version, table offset, table size, entry
/// count.
const TRAILER_LEN: usize = 32;

/// Bytes of one table entry: Asset Type Id, type version, payload offset,
/// storage.
const ENTRY_LEN: usize = 37;

fn shader(byte: u8) -> ShaderAsset {
    ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![byte, 0x03, 0x07, 0x00],
    }
}

fn payload(asset: &ShaderAsset) -> Vec<u8> {
    asset.write_to_vec().unwrap()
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
    assert_eq!(u32::from_le_bytes(trailer[8..12].try_into().unwrap()), 1);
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
    let mut bytes = write_asset_file(&[Part::new(&shader(0x2a))]);
    set_trailer(&mut bytes, 8, &2u32.to_le_bytes());

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::FormatVersion { found: 2 })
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
fn every_asset_file_has_one_extension() {
    assert_eq!(file::EXTENSION, "asset");
}
