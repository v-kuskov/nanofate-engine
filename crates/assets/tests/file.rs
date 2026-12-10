//! The Bundle: the layout the writer produces and the reader accepts.

use assets::file::{self, AssetFile, DecodeError, OpenError, Part, write_asset_file};
use assets::{Asset, AssetId, Compression, ImageAsset, ShaderAsset, ShaderAssetType};
use speedy::{Readable, Writable};
use uuid::Uuid;

/// Bytes of the boundary that a payload and the table start on.
const ALIGNMENT: usize = 4096;

/// Bytes of the trailer: magic, format version, payload table offset, payload
/// table size, entry count, name table offset, name table size, name count.
const TRAILER_LEN: usize = 52;

/// Bytes of one stored table entry: Asset Type Id, type version, payload
/// offset, Asset Id, and storage.
const ENTRY_LEN: usize = 53;

/// Bytes of an entry before its storage: Asset Type Id, type version, payload
/// offset, Asset Id.
const ENTRY_HEAD_LEN: usize = 44;

/// Bytes of a compressed entry: the head, the storage tag, and the two sizes.
const ZSTD_ENTRY_LEN: usize = 61;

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

/// The Asset Id that the test names by the text.
fn id(text: &str) -> AssetId {
    AssetId::of(&[text.as_bytes()])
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

fn table_size(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(trailer(bytes)[20..28].try_into().unwrap())
}

fn entry_count(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(trailer(bytes)[28..32].try_into().unwrap())
}

fn name_table_offset(bytes: &[u8]) -> usize {
    u64::from_le_bytes(trailer(bytes)[32..40].try_into().unwrap()) as usize
}

fn name_table_size(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(trailer(bytes)[40..48].try_into().unwrap())
}

fn name_count(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(trailer(bytes)[48..52].try_into().unwrap())
}

/// Bytes that the name table row on the offset occupies.
fn name_row_len(bytes: &[u8], offset: usize) -> usize {
    let len = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
    4 + len + 16
}

/// The offset of the name table row at the index.
fn name_row_start(bytes: &[u8], index: usize) -> usize {
    let mut offset = name_table_offset(bytes);
    for _ in 0..index {
        offset += name_row_len(bytes, offset);
    }
    offset
}

/// The name and the Asset Id of the name table row at the index.
fn name_row(bytes: &[u8], index: usize) -> (String, [u8; 16]) {
    let offset = name_row_start(bytes, index);
    let len = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
    let name = String::from_utf8(bytes[offset + 4..offset + 4 + len].to_vec()).unwrap();
    let id = bytes[offset + 4 + len..offset + 4 + len + 16]
        .try_into()
        .unwrap();
    (name, id)
}

/// The offset that the name of the name table row at the index starts on.
fn name_start(bytes: &[u8], index: usize) -> usize {
    name_row_start(bytes, index) + 4
}

fn entry_start(bytes: &[u8], index: usize) -> usize {
    table_offset(bytes) + index * ENTRY_LEN
}

/// Bytes that the payload-table row at `start` occupies.
fn row_len(bytes: &[u8], start: usize) -> usize {
    match bytes[start + ENTRY_HEAD_LEN] {
        0 => ENTRY_LEN,
        _ => ZSTD_ENTRY_LEN,
    }
}

/// The offset of the payload-table row at `index`, whose width follows from
/// the storage that each row before it names.
fn row_start(bytes: &[u8], index: usize) -> usize {
    let mut start = table_offset(bytes);
    for _ in 0..index {
        start += row_len(bytes, start);
    }
    start
}

/// The payload offset that the row at `start` records.
fn row_payload_offset(bytes: &[u8], start: usize) -> u64 {
    u64::from_le_bytes(bytes[start + 20..start + 28].try_into().unwrap())
}

fn entry_offset(bytes: &[u8], index: usize) -> u64 {
    let start = entry_start(bytes, index) + 20;
    u64::from_le_bytes(bytes[start..start + 8].try_into().unwrap())
}

fn entry_id(bytes: &[u8], index: usize) -> [u8; 16] {
    let start = entry_start(bytes, index) + 28;
    bytes[start..start + 16].try_into().unwrap()
}

fn set_entry_offset(bytes: &mut [u8], index: usize, offset: u64) {
    let start = entry_start(bytes, index) + 20;
    bytes[start..start + 8].copy_from_slice(&offset.to_le_bytes());
}

fn set_entry_size(bytes: &mut [u8], index: usize, size: u64) {
    let start = entry_start(bytes, index) + ENTRY_HEAD_LEN + 1;
    bytes[start..start + 8].copy_from_slice(&size.to_le_bytes());
}

fn set_entry_version(bytes: &mut [u8], index: usize, version: u32) {
    let start = entry_start(bytes, index) + 16;
    bytes[start..start + 4].copy_from_slice(&version.to_le_bytes());
}

fn set_entry_id(bytes: &mut [u8], index: usize, id: [u8; 16]) {
    let start = entry_start(bytes, index) + 28;
    bytes[start..start + 16].copy_from_slice(&id);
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
    let start = start + ENTRY_HEAD_LEN + 1;
    u64::from_le_bytes(bytes[start..start + 8].try_into().unwrap())
}

fn compressed_at(bytes: &[u8], start: usize) -> u64 {
    let start = start + ENTRY_HEAD_LEN + 9;
    u64::from_le_bytes(bytes[start..start + 8].try_into().unwrap())
}

fn set_uncompressed(bytes: &mut [u8], start: usize, uncompressed: u64) {
    let start = start + ENTRY_HEAD_LEN + 1;
    bytes[start..start + 8].copy_from_slice(&uncompressed.to_le_bytes());
}

fn set_compressed(bytes: &mut [u8], start: usize, compressed: u64) {
    let start = start + ENTRY_HEAD_LEN + 9;
    bytes[start..start + 8].copy_from_slice(&compressed.to_le_bytes());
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
    let bytes = write_asset_file(&[(id("root"), Part::new(&asset))]);

    assert_eq!(&bytes[..payload(&asset).len()], &payload(&asset)[..]);
    assert_eq!(table_offset(&bytes), ALIGNMENT);

    let long = ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![0x11; ALIGNMENT + 1000],
    };
    let bytes = write_asset_file(&[(id("root"), Part::new(&long))]);

    assert_eq!(table_offset(&bytes), 2 * ALIGNMENT);
}

