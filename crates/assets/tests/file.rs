//! The asset file: the layout the writer produces and the reader accepts.

use assets::file::{self, AssetFile, DecodeError, OpenError, Part, write_asset_file};
use assets::{Asset, Compression, ImageAsset, RequestIdentity, ShaderAsset, ShaderAssetType};
use speedy::{Readable, Writable};
use uuid::Uuid;

/// Bytes of the boundary that a payload and the table start on.
const ALIGNMENT: usize = 4096;

/// Bytes of the trailer: magic, format version, table offset, table size, entry
/// count.
const TRAILER_LEN: usize = 32;

/// Bytes of one stored table entry: Asset Type Id, type version, payload
/// offset, request identity, and storage.
const ENTRY_LEN: usize = 45;

/// Bytes of an entry before its storage: Asset Type Id, type version, payload
/// offset, request identity.
const ENTRY_HEAD_LEN: usize = 36;

/// Bytes of a compressed entry: the head, the storage tag, and the two sizes.
const ZSTD_ENTRY_LEN: usize = 53;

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

/// The identity of the request that the test names by the text.
fn identity(text: &str) -> RequestIdentity {
    RequestIdentity::of(&[text.as_bytes()])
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

fn entry_identity(bytes: &[u8], index: usize) -> u64 {
    let start = entry_start(bytes, index) + 28;
    u64::from_le_bytes(bytes[start..start + 8].try_into().unwrap())
}

fn set_entry_offset(bytes: &mut [u8], index: usize, offset: u64) {
    let start = entry_start(bytes, index) + 20;
    bytes[start..start + 8].copy_from_slice(&offset.to_le_bytes());
}

fn set_entry_size(bytes: &mut [u8], index: usize, size: u64) {
    let start = entry_start(bytes, index) + 37;
    bytes[start..start + 8].copy_from_slice(&size.to_le_bytes());
}

fn set_entry_version(bytes: &mut [u8], index: usize, version: u32) {
    let start = entry_start(bytes, index) + 16;
    bytes[start..start + 4].copy_from_slice(&version.to_le_bytes());
}

fn set_entry_identity(bytes: &mut [u8], index: usize, identity: u64) {
    let start = entry_start(bytes, index) + 28;
    bytes[start..start + 8].copy_from_slice(&identity.to_le_bytes());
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
    u64::from_le_bytes(bytes[start + 37..start + 45].try_into().unwrap())
}

fn compressed_at(bytes: &[u8], start: usize) -> u64 {
    u64::from_le_bytes(bytes[start + 45..start + 53].try_into().unwrap())
}

fn set_uncompressed(bytes: &mut [u8], start: usize, uncompressed: u64) {
    bytes[start + 37..start + 45].copy_from_slice(&uncompressed.to_le_bytes());
}

fn set_compressed(bytes: &mut [u8], start: usize, compressed: u64) {
    bytes[start + 45..start + 53].copy_from_slice(&compressed.to_le_bytes());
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
    let bytes = write_asset_file(&Part::new(&asset), &[]);

    assert_eq!(&bytes[..payload(&asset).len()], &payload(&asset)[..]);
    assert_eq!(table_offset(&bytes), ALIGNMENT);

    let long = ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![0x11; ALIGNMENT + 1000],
    };
    let bytes = write_asset_file(&Part::new(&long), &[]);

    assert_eq!(table_offset(&bytes), 2 * ALIGNMENT);
}

#[test]
fn the_trailer_ends_the_file_with_the_magic_the_version_the_table_and_the_count() {
    let bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);
    let trailer = trailer(&bytes);

    assert_eq!(&trailer[..8], b"DCASSET\0");
    assert_eq!(u32::from_le_bytes(trailer[8..12].try_into().unwrap()), 3);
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
    let bytes = write_asset_file(&Part::new(&asset), &[]);
    let start = entry_start(&bytes, 0);
    let entry = &bytes[start..start + ENTRY_LEN];

    assert_eq!(&entry[..16], ShaderAsset::TYPE.as_bytes());
    assert_eq!(
        u32::from_le_bytes(entry[16..20].try_into().unwrap()),
        ShaderAsset::VERSION
    );
    assert_eq!(entry_offset(&bytes, 0), 0);
    assert_eq!(
        entry_identity(&bytes, 0),
        0,
        "the main asset is the only entry that carries no request identity"
    );
    assert_eq!(entry[ENTRY_HEAD_LEN], 0, "the stored variant");
    assert_eq!(
        u64::from_le_bytes(entry[37..45].try_into().unwrap()),
        payload(&asset).len() as u64
    );
}

#[test]
fn a_written_main_asset_reads_back() {
    let asset = shader(0x2a);
    let bytes = write_asset_file(&Part::new(&asset), &[]);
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
    let bytes = write_asset_file(
        &Part::new(&main),
        &[(identity("subasset"), Part::new(&subasset))],
    );
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 2);
    assert_eq!(entry_offset(&bytes, 0), 0);
    assert_eq!(entry_offset(&bytes, 1), ALIGNMENT as u64);
    assert_eq!(
        file.decode_identity::<ShaderAsset>(identity("subasset"))
            .unwrap()
            .bytecode,
        subasset.bytecode
    );
}

#[test]
fn the_subassets_ascend_by_identity_and_the_main_asset_stays_first() {
    let main = shader(0x01);
    let first = identity("first");
    let second = identity("second");
    let (low, high) = if first < second {
        (first, second)
    } else {
        (second, first)
    };
    let bytes = write_asset_file(
        &Part::new(&main),
        &[
            (high, Part::new(&shader(0x03))),
            (low, Part::new(&shader(0x02))),
        ],
    );
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(entry_identity(&bytes, 0), 0, "the main asset comes first");
    assert!(
        entry_identity(&bytes, 1) < entry_identity(&bytes, 2),
        "the subassets ascend by identity"
    );
    let loaded: ShaderAsset = file.decode(1).unwrap();
    assert_eq!(
        loaded.bytecode,
        shader(0x02).bytecode,
        "the entry that carries the lower identity comes first"
    );
}

#[test]
fn the_same_requests_written_twice_give_the_same_bytes() {
    let parts = || {
        [
            (identity("first"), Part::new(&shader(0x02))),
            (identity("second"), Part::new(&shader(0x03))),
        ]
    };
    let first = write_asset_file(&Part::new(&shader(0x01)), &parts());
    let second = write_asset_file(&Part::new(&shader(0x01)), &parts());

    assert_eq!(first, second);
}

#[test]
fn the_requests_written_in_another_order_give_the_same_bytes() {
    let first = write_asset_file(
        &Part::new(&shader(0x01)),
        &[
            (identity("first"), Part::new(&shader(0x02))),
            (identity("second"), Part::new(&shader(0x03))),
        ],
    );
    let second = write_asset_file(
        &Part::new(&shader(0x01)),
        &[
            (identity("second"), Part::new(&shader(0x03))),
            (identity("first"), Part::new(&shader(0x02))),
        ],
    );

    assert_eq!(
        first, second,
        "the layout follows the set of requests and not their order"
    );
}

#[test]
#[should_panic(expected = "a file holds one entry per request identity")]
fn write_rejects_two_entries_with_one_identity() {
    let _ = write_asset_file(
        &Part::new(&shader(0x01)),
        &[
            (identity("one"), Part::new(&shader(0x02))),
            (identity("one"), Part::new(&shader(0x03))),
        ],
    );
}

#[test]
fn open_rejects_a_table_that_does_not_ascend_by_identity() {
    let bytes = write_asset_file(
        &Part::new(&shader(0x01)),
        &[(identity("subasset"), Part::new(&shader(0x02)))],
    );

    let mut lowered = bytes.clone();
    set_entry_identity(&mut lowered, 1, 0);
    assert!(
        matches!(
            AssetFile::open(&lowered),
            Err(OpenError::Order { index: 1 })
        ),
        "an entry that does not ascend above the entry before it is a file that lies about its layout"
    );

    let mut equal = bytes.clone();
    let subasset = entry_identity(&bytes, 1);
    set_entry_identity(&mut equal, 0, subasset);
    assert!(matches!(
        AssetFile::open(&equal),
        Err(OpenError::Order { index: 1 })
    ));
}

#[test]
fn open_rejects_a_file_that_ends_before_its_trailer() {
    let bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);

    assert!(matches!(
        AssetFile::open(&bytes[..TRAILER_LEN - 1]),
        Err(OpenError::Truncated)
    ));
    assert!(matches!(AssetFile::open(&[]), Err(OpenError::Truncated)));
}

#[test]
fn open_rejects_another_magic() {
    let mut bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);
    set_trailer(&mut bytes, 0, b"DCASSEX\0");

    assert!(matches!(AssetFile::open(&bytes), Err(OpenError::BadMagic)));
}

#[test]
fn open_rejects_another_format_version() {
    let bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);

    let mut older = bytes.clone();
    set_trailer(&mut older, 8, &2u32.to_le_bytes());
    assert!(
        matches!(
            AssetFile::open(&older),
            Err(OpenError::FormatVersion { found: 2 })
        ),
        "a file of the layout that numbers its entries is not read"
    );

    let mut newer = bytes.clone();
    set_trailer(&mut newer, 8, &4u32.to_le_bytes());
    assert!(matches!(
        AssetFile::open(&newer),
        Err(OpenError::FormatVersion { found: 4 })
    ));
}