#[test]
fn the_trailer_ends_the_file_with_the_magic_the_version_the_tables_and_the_counts() {
    let bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);

    assert_eq!(&trailer(&bytes)[..8], b"DCASSET\0");
    assert_eq!(
        u32::from_le_bytes(trailer(&bytes)[8..12].try_into().unwrap()),
        5
    );
    assert_eq!(table_offset(&bytes), ALIGNMENT);
    assert_eq!(table_size(&bytes), ENTRY_LEN as u64);
    assert_eq!(entry_count(&bytes), 1);
    assert_eq!(
        name_table_offset(&bytes),
        ALIGNMENT + ENTRY_LEN,
        "the name table follows the payload table"
    );
    assert_eq!(name_table_size(&bytes), 0);
    assert_eq!(name_count(&bytes), 0);
    assert_eq!(bytes.len(), ALIGNMENT + ENTRY_LEN + TRAILER_LEN);
}

#[test]
fn the_entry_names_the_asset_type_its_version_its_id_and_the_payload_offset() {
    let asset = shader(0x2a);
    let bytes = write_asset_file(&[(id("root"), Part::new(&asset))]);
    let start = entry_start(&bytes, 0);
    let entry = &bytes[start..start + ENTRY_LEN];

    assert_eq!(&entry[..16], ShaderAsset::TYPE.as_bytes());
    assert_eq!(
        u32::from_le_bytes(entry[16..20].try_into().unwrap()),
        ShaderAsset::VERSION
    );
    assert_eq!(entry_offset(&bytes, 0), 0);
    assert_ne!(
        entry_id(&bytes, 0),
        [0u8; 16],
        "the entry carries the id of its own request, and no id is reserved"
    );
    assert_eq!(entry[ENTRY_HEAD_LEN], 0, "the stored variant");
    assert_eq!(
        u64::from_le_bytes(
            entry[ENTRY_HEAD_LEN + 1..ENTRY_HEAD_LEN + 9]
                .try_into()
                .unwrap()
        ),
        payload(&asset).len() as u64
    );
}

#[test]
fn a_written_part_reads_back() {
    let asset = shader(0x2a);
    let bytes = write_asset_file(&[(id("root"), Part::new(&asset))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 1);
    let loaded: ShaderAsset = file.decode_id(id("root")).unwrap();
    assert_eq!(loaded.stage, ShaderAssetType::Compute);
    assert_eq!(loaded.bytecode, asset.bytecode);
}

#[test]
fn every_part_of_the_list_gets_its_own_entry() {
    let root = shader(0x01);
    let member = shader(0x02);
    let bytes = write_asset_file(&[
        (id("root"), Part::new(&root)),
        (id("member"), Part::new(&member)),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 2);
    assert_eq!(entry_offset(&bytes, 0), 0);
    assert_eq!(entry_offset(&bytes, 1), ALIGNMENT as u64);
    assert_eq!(
        file.decode_id::<ShaderAsset>(id("member"))
            .unwrap()
            .bytecode,
        member.bytecode
    );
}

#[test]
fn the_entries_ascend_by_asset_id() {
    let first = id("first");
    let second = id("second");
    let (low, high) = if first < second {
        (first, second)
    } else {
        (second, first)
    };
    let bytes = write_asset_file(&[
        (high, Part::new(&shader(0x03))),
        (low, Part::new(&shader(0x02))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(
        &bytes[..payload(&shader(0x02)).len()],
        &payload(&shader(0x02))[..],
        "the part of the lower asset id starts the file, whatever order it arrived in"
    );
    assert_eq!(entry_offset(&bytes, 0), 0);
    assert_eq!(entry_offset(&bytes, 1), ALIGNMENT as u64);
    assert_eq!(
        file.decode_id::<ShaderAsset>(low).unwrap().bytecode,
        shader(0x02).bytecode
    );
    assert_eq!(
        file.decode_id::<ShaderAsset>(high).unwrap().bytecode,
        shader(0x03).bytecode
    );
}

#[test]
fn the_same_parts_written_twice_give_the_same_bytes() {
    let parts = || {
        vec![
            (id("root"), Part::new(&shader(0x01))),
            (id("first"), Part::new(&shader(0x02))),
            (id("second"), Part::new(&shader(0x03))),
        ]
    };
    let first = write_asset_file(&parts());
    let second = write_asset_file(&parts());

    assert_eq!(first, second);
}

#[test]
fn the_parts_written_in_another_order_give_the_same_bytes() {
    let first = write_asset_file(&[
        (id("root"), Part::new(&shader(0x01))),
        (id("first"), Part::new(&shader(0x02))),
        (id("second"), Part::new(&shader(0x03))),
    ]);
    let second = write_asset_file(&[
        (id("root"), Part::new(&shader(0x01))),
        (id("second"), Part::new(&shader(0x03))),
        (id("first"), Part::new(&shader(0x02))),
    ]);

    assert_eq!(
        first, second,
        "the layout follows the set of parts and not their order"
    );
}

#[test]
#[should_panic(expected = "a file holds one entry per asset id")]
fn write_rejects_two_parts_with_one_asset_id() {
    let _ = write_asset_file(&[
        (id("root"), Part::new(&shader(0x01))),
        (id("one"), Part::new(&shader(0x02))),
        (id("one"), Part::new(&shader(0x03))),
    ]);
}

#[test]
fn open_rejects_a_table_that_does_not_ascend_by_asset_id() {
    let bytes = write_asset_file(&[
        (id("root"), Part::new(&shader(0x01))),
        (id("first"), Part::new(&shader(0x02))),
        (id("second"), Part::new(&shader(0x03))),
    ]);

    let mut lowered = bytes.clone();
    set_entry_id(&mut lowered, 2, entry_id(&bytes, 1));
    assert!(
        matches!(
            AssetFile::open(&lowered),
            Err(OpenError::Order { index: 2 })
        ),
        "an entry that does not ascend above the entry before it is a file that lies about its layout"
    );

    let mut repeated = bytes.clone();
    set_entry_id(&mut repeated, 1, entry_id(&bytes, 0));
    assert!(
        matches!(
            AssetFile::open(&repeated),
            Err(OpenError::Order { index: 1 })
        ),
        "an entry that repeats the id of the entry before it names two payloads with one id"
    );
}

#[test]
fn open_rejects_a_file_that_ends_before_its_trailer() {
    let bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);

    assert!(matches!(
        AssetFile::open(&bytes[..TRAILER_LEN - 1]),
        Err(OpenError::Truncated)
    ));
    assert!(matches!(AssetFile::open(&[]), Err(OpenError::Truncated)));
}

#[test]
fn open_rejects_another_magic() {
    let mut bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);
    set_trailer(&mut bytes, 0, b"DCASSEX\0");

    assert!(matches!(AssetFile::open(&bytes), Err(OpenError::BadMagic)));
}

#[test]
fn open_rejects_another_format_version() {
    let bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);

    let mut older = bytes.clone();
    set_trailer(&mut older, 8, &4u32.to_le_bytes());
    assert!(
        matches!(
            AssetFile::open(&older),
            Err(OpenError::FormatVersion { found: 4 })
        ),
        "a file whose trailer holds no name table is not read as this layout"
    );

    let mut newer = bytes.clone();
    set_trailer(&mut newer, 8, &6u32.to_le_bytes());
    assert!(matches!(
        AssetFile::open(&newer),
        Err(OpenError::FormatVersion { found: 6 })
    ));
}

#[test]
fn open_rejects_a_trailer_that_does_not_match_the_file_length() {
    let bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);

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
    let bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);

    let mut counted = bytes.clone();
    set_trailer(&mut counted, 28, &2u32.to_le_bytes());
    assert!(matches!(
        AssetFile::open(&counted),
        Err(OpenError::TableSize)
    ));
}