#[test]
fn open_rejects_a_trailer_that_does_not_match_the_file_length() {
    let bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);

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
    let bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);

    let mut counted = bytes.clone();
    set_trailer(&mut counted, 28, &2u32.to_le_bytes());
    assert!(matches!(
        AssetFile::open(&counted),
        Err(OpenError::TableSize)
    ));
}

#[test]
fn open_rejects_a_storage_that_the_file_does_not_know() {
    let mut bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);
    let tag = entry_start(&bytes, 0) + ENTRY_HEAD_LEN;
    bytes[tag] = 9;

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::Storage { index: 0, tag: 9 })
    ));
}

#[test]
fn open_rejects_a_payload_that_leaves_the_data_region() {
    let bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);

    let mut sized = bytes.clone();
    set_entry_size(&mut sized, 0, ALIGNMENT as u64 + 1);
    assert!(matches!(
        AssetFile::open(&sized),
        Err(OpenError::PayloadRange { index: 0 })
    ));
}

#[test]
fn open_rejects_two_payloads_that_overlap() {
    let bytes = write_asset_file(
        &Part::new(&shader(0x01)),
        &[(identity("subasset"), Part::new(&shader(0x02)))],
    );

    let mut overlapping = bytes.clone();
    set_entry_offset(&mut overlapping, 1, 0);
    assert!(matches!(
        AssetFile::open(&overlapping),
        Err(OpenError::Overlap { index: 1 })
    ));
}

#[test]
fn decode_rejects_another_asset_type() {
    let bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode::<ImageAsset>(0),
        Err(DecodeError::Type { found }) if found == ShaderAsset::TYPE
    ));
}

#[test]
fn decode_rejects_another_type_version() {
    let mut bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);
    set_entry_version(&mut bytes, 0, ShaderAsset::VERSION + 1);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode::<ShaderAsset>(0),
        Err(DecodeError::TypeVersion { found }) if found == ShaderAsset::VERSION + 1
    ));
}

#[test]
fn decode_rejects_an_index_past_the_table() {
    let bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode::<ShaderAsset>(1),
        Err(DecodeError::Index { index: 1 })
    ));
}

#[test]
fn decode_rejects_an_identity_that_no_entry_answers_to() {
    let bytes = write_asset_file(
        &Part::new(&shader(0x01)),
        &[(identity("subasset"), Part::new(&shader(0x02)))],
    );
    let file = AssetFile::open(&bytes).unwrap();

    let absent = identity("absent");
    let error = file.decode_identity::<ShaderAsset>(absent).unwrap_err();
    assert!(
        matches!(error, DecodeError::Identity { identity } if identity == absent),
        "the error names the identity that the file does not hold, and it is {error}"
    );
}

#[test]
fn decode_rejects_a_payload_that_does_not_decode() {
    let mut bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);
    set_entry_size(&mut bytes, 0, 0);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.decode::<ShaderAsset>(0),
        Err(DecodeError::Payload(_))
    ));
}

#[test]
fn a_compressed_payload_is_one_zstd_frame_that_reads_back() {
    let asset = CompressedRecord {
        bytecode: vec![0x11; 4096],
    };
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write_asset_file(&Part::new(&asset), &[]);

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
    let loaded: CompressedRecord = file.decode(0).unwrap();
    assert_eq!(loaded.bytecode, asset.bytecode);
}

#[test]
fn a_table_holds_entries_of_both_widths() {
    let stored = shader(0x2a);
    let compressed = CompressedRecord {
        bytecode: vec![0x11; 1024],
    };
    let bytes = write_asset_file(
        &Part::new(&stored),
        &[(identity("compressed"), Part::new(&compressed))],
    );
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 2);
    assert_eq!(
        u64::from_le_bytes(trailer(&bytes)[20..28].try_into().unwrap()),
        (ENTRY_LEN + ZSTD_ENTRY_LEN) as u64,
        "a stored entry is 45 bytes and a compressed one is 53"
    );

    let start = table_offset(&bytes) + ENTRY_LEN;
    assert_eq!(bytes[start + ENTRY_HEAD_LEN], 1, "the compressed variant");
    assert_eq!(
        u64::from_le_bytes(bytes[start + 20..start + 28].try_into().unwrap()),
        ALIGNMENT as u64
    );

    let loaded: ShaderAsset = file.decode(0).unwrap();
    assert_eq!(loaded.bytecode, stored.bytecode);
    let loaded: CompressedRecord = file.decode(1).unwrap();
    assert_eq!(loaded.bytecode, compressed.bytecode);
}

#[test]
fn a_compressed_payload_written_twice_gives_the_same_bytes() {
    let record = || CompressedRecord {
        bytecode: noise(64 * 1024),
    };
    let first = write_asset_file(&Part::new(&record()), &[]);
    let second = write_asset_file(&Part::new(&record()), &[]);

    assert_eq!(first, second);
}