#[test]
fn open_rejects_a_storage_that_the_file_does_not_know() {
    let mut bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);
    let tag = entry_start(&bytes, 0) + ENTRY_HEAD_LEN;
    bytes[tag] = 9;

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::Storage { index: 0, tag: 9 })
    ));
}

#[test]
fn open_rejects_a_payload_that_leaves_the_data_region() {
    let bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);

    let mut sized = bytes.clone();
    set_entry_size(&mut sized, 0, ALIGNMENT as u64 + 1);
    assert!(matches!(
        AssetFile::open(&sized),
        Err(OpenError::PayloadRange { index: 0 })
    ));
}

#[test]
fn open_rejects_two_payloads_that_overlap() {
    let bytes = write_asset_file(&[
        (id("root"), Part::new(&shader(0x01))),
        (id("member"), Part::new(&shader(0x02))),
    ]);

    let mut overlapping = bytes.clone();
    set_entry_offset(&mut overlapping, 1, 0);
    assert!(matches!(
        AssetFile::open(&overlapping),
        Err(OpenError::Overlap { index: 1 })
    ));
}

#[test]
fn decode_rejects_another_asset_type() {
    let bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode_id::<ImageAsset>(id("root")),
        Err(DecodeError::Type { found }) if found == ShaderAsset::TYPE
    ));
}

#[test]
fn decode_rejects_another_type_version() {
    let mut bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);
    set_entry_version(&mut bytes, 0, ShaderAsset::VERSION + 1);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode_id::<ShaderAsset>(id("root")),
        Err(DecodeError::TypeVersion { found }) if found == ShaderAsset::VERSION + 1
    ));
}

#[test]
fn decode_rejects_an_index_past_the_table() {
    let bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode::<ShaderAsset>(1),
        Err(DecodeError::Index { index: 1 })
    ));
}

#[test]
fn decode_rejects_an_asset_id_that_no_entry_answers_to() {
    let bytes = write_asset_file(&[
        (id("root"), Part::new(&shader(0x01))),
        (id("member"), Part::new(&shader(0x02))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let absent = id("absent");
    let error = file.decode_id::<ShaderAsset>(absent).unwrap_err();
    assert!(
        matches!(error, DecodeError::Id { id } if id == absent),
        "the error names the asset id that the file does not hold, and it is {error}"
    );
}

#[test]
fn decode_rejects_a_payload_that_does_not_decode() {
    let mut bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);
    set_entry_size(&mut bytes, 0, 0);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode_id::<ShaderAsset>(id("root")),
        Err(DecodeError::Payload(_))
    ));
}

#[test]
fn a_compressed_payload_is_one_zstd_frame_that_reads_back() {
    let asset = CompressedRecord {
        bytecode: vec![0x11; 4096],
    };
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write_asset_file(&[(id("root"), Part::new(&asset))]);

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
    let loaded: CompressedRecord = file.decode_id(id("root")).unwrap();
    assert_eq!(loaded.bytecode, asset.bytecode);
}

#[test]
fn a_table_holds_entries_of_both_widths() {
    let stored = shader(0x2a);
    let compressed = CompressedRecord {
        bytecode: vec![0x11; 1024],
    };
    let bytes = write_asset_file(&[
        (id("root"), Part::new(&stored)),
        (id("compressed"), Part::new(&compressed)),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 2);
    assert_eq!(
        u64::from_le_bytes(trailer(&bytes)[20..28].try_into().unwrap()),
        (ENTRY_LEN + ZSTD_ENTRY_LEN) as u64,
        "a stored entry is 53 bytes and a compressed one is 61"
    );

    let compressed_row = if row_len(&bytes, table_offset(&bytes)) == ENTRY_LEN {
        1
    } else {
        0
    };
    let start = row_start(&bytes, compressed_row);
    assert_eq!(bytes[start + ENTRY_HEAD_LEN], 1, "the compressed variant");
    assert_eq!(
        row_payload_offset(&bytes, start),
        compressed_row as u64 * ALIGNMENT as u64,
        "a payload starts on a boundary of its own"
    );

    let loaded: ShaderAsset = file.decode_id(id("root")).unwrap();
    assert_eq!(loaded.bytecode, stored.bytecode);
    let loaded: CompressedRecord = file.decode_id(id("compressed")).unwrap();
    assert_eq!(loaded.bytecode, compressed.bytecode);
}

#[test]
fn a_compressed_payload_written_twice_gives_the_same_bytes() {
    let record = || CompressedRecord {
        bytecode: noise(64 * 1024),
    };
    let first = write_asset_file(&[(id("root"), Part::new(&record()))]);
    let second = write_asset_file(&[(id("root"), Part::new(&record()))]);

    assert_eq!(first, second);
}

#[test]
fn a_payload_that_compression_did_not_shrink_is_still_compressed() {
    let asset = CompressedRecord {
        bytecode: noise(64 * 1024),
    };
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write_asset_file(&[(id("root"), Part::new(&asset))]);
    let start = zstd_entry_start(&bytes, 0);

    assert_eq!(
        bytes[start + ENTRY_HEAD_LEN],
        1,
        "the tag decides, not the size"
    );
    assert_eq!(uncompressed_at(&bytes, start), uncompressed);
    assert!(compressed_at(&bytes, start) >= uncompressed);

    let file = AssetFile::open(&bytes).unwrap();
    let loaded: CompressedRecord = file.decode_id(id("root")).unwrap();
    assert_eq!(loaded.bytecode, asset.bytecode);
}

#[test]
fn decode_rejects_a_frame_that_decodes_to_another_size() {
    let asset = CompressedRecord {
        bytecode: vec![0x11; 4096],
    };
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write_asset_file(&[(id("root"), Part::new(&asset))]);
    let start = zstd_entry_start(&bytes, 0);

    let mut longer = bytes.clone();
    set_uncompressed(&mut longer, start, uncompressed + 1);
    let file = AssetFile::open(&longer).unwrap();
    assert!(matches!(
        file.decode_id::<CompressedRecord>(id("root")),
        Err(DecodeError::UncompressedSize { recorded, decoded })
            if recorded == uncompressed + 1 && decoded == uncompressed
    ));

    let mut shorter = bytes.clone();
    set_uncompressed(&mut shorter, start, uncompressed - 1);
    let file = AssetFile::open(&shorter).unwrap();
    assert!(matches!(
        file.decode_id::<CompressedRecord>(id("root")),
        Err(DecodeError::Frame(_))
    ));
}

#[test]
fn decode_rejects_a_payload_that_is_not_a_frame() {
    let mut bytes = write_asset_file(&[(
        id("root"),
        Part::new(&CompressedRecord {
            bytecode: vec![0x11; 4096],
        }),
    )]);
    let start = zstd_entry_start(&bytes, 0);
    let compressed = compressed_at(&bytes, start) as usize;
    bytes[..compressed].fill(0);

    let file = AssetFile::open(&bytes).unwrap();
    assert!(matches!(
        file.decode_id::<CompressedRecord>(id("root")),
        Err(DecodeError::Frame(_))
    ));
}

#[test]
fn a_stored_payload_and_a_compressed_payload_of_the_same_asset_decode_equal() {
    let bytecode = vec![0x07; 512];
    let bytes = write_asset_file(&[
        (
            id("root"),
            Part::new(&StoredRecord {
                bytecode: bytecode.clone(),
            }),
        ),
        (
            id("compressed"),
            Part::new(&CompressedRecord {
                bytecode: bytecode.clone(),
            }),
        ),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let stored: StoredRecord = file.decode_id(id("root")).unwrap();
    let compressed: CompressedRecord = file.decode_id(id("compressed")).unwrap();

    assert_eq!(stored.bytecode, bytecode);
    assert_eq!(compressed.bytecode, bytecode);
}

#[test]
fn a_stored_payload_of_a_type_that_asks_for_zstd_decodes() {
    let bytecode = vec![0x07; 512];
    let bytes = write_asset_file(&[(
        id("root"),
        Part::new(&LooseRecord {
            bytecode: bytecode.clone(),
        }),
    )]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(
        file.decode_id::<CompressedRecord>(id("root")).unwrap(),
        CompressedRecord { bytecode }
    );
}

#[test]
fn open_rejects_a_compressed_payload_that_leaves_the_data_region() {
    let mut bytes = write_asset_file(&[(
        id("root"),
        Part::new(&CompressedRecord {
            bytecode: vec![0x11; 4096],
        }),
    )]);
    let start = zstd_entry_start(&bytes, 0);
    set_compressed(&mut bytes, start, ALIGNMENT as u64 + 1);

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::PayloadRange { index: 0 })
    ));
}

#[test]
fn open_rejects_a_payload_that_overlaps_the_payload_before_it() {
    let mut bytes = write_asset_file(&[
        (id("root"), Part::new(&shader(0x01))),
        (
            id("compressed"),
            Part::new(&CompressedRecord {
                bytecode: vec![0x11; 1024],
            }),
        ),
    ]);
    let start = row_start(&bytes, 1);
    set_offset(&mut bytes, start, 0);

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::Overlap { index: 1 })
    ));
}