#[test]
fn a_payload_that_compression_did_not_shrink_is_still_compressed() {
    let asset = CompressedRecord {
        bytecode: noise(64 * 1024),
    };
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write_asset_file(&Part::new(&asset), &[]);
    let start = zstd_entry_start(&bytes, 0);

    assert_eq!(
        bytes[start + ENTRY_HEAD_LEN],
        1,
        "the tag decides, not the size"
    );
    assert_eq!(uncompressed_at(&bytes, start), uncompressed);
    assert!(compressed_at(&bytes, start) >= uncompressed);

    let file = AssetFile::open(&bytes).unwrap();
    let loaded: CompressedRecord = file.decode(0).unwrap();
    assert_eq!(loaded.bytecode, asset.bytecode);
}

#[test]
fn decode_rejects_a_frame_that_decodes_to_another_size() {
    let asset = CompressedRecord {
        bytecode: vec![0x11; 4096],
    };
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write_asset_file(&Part::new(&asset), &[]);
    let start = zstd_entry_start(&bytes, 0);

    let mut longer = bytes.clone();
    set_uncompressed(&mut longer, start, uncompressed + 1);
    let file = AssetFile::open(&longer).unwrap();
    assert!(matches!(
        file.decode::<CompressedRecord>(0),
        Err(DecodeError::UncompressedSize { recorded, decoded })
            if recorded == uncompressed + 1 && decoded == uncompressed
    ));

    let mut shorter = bytes.clone();
    set_uncompressed(&mut shorter, start, uncompressed - 1);
    let file = AssetFile::open(&shorter).unwrap();
    assert!(matches!(
        file.decode::<CompressedRecord>(0),
        Err(DecodeError::Frame(_))
    ));
}

#[test]
fn decode_rejects_a_payload_that_is_not_a_frame() {
    let mut bytes = write_asset_file(
        &Part::new(&CompressedRecord {
            bytecode: vec![0x11; 4096],
        }),
        &[],
    );
    let start = zstd_entry_start(&bytes, 0);
    let compressed = compressed_at(&bytes, start) as usize;
    bytes[..compressed].fill(0);

    let file = AssetFile::open(&bytes).unwrap();
    assert!(matches!(
        file.decode::<CompressedRecord>(0),
        Err(DecodeError::Frame(_))
    ));
}

#[test]
fn a_stored_payload_and_a_compressed_payload_of_the_same_asset_decode_equal() {
    let bytecode = vec![0x07; 512];
    let bytes = write_asset_file(
        &Part::new(&StoredRecord {
            bytecode: bytecode.clone(),
        }),
        &[(
            identity("compressed"),
            Part::new(&CompressedRecord {
                bytecode: bytecode.clone(),
            }),
        )],
    );
    let file = AssetFile::open(&bytes).unwrap();

    let stored: StoredRecord = file.decode(0).unwrap();
    let compressed: CompressedRecord = file.decode(1).unwrap();

    assert_eq!(stored.bytecode, bytecode);
    assert_eq!(compressed.bytecode, bytecode);
}

#[test]
fn a_stored_payload_of_a_type_that_asks_for_zstd_decodes() {
    let bytecode = vec![0x07; 512];
    let bytes = write_asset_file(
        &Part::new(&LooseRecord {
            bytecode: bytecode.clone(),
        }),
        &[],
    );
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(
        file.decode::<CompressedRecord>(0).unwrap(),
        CompressedRecord { bytecode }
    );
}

#[test]
fn open_rejects_a_compressed_payload_that_leaves_the_data_region() {
    let mut bytes = write_asset_file(
        &Part::new(&CompressedRecord {
            bytecode: vec![0x11; 4096],
        }),
        &[],
    );
    let start = zstd_entry_start(&bytes, 0);
    set_compressed(&mut bytes, start, ALIGNMENT as u64 + 1);

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::PayloadRange { index: 0 })
    ));
}

#[test]
fn open_rejects_a_compressed_payload_that_overlaps_the_payload_before_it() {
    let mut bytes = write_asset_file(
        &Part::new(&shader(0x01)),
        &[(
            identity("compressed"),
            Part::new(&CompressedRecord {
                bytecode: vec![0x11; 1024],
            }),
        )],
    );
    let start = table_offset(&bytes) + ENTRY_LEN;
    set_offset(&mut bytes, start, 0);

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::Overlap { index: 1 })
    ));
}

#[test]
fn open_rejects_a_table_that_holds_bytes_beyond_its_entries() {
    let mut bytes = write_asset_file(&Part::new(&shader(0x2a)), &[]);
    set_trailer(&mut bytes, 28, &0u32.to_le_bytes());

    assert!(matches!(AssetFile::open(&bytes), Err(OpenError::TableSize)));
}

#[test]
fn every_asset_file_has_one_extension() {
    assert_eq!(file::EXTENSION, "asset");
}