#[test]
fn open_rejects_a_table_that_holds_bytes_beyond_its_entries() {
    let mut bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);
    set_trailer(&mut bytes, 28, &0u32.to_le_bytes());

    assert!(matches!(AssetFile::open(&bytes), Err(OpenError::TableSize)));
}

#[test]
fn a_bundle_reads_one_entry_back_by_name_and_one_back_by_id() {
    let root = shader(0x01);
    let member = shader(0x02);
    let bytes = write_asset_file(&[
        (id("root"), Part::named("hero", &root)),
        (id("member"), Part::new(&member)),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(
        file.decode_name::<ShaderAsset>("hero").unwrap().bytecode,
        root.bytecode,
        "the name table reaches the payload that its name gives"
    );
    assert_eq!(
        file.decode_id::<ShaderAsset>(id("member"))
            .unwrap()
            .bytecode,
        member.bytecode,
        "an entry that no name reaches stays reachable by its asset id"
    );
    assert!(
        matches!(
            file.decode_name::<ShaderAsset>("absent"),
            Err(DecodeError::Name)
        ),
        "a name that no entry answers to is a name the file does not hold"
    );
}

#[test]
fn the_name_table_holds_the_named_entries_ascending_by_name_and_no_others() {
    let bytes = write_asset_file(&[
        (id("root"), Part::named("zulu", &shader(0x01))),
        (id("alpha"), Part::named("alpha", &shader(0x02))),
        (id("member"), Part::new(&shader(0x03))),
    ]);

    assert_eq!(
        entry_count(&bytes),
        3,
        "every part reaches the payload table"
    );
    assert_eq!(
        name_count(&bytes),
        2,
        "only the named entries reach the name table"
    );
    assert_eq!(name_row(&bytes, 0).0, "alpha");
    assert_eq!(name_row(&bytes, 1).0, "zulu");
    assert_eq!(
        name_table_size(&bytes),
        (name_row_len(&bytes, name_table_offset(&bytes))
            + name_row_len(&bytes, name_row_start(&bytes, 1))) as u64,
        "the name table holds its rows and nothing else"
    );

    let entries: Vec<[u8; 16]> = (0..entry_count(&bytes) as usize)
        .map(|index| entry_id(&bytes, index))
        .collect();
    for index in 0..name_count(&bytes) as usize {
        let (name, id) = name_row(&bytes, index);
        assert!(
            entries.contains(&id),
            "the name {name} reaches an asset id of the payload table"
        );
    }
}

#[test]
fn a_part_takes_the_name_that_reaches_it_after_it_is_packed() {
    let packed = Part::new(&shader(0x01));

    assert_eq!(
        packed.name(),
        None,
        "a part that no name reaches holds no name"
    );

    let named = packed.with_name("hero");
    assert_eq!(named.name(), Some("hero"));

    let bytes = write_asset_file(&[(id("root"), named)]);
    let file = AssetFile::open(&bytes).unwrap();
    assert_eq!(
        file.decode_name::<ShaderAsset>("hero").unwrap().bytecode,
        shader(0x01).bytecode,
        "a name that a part takes after it packs reaches its payload"
    );
}

#[test]
fn a_file_that_names_nothing_holds_an_empty_name_table() {
    let bytes = write_asset_file(&[(id("root"), Part::new(&shader(0x2a)))]);

    assert_eq!(name_count(&bytes), 0);
    assert_eq!(name_table_size(&bytes), 0);
    assert_eq!(
        name_table_offset(&bytes),
        table_offset(&bytes) + table_size(&bytes) as usize,
        "the name table follows the payload table, and it is empty"
    );

    let file = AssetFile::open(&bytes).unwrap();
    assert!(matches!(
        file.decode_name::<ShaderAsset>("hero"),
        Err(DecodeError::Name)
    ));
}

#[test]
fn the_named_parts_written_in_another_order_give_the_same_bytes() {
    let first = write_asset_file(&[
        (id("root"), Part::named("hero", &shader(0x01))),
        (id("first"), Part::named("alpha", &shader(0x02))),
        (id("second"), Part::named("zulu", &shader(0x03))),
    ]);
    let second = write_asset_file(&[
        (id("root"), Part::named("hero", &shader(0x01))),
        (id("second"), Part::named("zulu", &shader(0x03))),
        (id("first"), Part::named("alpha", &shader(0x02))),
    ]);

    assert_eq!(
        first, second,
        "the name table follows the names and not the order that they arrive in"
    );
}

#[test]
#[should_panic(expected = "a file holds one entry per name")]
fn write_rejects_two_entries_with_one_name() {
    let _ = write_asset_file(&[
        (id("root"), Part::named("hero", &shader(0x01))),
        (id("member"), Part::named("hero", &shader(0x02))),
    ]);
}

#[test]
fn open_rejects_a_name_table_that_does_not_ascend_by_name() {
    let bytes = write_asset_file(&[
        (id("root"), Part::named("bravo", &shader(0x01))),
        (id("member"), Part::named("alpha", &shader(0x02))),
    ]);
    assert_eq!(name_row(&bytes, 0).0, "alpha");

    let mut swapped = bytes.clone();
    let first = name_start(&bytes, 0);
    let second = name_start(&bytes, 1);
    for at in 0.."alpha".len() {
        swapped.swap(first + at, second + at);
    }

    assert!(
        matches!(
            AssetFile::open(&swapped),
            Err(OpenError::NameOrder { index: 1 })
        ),
        "a name that does not ascend above the name before it is a file that lies about its name table"
    );
}

#[test]
fn open_rejects_a_name_table_that_names_an_id_the_payload_table_does_not_hold() {
    let bytes = write_asset_file(&[(id("root"), Part::named("hero", &shader(0x01)))]);

    let mut absent = bytes.clone();
    let at = name_start(&bytes, 0) + "hero".len();
    absent[at] ^= 0xff;
    assert_ne!(
        &absent[at..at + 16],
        &entry_id(&bytes, 0)[..],
        "the name reaches an id that the payload table does not hold"
    );

    assert!(
        matches!(
            AssetFile::open(&absent),
            Err(OpenError::NameEntry { index: 0 })
        ),
        "a name that reaches no entry names an asset that the bundle does not hold"
    );
}

#[test]
fn open_rejects_a_name_that_is_not_text() {
    let bytes = write_asset_file(&[(id("root"), Part::named("hero", &shader(0x01)))]);

    let mut broken = bytes.clone();
    broken[name_start(&bytes, 0)] = 0xff;

    assert!(matches!(
        AssetFile::open(&broken),
        Err(OpenError::NameText { index: 0 })
    ));
}

#[test]
fn open_rejects_a_name_table_that_does_not_follow_the_payload_table() {
    let bytes = write_asset_file(&[(id("root"), Part::named("hero", &shader(0x01)))]);

    let mut shifted = bytes.clone();
    set_trailer(
        &mut shifted,
        32,
        &(name_table_offset(&bytes) as u64 + 1).to_le_bytes(),
    );

    assert!(matches!(
        AssetFile::open(&shifted),
        Err(OpenError::Truncated)
    ));
}
#[test]
fn every_asset_file_has_one_extension() {
    assert_eq!(file::EXTENSION, "asset");
}
