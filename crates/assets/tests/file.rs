// SPDX-License-Identifier: GPL-3.0-or-later

//! The Bundle: the layout the writer produces and the reader accepts.

use assets::file::{
    self, ALIGNMENT, AssetFile, BundleLayout, BundledAssetInfo, CookedAssetData, DecodeError,
    FORMAT_VERSION, LayoutError, MAGIC, MAX_NAME_LEN, OpenError, PackError, Storage, TRAILER_LEN,
};
use assets::{Asset, AssetId, AssetRef, Compression, ImageAsset, ShaderAsset, ShaderAssetType};
use speedy::{LittleEndian, Readable, Writable, Writer};
use uuid::Uuid;

/// Bytes of the Asset Id that every row of the payload table records.
const ID_LEN: usize = 16;

/// Offset of the type version inside a row of the payload table, which follows
/// the Asset Type Id.
const VERSION_IN_ROW_AT: usize = 16;

/// Offset of the payload offset inside a row, which follows the type version.
const PAYLOAD_AT: usize = VERSION_IN_ROW_AT + 4;

/// Offset of the Asset Id inside a row, which follows the payload offset.
const ROW_ID_AT: usize = PAYLOAD_AT + 8;

/// Bytes of a row of the payload table before its storage: Asset Type Id, type
/// version, payload offset, and Asset Id.
const ENTRY_HEAD_LEN: usize = ROW_ID_AT + ID_LEN;

/// Bytes of one stored table entry: Asset Type Id, type version, payload
/// offset, Asset Id, and storage.
const ENTRY_LEN: usize = ENTRY_HEAD_LEN + 1 + 8;

/// Bytes of a compressed entry: the head, the storage tag, and the two sizes.
const ZSTD_ENTRY_LEN: usize = ENTRY_HEAD_LEN + 1 + 16;

/// Offset of the format version inside the trailer, which follows the magic.
const VERSION_AT: usize = MAGIC.len();

/// Offset of the payload table offset inside the trailer.
const TABLE_AT: usize = VERSION_AT + 4;

/// Offset of the payload table size inside the trailer.
const TABLE_SIZE_AT: usize = TABLE_AT + 8;

/// Offset of the entry count inside the trailer.
const COUNT_AT: usize = TABLE_SIZE_AT + 8;

/// Offset of the name table offset inside the trailer.
const NAMES_AT: usize = COUNT_AT + 4;

/// Offset of the name table size inside the trailer.
const NAMES_SIZE_AT: usize = NAMES_AT + 8;

/// Offset of the name count inside the trailer.
const NAME_COUNT_AT: usize = NAMES_SIZE_AT + 8;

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

/// A record whose serializer refuses, so no payload holds it.
#[derive(Debug, Readable)]
struct RefusingRecord {
    bytecode: Vec<u8>,
}

impl Writable<LittleEndian> for RefusingRecord {
    fn write_to<T: ?Sized + Writer<LittleEndian>>(&self, _: &mut T) -> Result<(), speedy::Error> {
        Err(speedy::Error::custom("the record does not serialize"))
    }
}

impl Asset for RefusingRecord {
    const TYPE: Uuid = Uuid::from_u128(0x7e11_0012);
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

/// The part that holds `asset`.
fn data<A: Asset>(asset: &A) -> CookedAssetData {
    CookedAssetData::new(asset).expect("a record of the test content serializes")
}

/// The part that holds `asset` under `name`.
fn named_data<A: Asset>(name: &str, asset: &A) -> CookedAssetData {
    CookedAssetData::named(name, asset).expect("a record of the test content serializes")
}

/// Returns the bytes of the Bundle that holds `parts`.
///
/// The parts of a test hold one Asset Id and one name each, so the layout
/// accepts them.
fn write(data: impl IntoIterator<Item = (AssetId, CookedAssetData)>) -> Vec<u8> {
    BundleLayout::new(data)
        .expect("the parts of a test bundle hold one id and one name each")
        .write()
}

fn trailer(bytes: &[u8]) -> &[u8] {
    &bytes[bytes.len() - TRAILER_LEN..]
}

/// The four-byte field of the trailer that starts `at` bytes into it.
fn trailer_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(trailer(bytes)[at..at + 4].try_into().unwrap())
}

/// The eight-byte field of the trailer that starts `at` bytes into it.
fn trailer_u64(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(trailer(bytes)[at..at + 8].try_into().unwrap())
}

fn set_trailer(bytes: &mut [u8], at: usize, value: &[u8]) {
    let at = bytes.len() - TRAILER_LEN + at;
    bytes[at..at + value.len()].copy_from_slice(value);
}

/// The Member that the file holds under `name`.
fn member_of<'a>(file: &AssetFile<'a>, name: &str) -> BundledAssetInfo<'a> {
    file.members()
        .find(|member| member.name() == Some(name))
        .unwrap_or_else(|| panic!("the file holds a member named {name}"))
}

/// The Member that the file holds under the Asset Id `id`.
fn member_id<'a>(file: &AssetFile<'a>, id: AssetId) -> BundledAssetInfo<'a> {
    file.members()
        .find(|member| member.id() == id)
        .unwrap_or_else(|| panic!("the file holds a member with the asset id {id}"))
}

/// The offset that the payload table starts on: the boundary that the last
/// payload ends on.
fn table_start(file: &AssetFile<'_>) -> usize {
    file.members()
        .map(|member| member.offset() as usize + member.storage().stored_size() as usize)
        .max()
        .map_or(0, |end| end.next_multiple_of(ALIGNMENT))
}

/// Bytes that the row of `member` occupies in the payload table.
fn row_len(member: BundledAssetInfo<'_>) -> usize {
    match member.storage() {
        Storage::Stored { .. } => ENTRY_LEN,
        Storage::Zstd { .. } => ZSTD_ENTRY_LEN,
    }
}

/// The offset that the row of the Member with `id` starts on, which follows
/// from the rows of the Members before it.
fn row_start(file: &AssetFile<'_>, id: AssetId) -> usize {
    let mut start = table_start(file);
    for member in file.members() {
        if member.id() == id {
            return start;
        }
        start += row_len(member);
    }
    panic!("the payload table holds the row of the asset id {id}");
}

/// The offset that the storage tag of the row at `start` lies on.
fn tag_at(start: usize) -> usize {
    start + ENTRY_HEAD_LEN
}

/// The Asset Id bytes that the row at `start` records, which end its head.
fn row_id(bytes: &[u8], start: usize) -> [u8; ID_LEN] {
    bytes[start + ROW_ID_AT..start + ENTRY_HEAD_LEN]
        .try_into()
        .unwrap()
}

fn set_row_id(bytes: &mut [u8], start: usize, id: [u8; ID_LEN]) {
    bytes[start + ROW_ID_AT..start + ENTRY_HEAD_LEN].copy_from_slice(&id);
}

fn set_row_version(bytes: &mut [u8], start: usize, version: u32) {
    bytes[start + VERSION_IN_ROW_AT..start + PAYLOAD_AT].copy_from_slice(&version.to_le_bytes());
}

fn set_row_offset(bytes: &mut [u8], start: usize, offset: u64) {
    bytes[start + PAYLOAD_AT..start + ROW_ID_AT].copy_from_slice(&offset.to_le_bytes());
}

/// Writes the size of a row that stores its payload as the writer serialized
/// it.
fn set_row_size(bytes: &mut [u8], start: usize, size: u64) {
    let at = tag_at(start) + 1;
    bytes[at..at + 8].copy_from_slice(&size.to_le_bytes());
}

/// Writes the size that a compressed row records before its storage.
fn set_row_uncompressed(bytes: &mut [u8], start: usize, uncompressed: u64) {
    let at = tag_at(start) + 1;
    bytes[at..at + 8].copy_from_slice(&uncompressed.to_le_bytes());
}

/// Writes the size that a compressed row records in the file.
fn set_row_compressed(bytes: &mut [u8], start: usize, compressed: u64) {
    let at = tag_at(start) + 9;
    bytes[at..at + 8].copy_from_slice(&compressed.to_le_bytes());
}

/// The offset that the name table starts on: the rows of the payload table
/// follow the payloads, and the name table starts on the boundary after them.
fn name_table_start(file: &AssetFile<'_>) -> usize {
    (table_start(file) + file.members().map(row_len).sum::<usize>()).next_multiple_of(ALIGNMENT)
}

/// Rows of the name table, each with the offset that its text starts on and the
/// name that it holds, in the order of the table.
fn name_rows<'a>(file: &AssetFile<'_>, bytes: &'a [u8]) -> Vec<(usize, &'a str)> {
    let mut rows = Vec::new();
    let mut at = name_table_start(file);
    for _ in 0..file
        .members()
        .filter(|member| member.name().is_some())
        .count()
    {
        let len = u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        rows.push((
            at + 4,
            std::str::from_utf8(&bytes[at + 4..at + 4 + len]).unwrap(),
        ));
        at += 4 + len + ID_LEN;
    }
    rows
}

/// The offset that the text of `name` starts on inside the name table.
fn name_text_start(file: &AssetFile<'_>, bytes: &[u8], name: &str) -> usize {
    name_rows(file, bytes)
        .into_iter()
        .find(|(_, held)| *held == name)
        .unwrap_or_else(|| panic!("the name table holds the name {name}"))
        .0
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

#[test]
fn the_payload_starts_at_the_first_byte_and_the_table_on_a_boundary() {
    let asset = shader(0x2a);
    let bytes = write([(id("root"), data(&asset))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(member_id(&file, id("root")).offset(), 0);
    assert_eq!(&bytes[..payload(&asset).len()], &payload(&asset)[..]);
    assert_eq!(table_start(&file), ALIGNMENT);

    let long = ShaderAsset {
        stage: ShaderAssetType::Compute,
        bytecode: vec![0x11; ALIGNMENT + 1000],
    };
    let bytes = write([(id("root"), data(&long))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(table_start(&file), 2 * ALIGNMENT);
}

#[test]
fn the_trailer_ends_the_file_with_the_magic_the_version_the_tables_and_the_counts() {
    let bytes = write([(id("root"), data(&shader(0x2a)))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(&trailer(&bytes)[..MAGIC.len()], &MAGIC);
    assert_eq!(trailer_u32(&bytes, VERSION_AT), FORMAT_VERSION);
    assert_eq!(
        trailer_u64(&bytes, TABLE_AT),
        table_start(&file) as u64,
        "the trailer records the offset that the payload table starts on"
    );
    assert_eq!(table_start(&file), ALIGNMENT);
    assert_eq!(trailer_u64(&bytes, TABLE_SIZE_AT), ENTRY_LEN as u64);
    assert_eq!(trailer_u32(&bytes, COUNT_AT), 1);
    assert_eq!(
        trailer_u64(&bytes, NAMES_AT),
        name_table_start(&file) as u64,
        "the name table follows the payload table"
    );
    assert_eq!(name_table_start(&file), 2 * ALIGNMENT);
    assert_eq!(trailer_u64(&bytes, NAMES_SIZE_AT), 0);
    assert_eq!(trailer_u32(&bytes, NAME_COUNT_AT), 0);
    assert_eq!(bytes.len(), 2 * ALIGNMENT + TRAILER_LEN);
}

#[test]
fn the_entry_names_the_asset_type_its_version_its_id_and_the_payload_offset() {
    let asset = shader(0x2a);
    let bytes = write([(id("root"), data(&asset))]);
    let file = AssetFile::open(&bytes).unwrap();
    let member = member_id(&file, id("root"));
    let entry = &bytes[ALIGNMENT..ALIGNMENT + ENTRY_LEN];

    assert_eq!(&entry[..VERSION_IN_ROW_AT], ShaderAsset::TYPE.as_bytes());
    assert_eq!(
        u32::from_le_bytes(entry[VERSION_IN_ROW_AT..PAYLOAD_AT].try_into().unwrap()),
        ShaderAsset::VERSION
    );
    assert_eq!(
        u64::from_le_bytes(entry[PAYLOAD_AT..ROW_ID_AT].try_into().unwrap()),
        member.offset(),
        "the row records the offset that inspection reports"
    );
    assert_eq!(member.offset(), 0);
    assert_ne!(
        &entry[ROW_ID_AT..ENTRY_HEAD_LEN],
        &[0u8; ID_LEN][..],
        "the entry carries the id of its own request, and no id is reserved"
    );
    assert_eq!(entry[ENTRY_HEAD_LEN], 0, "the stored variant");
    assert_eq!(
        member.storage(),
        Storage::Stored {
            size: payload(&asset).len() as u64
        }
    );
}

#[test]
fn a_written_part_reads_back() {
    let asset = shader(0x2a);
    let bytes = write([(id("root"), data(&asset))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 1);
    let loaded: ShaderAsset = file.load(AssetRef::new::<ShaderAsset>(id("root"))).unwrap();
    assert_eq!(loaded.stage, ShaderAssetType::Compute);
    assert_eq!(loaded.bytecode, asset.bytecode);
}

#[test]
fn every_part_of_the_list_gets_its_own_entry() {
    let root = shader(0x01);
    let member = shader(0x02);
    let bytes = write([(id("root"), data(&root)), (id("member"), data(&member))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 2);
    assert_eq!(
        file.members()
            .map(|member| member.offset())
            .collect::<Vec<u64>>(),
        [0, ALIGNMENT as u64],
        "every part gets a payload of its own"
    );
    assert_eq!(
        file.load::<ShaderAsset>(AssetRef::new::<ShaderAsset>(id("member")))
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
    let bytes = write([(high, data(&shader(0x03))), (low, data(&shader(0x02)))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(
        &bytes[..payload(&shader(0x02)).len()],
        &payload(&shader(0x02))[..],
        "the part of the lower asset id starts the file, whatever order it arrived in"
    );
    assert_eq!(
        file.members()
            .map(|member| member.id())
            .collect::<Vec<AssetId>>(),
        [low, high],
        "the rows ascend by asset id"
    );
    assert_eq!(
        file.members()
            .map(|member| member.offset())
            .collect::<Vec<u64>>(),
        [0, ALIGNMENT as u64]
    );
    assert_eq!(member_id(&file, low).offset(), 0);
    assert_eq!(
        file.load::<ShaderAsset>(AssetRef::new::<ShaderAsset>(low))
            .unwrap()
            .bytecode,
        shader(0x02).bytecode
    );
    assert_eq!(
        file.load::<ShaderAsset>(AssetRef::new::<ShaderAsset>(high))
            .unwrap()
            .bytecode,
        shader(0x03).bytecode
    );
}

#[test]
fn the_same_parts_written_twice_give_the_same_bytes() {
    let data = || {
        vec![
            (id("root"), data(&shader(0x01))),
            (id("first"), data(&shader(0x02))),
            (id("second"), data(&shader(0x03))),
        ]
    };
    let first = write(data());
    let second = write(data());

    assert_eq!(first, second);
}

#[test]
fn the_parts_written_in_another_order_give_the_same_bytes() {
    let first = write([
        (id("root"), data(&shader(0x01))),
        (id("first"), data(&shader(0x02))),
        (id("second"), data(&shader(0x03))),
    ]);
    let second = write([
        (id("root"), data(&shader(0x01))),
        (id("second"), data(&shader(0x03))),
        (id("first"), data(&shader(0x02))),
    ]);

    assert_eq!(
        first, second,
        "the layout follows the set of parts and not their order"
    );
}

#[test]
fn open_rejects_a_table_that_does_not_ascend_by_asset_id() {
    let bytes = write([
        (id("root"), data(&shader(0x01))),
        (id("first"), data(&shader(0x02))),
        (id("second"), data(&shader(0x03))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();
    let mut ordered = [id("root"), id("first"), id("second")];
    ordered.sort();
    let (lowest, middle, highest) = (ordered[0], ordered[1], ordered[2]);

    let mut lowered = bytes.clone();
    set_row_id(
        &mut lowered,
        row_start(&file, highest),
        row_id(&bytes, row_start(&file, middle)),
    );
    assert!(
        matches!(
            AssetFile::open(&lowered),
            Err(OpenError::Order { index: 2 })
        ),
        "an entry that does not ascend above the entry before it is a file that lies about its layout"
    );

    let mut repeated = bytes.clone();
    set_row_id(
        &mut repeated,
        row_start(&file, middle),
        row_id(&bytes, row_start(&file, lowest)),
    );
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
    let bytes = write([(id("root"), data(&shader(0x2a)))]);

    assert!(matches!(
        AssetFile::open(&bytes[..TRAILER_LEN - 1]),
        Err(OpenError::Truncated)
    ));
    assert!(matches!(AssetFile::open(&[]), Err(OpenError::Truncated)));
}

#[test]
fn open_rejects_another_magic() {
    let mut bytes = write([(id("root"), data(&shader(0x2a)))]);
    let at = bytes.len() - TRAILER_LEN;
    bytes[at] ^= 0xff;

    assert!(matches!(AssetFile::open(&bytes), Err(OpenError::BadMagic)));
}

#[test]
fn open_rejects_another_format_version() {
    let bytes = write([(id("root"), data(&shader(0x2a)))]);

    let mut older = bytes.clone();
    set_trailer(&mut older, VERSION_AT, &(FORMAT_VERSION - 1).to_le_bytes());
    assert!(
        matches!(
            AssetFile::open(&older),
            Err(OpenError::FormatVersion { found }) if found == FORMAT_VERSION - 1
        ),
        "a file of another layout is not read as this one"
    );

    let mut newer = bytes.clone();
    set_trailer(&mut newer, VERSION_AT, &(FORMAT_VERSION + 1).to_le_bytes());
    assert!(matches!(
        AssetFile::open(&newer),
        Err(OpenError::FormatVersion { found }) if found == FORMAT_VERSION + 1
    ));
}

#[test]
fn open_rejects_a_trailer_that_does_not_match_the_file_length() {
    let bytes = write([(id("root"), data(&shader(0x2a)))]);
    let file = AssetFile::open(&bytes).unwrap();
    let table_size = file.members().map(row_len).sum::<usize>() as u64;

    let mut longer = bytes.clone();
    set_trailer(
        &mut longer,
        TABLE_SIZE_AT,
        &(table_size + ALIGNMENT as u64).to_le_bytes(),
    );
    assert!(
        matches!(AssetFile::open(&longer), Err(OpenError::Truncated)),
        "a table size that leaves the boundary of the name table does not meet it"
    );

    let mut oversized = bytes.clone();
    set_trailer(
        &mut oversized,
        TABLE_SIZE_AT,
        &(table_size + 1).to_le_bytes(),
    );
    assert!(
        matches!(AssetFile::open(&oversized), Err(OpenError::TableSize)),
        "a table size that overshoots its rows leaves bytes that no entry holds"
    );

    let mut away = bytes.clone();
    set_trailer(&mut away, TABLE_AT, &u64::MAX.to_le_bytes());
    assert!(matches!(AssetFile::open(&away), Err(OpenError::Truncated)));
}

#[test]
fn open_rejects_a_table_that_does_not_hold_the_entry_count() {
    let mut bytes = write([(id("root"), data(&shader(0x2a)))]);
    set_trailer(&mut bytes, COUNT_AT, &2u32.to_le_bytes());

    assert!(matches!(AssetFile::open(&bytes), Err(OpenError::TableSize)));
}

#[test]
fn open_rejects_a_storage_that_the_file_does_not_know() {
    let mut bytes = write([(id("root"), data(&shader(0x2a)))]);
    let tag = {
        let file = AssetFile::open(&bytes).unwrap();
        tag_at(row_start(&file, id("root")))
    };
    bytes[tag] = 9;

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::Storage { index: 0, tag: 9 })
    ));
}

#[test]
fn open_rejects_a_payload_that_leaves_the_data_region() {
    let bytes = write([(id("root"), data(&shader(0x2a)))]);
    let file = AssetFile::open(&bytes).unwrap();

    let mut sized = bytes.clone();
    set_row_size(
        &mut sized,
        row_start(&file, id("root")),
        ALIGNMENT as u64 + 1,
    );
    assert!(matches!(
        AssetFile::open(&sized),
        Err(OpenError::PayloadRange { index: 0 })
    ));
}

#[test]
fn open_rejects_two_payloads_that_overlap() {
    let bytes = write([
        (id("root"), data(&shader(0x01))),
        (id("member"), data(&shader(0x02))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let mut overlapping = bytes.clone();
    let second = file.members().nth(1).expect("the file holds two members");
    set_row_offset(&mut overlapping, row_start(&file, second.id()), 0);
    assert!(matches!(
        AssetFile::open(&overlapping),
        Err(OpenError::Overlap { index: 1 })
    ));
}

#[test]
fn load_rejects_an_entry_that_holds_another_type_than_the_ref() {
    let bytes = write([(id("root"), data(&shader(0x2a)))]);
    let file = AssetFile::open(&bytes).unwrap();

    let error = file
        .load::<ImageAsset>(AssetRef::new::<ImageAsset>(id("root")))
        .expect_err("the entry holds a shader and the ref names an image");
    assert!(
        matches!(
            error,
            DecodeError::RefEntry { reference, entry }
                if reference == ImageAsset::TYPE && entry == ShaderAsset::TYPE
        ),
        "the error names the type of the ref and the type of the entry, and it is {error}"
    );
}

#[test]
fn load_rejects_another_type_version() {
    let mut bytes = write([(id("root"), data(&shader(0x2a)))]);
    let start = row_start(&AssetFile::open(&bytes).unwrap(), id("root"));
    set_row_version(&mut bytes, start, ShaderAsset::VERSION + 1);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.load::<ShaderAsset>(AssetRef::new::<ShaderAsset>(id("root"))),
        Err(DecodeError::TypeVersion { expected, found })
            if expected == ShaderAsset::VERSION && found == ShaderAsset::VERSION + 1
    ));
}

#[test]
fn load_rejects_an_asset_id_that_no_entry_answers_to() {
    let bytes = write([
        (id("root"), data(&shader(0x01))),
        (id("member"), data(&shader(0x02))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let absent = id("absent");
    let error = file
        .load::<ShaderAsset>(AssetRef::new::<ShaderAsset>(absent))
        .unwrap_err();
    assert!(
        matches!(error, DecodeError::Id { id } if id == absent),
        "the error names the asset id that the file does not hold, and it is {error}"
    );
}

#[test]
fn load_rejects_a_payload_that_does_not_decode() {
    let mut bytes = write([(id("root"), data(&shader(0x2a)))]);
    let start = row_start(&AssetFile::open(&bytes).unwrap(), id("root"));
    set_row_size(&mut bytes, start, 0);
    let file = AssetFile::open(&bytes).unwrap();

    assert!(matches!(
        file.load::<ShaderAsset>(AssetRef::new::<ShaderAsset>(id("root"))),
        Err(DecodeError::Payload(_))
    ));
}

#[test]
fn a_compressed_payload_is_one_zstd_frame_that_reads_back() {
    let asset = CompressedRecord {
        bytecode: vec![0x11; 4096],
    };
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write([(id("root"), data(&asset))]);
    let file = AssetFile::open(&bytes).unwrap();
    let member = member_id(&file, id("root"));

    assert_eq!(
        &bytes[..4],
        &[0x28, 0xb5, 0x2f, 0xfd],
        "the payload is one zstd frame"
    );
    let Storage::Zstd {
        uncompressed: recorded,
        compressed,
    } = member.storage()
    else {
        panic!("the member of a type that asks for zstd is stored as one frame")
    };
    assert_eq!(recorded, uncompressed);
    assert!(compressed < uncompressed);

    let loaded: CompressedRecord = file
        .load(AssetRef::new::<CompressedRecord>(id("root")))
        .unwrap();
    assert_eq!(loaded.bytecode, asset.bytecode);
}

#[test]
fn a_table_holds_entries_of_both_widths() {
    let stored = shader(0x2a);
    let compressed = CompressedRecord {
        bytecode: vec![0x11; 1024],
    };
    let bytes = write([
        (id("root"), data(&stored)),
        (id("compressed"), data(&compressed)),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(file.len(), 2);
    assert_eq!(
        trailer_u64(&bytes, TABLE_SIZE_AT),
        (ENTRY_LEN + ZSTD_ENTRY_LEN) as u64,
        "a stored entry is 53 bytes and a compressed one is 61"
    );
    assert_eq!(
        file.members().map(row_len).sum::<usize>() as u64,
        trailer_u64(&bytes, TABLE_SIZE_AT),
        "the rows of the table follow the storage that each member reports"
    );

    let stored_member = member_id(&file, id("root"));
    let compressed_member = member_id(&file, id("compressed"));
    assert!(matches!(stored_member.storage(), Storage::Stored { .. }));
    assert!(matches!(compressed_member.storage(), Storage::Zstd { .. }));
    assert_eq!(
        stored_member.offset().min(compressed_member.offset()),
        0,
        "the first payload starts the file"
    );
    assert_eq!(
        stored_member.offset().max(compressed_member.offset()),
        ALIGNMENT as u64,
        "a payload starts on a boundary of its own"
    );

    let loaded: ShaderAsset = file.load(AssetRef::new::<ShaderAsset>(id("root"))).unwrap();
    assert_eq!(loaded.bytecode, stored.bytecode);
    let loaded: CompressedRecord = file
        .load(AssetRef::new::<CompressedRecord>(id("compressed")))
        .unwrap();
    assert_eq!(loaded.bytecode, compressed.bytecode);
}

#[test]
fn a_compressed_payload_written_twice_gives_the_same_bytes() {
    let record = || CompressedRecord {
        bytecode: noise(64 * 1024),
    };
    let first = write([(id("root"), data(&record()))]);
    let second = write([(id("root"), data(&record()))]);

    assert_eq!(first, second);
}

#[test]
fn a_payload_that_compression_did_not_shrink_is_still_compressed() {
    let asset = CompressedRecord {
        bytecode: noise(64 * 1024),
    };
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write([(id("root"), data(&asset))]);
    let file = AssetFile::open(&bytes).unwrap();

    let Storage::Zstd {
        uncompressed: recorded,
        compressed,
    } = member_id(&file, id("root")).storage()
    else {
        panic!("the tag decides, not the size")
    };
    assert_eq!(recorded, uncompressed);
    assert!(compressed >= uncompressed);

    let loaded: CompressedRecord = file
        .load(AssetRef::new::<CompressedRecord>(id("root")))
        .unwrap();
    assert_eq!(loaded.bytecode, asset.bytecode);
}

#[test]
fn load_rejects_a_frame_that_decodes_to_another_size() {
    let asset = CompressedRecord {
        bytecode: vec![0x11; 4096],
    };
    let uncompressed = asset.write_to_vec().unwrap().len() as u64;
    let bytes = write([(id("root"), data(&asset))]);
    let start = row_start(&AssetFile::open(&bytes).unwrap(), id("root"));

    let mut longer = bytes.clone();
    set_row_uncompressed(&mut longer, start, uncompressed + 1);
    let file = AssetFile::open(&longer).unwrap();
    assert!(matches!(
        file.load::<CompressedRecord>(AssetRef::new::<CompressedRecord>(id("root"))),
        Err(DecodeError::UncompressedSize { recorded, decoded })
            if recorded == uncompressed + 1 && decoded == uncompressed
    ));

    let mut shorter = bytes.clone();
    set_row_uncompressed(&mut shorter, start, uncompressed - 1);
    let file = AssetFile::open(&shorter).unwrap();
    assert!(matches!(
        file.load::<CompressedRecord>(AssetRef::new::<CompressedRecord>(id("root"))),
        Err(DecodeError::Frame(_))
    ));
}

#[test]
fn load_rejects_a_payload_that_is_not_a_frame() {
    let mut bytes = write([(
        id("root"),
        data(&CompressedRecord {
            bytecode: vec![0x11; 4096],
        }),
    )]);
    let compressed = {
        let file = AssetFile::open(&bytes).unwrap();
        member_id(&file, id("root")).storage().stored_size() as usize
    };
    bytes[..compressed].fill(0);

    let file = AssetFile::open(&bytes).unwrap();
    assert!(matches!(
        file.load::<CompressedRecord>(AssetRef::new::<CompressedRecord>(id("root"))),
        Err(DecodeError::Frame(_))
    ));
}

#[test]
fn a_stored_payload_and_a_compressed_payload_of_the_same_asset_decode_equal() {
    let bytecode = vec![0x07; 512];
    let bytes = write([
        (
            id("root"),
            data(&StoredRecord {
                bytecode: bytecode.clone(),
            }),
        ),
        (
            id("compressed"),
            data(&CompressedRecord {
                bytecode: bytecode.clone(),
            }),
        ),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let stored: StoredRecord = file
        .load(AssetRef::new::<StoredRecord>(id("root")))
        .unwrap();
    let compressed: CompressedRecord = file
        .load(AssetRef::new::<CompressedRecord>(id("compressed")))
        .unwrap();

    assert_eq!(stored.bytecode, bytecode);
    assert_eq!(compressed.bytecode, bytecode);
}

#[test]
fn a_stored_payload_of_a_type_that_asks_for_zstd_decodes() {
    let bytecode = vec![0x07; 512];
    let bytes = write([(
        id("root"),
        data(&LooseRecord {
            bytecode: bytecode.clone(),
        }),
    )]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(
        file.load::<CompressedRecord>(AssetRef::new::<CompressedRecord>(id("root")))
            .unwrap(),
        CompressedRecord { bytecode }
    );
}

#[test]
fn a_caller_stores_a_payload_of_a_type_that_asks_for_zstd() {
    let asset = CompressedRecord {
        bytecode: vec![0x11; 4096],
    };
    let typed = write([(id("root"), data(&asset))]);
    let stored = write([(
        id("root"),
        CookedAssetData::stored(&asset).expect("a record of the test content serializes"),
    )]);

    let typed_member = member_id(&AssetFile::open(&typed).unwrap(), id("root"));
    let stored_member = member_id(&AssetFile::open(&stored).unwrap(), id("root"));
    assert_eq!(
        stored_member.id(),
        typed_member.id(),
        "the two requests name one Member"
    );
    assert_eq!(
        stored_member.asset_type(),
        typed_member.asset_type(),
        "the two requests carry one Asset Type Id"
    );
    assert_eq!(
        stored_member.type_version(),
        typed_member.type_version(),
        "the two requests carry one layout version"
    );
    assert_eq!(
        stored_member.name(),
        typed_member.name(),
        "the two requests carry one name"
    );
    assert_eq!(
        stored_member.offset(),
        typed_member.offset(),
        "the two payloads start the file"
    );
    assert!(
        matches!(stored_member.storage(), Storage::Stored { .. }),
        "the caller that asks for a stored payload gets one, whatever its type names"
    );
    assert!(
        matches!(typed_member.storage(), Storage::Zstd { .. }),
        "the caller that asks for the storage of the type gets one frame"
    );

    let payload = asset.write_to_vec().unwrap();
    assert_eq!(
        &stored[..payload.len()],
        payload.as_slice(),
        "a stored payload lies in the file as the serializer wrote it"
    );
    assert_eq!(
        &typed[..4],
        &[0x28, 0xb5, 0x2f, 0xfd],
        "the payload that the type names lies in the file as one zstd frame"
    );
}

#[test]
fn a_payload_that_its_caller_stored_reads_back_as_its_type() {
    let asset = CompressedRecord {
        bytecode: vec![0x07; 512],
    };
    let bytes = write([(
        id("root"),
        CookedAssetData::stored(&asset).expect("a record of the test content serializes"),
    )]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(
        file.load::<CompressedRecord>(AssetRef::new::<CompressedRecord>(id("root")))
            .unwrap(),
        asset
    );
}

#[test]
fn open_rejects_a_compressed_payload_that_leaves_the_data_region() {
    let mut bytes = write([(
        id("root"),
        data(&CompressedRecord {
            bytecode: vec![0x11; 4096],
        }),
    )]);
    let start = row_start(&AssetFile::open(&bytes).unwrap(), id("root"));
    set_row_compressed(&mut bytes, start, ALIGNMENT as u64 + 1);

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::PayloadRange { index: 0 })
    ));
}

#[test]
fn open_rejects_a_payload_that_overlaps_the_payload_before_it() {
    let mut bytes = write([
        (id("root"), data(&shader(0x01))),
        (
            id("compressed"),
            data(&CompressedRecord {
                bytecode: vec![0x11; 1024],
            }),
        ),
    ]);
    let start = {
        let file = AssetFile::open(&bytes).unwrap();
        let second = file.members().nth(1).expect("the file holds two members");
        row_start(&file, second.id())
    };
    set_row_offset(&mut bytes, start, 0);

    assert!(matches!(
        AssetFile::open(&bytes),
        Err(OpenError::Overlap { index: 1 })
    ));
}

#[test]
fn open_rejects_a_table_that_holds_bytes_beyond_its_entries() {
    let mut bytes = write([(id("root"), data(&shader(0x2a)))]);
    set_trailer(&mut bytes, COUNT_AT, &0u32.to_le_bytes());

    assert!(matches!(AssetFile::open(&bytes), Err(OpenError::TableSize)));
}

#[test]
fn a_name_that_the_bundle_holds_gives_back_the_ref_of_its_member() {
    let root = shader(0x01);
    let member = shader(0x02);
    let bytes = write([
        (id("root"), named_data("hero", &root)),
        (id("member"), data(&member)),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let reference = file
        .find("hero")
        .expect("the name table reaches the member that its name gives");
    assert_eq!(reference.id(), id("root"), "the ref names the member");
    assert_eq!(
        reference.asset_type(),
        ShaderAsset::TYPE,
        "the ref carries the type that the payload table records for the member"
    );
    assert_eq!(
        file.load::<ShaderAsset>(reference).unwrap().bytecode,
        root.bytecode,
        "the ref that the name gives back reaches the payload of that name"
    );
    assert_eq!(
        file.load::<ShaderAsset>(AssetRef::new::<ShaderAsset>(id("member")))
            .unwrap()
            .bytecode,
        member.bytecode,
        "an entry that no name reaches stays reachable by its asset id"
    );
    assert!(
        file.find("absent").is_none(),
        "a name that no entry answers to is a name the file does not hold"
    );
}

#[test]
fn a_name_lookup_decodes_no_payload() {
    let bytes = write([(
        id("root"),
        named_data(
            "hero",
            &CompressedRecord {
                bytecode: vec![0x11; 4096],
            },
        ),
    )]);
    let stored = member_id(&AssetFile::open(&bytes).unwrap(), id("root"))
        .storage()
        .stored_size() as usize;
    let mut broken = bytes.clone();
    broken[..stored].fill(0);
    let file = AssetFile::open(&broken).unwrap();

    let reference = file
        .find("hero")
        .expect("the name table locates the member, and no payload decodes");
    assert_eq!(reference.id(), id("root"));
    assert!(
        matches!(
            file.load::<CompressedRecord>(reference),
            Err(DecodeError::Frame(_))
        ),
        "the payload that the name reaches does not decode"
    );
}

#[test]
fn the_name_table_holds_the_named_entries_ascending_by_name_and_no_others() {
    let bytes = write([
        (id("root"), named_data("zulu", &shader(0x01))),
        (id("alpha"), named_data("alpha", &shader(0x02))),
        (id("member"), data(&shader(0x03))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(
        trailer_u32(&bytes, COUNT_AT),
        3,
        "every part reaches the payload table"
    );
    assert_eq!(
        trailer_u32(&bytes, NAME_COUNT_AT),
        2,
        "only the named entries reach the name table"
    );

    let names: Vec<&str> = name_rows(&file, &bytes)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(names, ["alpha", "zulu"], "the name table ascends by name");
    assert_eq!(
        file.members()
            .filter(|member| member.name().is_none())
            .count(),
        1,
        "the member that no name reaches reports no name"
    );
    assert_eq!(member_of(&file, "alpha").id(), id("alpha"));
    assert_eq!(member_of(&file, "zulu").id(), id("root"));
}

#[test]
fn a_part_takes_the_name_that_reaches_it_after_it_is_packed() {
    let packed = data(&shader(0x01));

    assert_eq!(
        packed.name(),
        None,
        "a part that no name reaches holds no name"
    );

    let named = packed.with_name("hero");
    assert_eq!(named.name(), Some("hero"));

    let bytes = write([(id("root"), named)]);
    let file = AssetFile::open(&bytes).unwrap();
    let reference = file
        .find("hero")
        .expect("the name table reaches the member that its name gives");
    assert_eq!(
        file.load::<ShaderAsset>(reference).unwrap().bytecode,
        shader(0x01).bytecode,
        "a name that a part takes after it packs reaches its payload"
    );
}

#[test]
fn a_file_that_names_nothing_holds_an_empty_name_table() {
    let bytes = write([(id("root"), data(&shader(0x2a)))]);
    let file = AssetFile::open(&bytes).unwrap();

    assert_eq!(trailer_u32(&bytes, NAME_COUNT_AT), 0);
    assert_eq!(trailer_u64(&bytes, NAMES_SIZE_AT), 0);
    assert_eq!(
        name_table_start(&file),
        bytes.len() - TRAILER_LEN,
        "the name table follows the payload table, and it is empty"
    );
    assert_eq!(
        trailer_u64(&bytes, NAMES_AT),
        name_table_start(&file) as u64
    );

    assert!(
        file.find("hero").is_none(),
        "a file that names nothing answers no name"
    );
}

#[test]
fn the_named_parts_written_in_another_order_give_the_same_bytes() {
    let first = write([
        (id("root"), named_data("hero", &shader(0x01))),
        (id("first"), named_data("alpha", &shader(0x02))),
        (id("second"), named_data("zulu", &shader(0x03))),
    ]);
    let second = write([
        (id("root"), named_data("hero", &shader(0x01))),
        (id("second"), named_data("zulu", &shader(0x03))),
        (id("first"), named_data("alpha", &shader(0x02))),
    ]);

    assert_eq!(
        first, second,
        "the name table follows the names and not the order that they arrive in"
    );
}

#[test]
fn a_part_that_does_not_serialize_is_an_error() {
    let error = CookedAssetData::new(&RefusingRecord {
        bytecode: vec![0x01],
    })
    .expect_err("the record does not serialize, so no part holds it");

    assert!(
        matches!(&error, PackError::Serialize(_)),
        "a serializer that refuses is a payload that does not pack: {error:?}"
    );
}

#[test]
fn a_layout_refuses_two_parts_of_one_asset_id() {
    let error = BundleLayout::new([
        (id("root"), data(&shader(0x01))),
        (id("root"), data(&shader(0x02))),
    ])
    .expect_err("a bundle holds one entry per asset id");

    assert!(
        matches!(&error, LayoutError::AssetId { id: refused } if *refused == id("root")),
        "{error:?}"
    );
}

#[test]
fn a_layout_refuses_two_members_of_one_name() {
    let error = BundleLayout::new([
        (id("first"), named_data("body", &shader(0x01))),
        (id("second"), named_data("body", &shader(0x02))),
    ])
    .expect_err("a name reaches one entry");

    assert!(
        matches!(&error, LayoutError::Name { name, .. } if name == "body"),
        "{error:?}"
    );
}

#[test]
fn a_layout_refuses_a_root_and_a_member_of_one_name() {
    let error = BundleLayout::new([
        (id("root"), named_data("hero", &shader(0x01))),
        (id("member"), named_data("hero", &shader(0x02))),
    ])
    .expect_err("a name reaches one entry, and a root is a part like any other");

    assert!(
        matches!(&error, LayoutError::Name { name, .. } if name == "hero"),
        "{error:?}"
    );
}

#[test]
fn the_layout_writes_every_part_that_it_accepted() {
    let bytes = BundleLayout::new([
        (id("root"), named_data("hero", &shader(0x01))),
        (id("member"), data(&shader(0x02))),
    ])
    .expect("the parts hold one id and one name each")
    .write();
    let file = AssetFile::open(&bytes).expect("the writer produces a file that opens");

    assert_eq!(
        file.len(),
        2,
        "no part is lost between the layout and the file"
    );
    let mut expected = vec![id("root"), id("member")];
    expected.sort();
    assert_eq!(
        file.members().map(|member| member.id()).collect::<Vec<_>>(),
        expected,
        "the payload table holds every part that the layout accepted, ascending by asset id"
    );
}

#[test]
fn open_rejects_a_name_table_that_does_not_ascend_by_name() {
    let bytes = write([
        (id("root"), named_data("bravo", &shader(0x01))),
        (id("member"), named_data("alpha", &shader(0x02))),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let mut swapped = bytes.clone();
    let first = name_text_start(&file, &bytes, "alpha");
    let second = name_text_start(&file, &bytes, "bravo");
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
    let bytes = write([(id("root"), named_data("hero", &shader(0x01)))]);
    let file = AssetFile::open(&bytes).unwrap();

    let mut absent = bytes.clone();
    let at = name_text_start(&file, &bytes, "hero") + "hero".len();
    absent[at] ^= 0xff;
    assert_ne!(
        &absent[at..at + ID_LEN],
        &row_id(&bytes, row_start(&file, id("root")))[..],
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
    let bytes = write([(id("root"), named_data("hero", &shader(0x01)))]);
    let file = AssetFile::open(&bytes).unwrap();
    let at = name_text_start(&file, &bytes, "hero");

    let mut broken = bytes.clone();
    broken[at] = 0xff;

    assert!(matches!(
        AssetFile::open(&broken),
        Err(OpenError::NameText { index: 0 })
    ));
}

#[test]
fn a_name_of_the_limit_round_trips_through_the_file() {
    let name = "n".repeat(MAX_NAME_LEN);
    let bytes = write([(id("root"), named_data(&name, &shader(0x01)))]);
    let file = AssetFile::open(&bytes).unwrap();

    let reference = file
        .find(&name)
        .expect("the name table reaches the member of a name of the limit");
    assert_eq!(reference.id(), id("root"));
    assert_eq!(member_of(&file, &name).name(), Some(name.as_str()));
}

#[test]
fn a_layout_refuses_a_name_longer_than_the_limit() {
    let name = "n".repeat(MAX_NAME_LEN + 1);
    let error = BundleLayout::new([(id("root"), named_data(&name, &shader(0x01)))])
        .expect_err("a Bundle records a name of at most the limit");

    assert!(
        matches!(&error, LayoutError::NameLength { len, limit } if *len == MAX_NAME_LEN + 1 && *limit == MAX_NAME_LEN),
        "{error:?}"
    );
}

#[test]
fn a_layout_refuses_a_name_that_is_not_ascii() {
    let error = BundleLayout::new([(id("root"), named_data("h\u{e9}ro", &shader(0x01)))])
        .expect_err("a Bundle records only ASCII names");

    assert!(
        matches!(&error, LayoutError::NameText { name } if name == "h\u{e9}ro"),
        "{error:?}"
    );
}

#[test]
fn open_rejects_a_name_table_that_declares_a_name_longer_than_the_limit() {
    let bytes = write([(id("root"), named_data("hero", &shader(0x01)))]);
    let file = AssetFile::open(&bytes).unwrap();

    let mut declared = bytes.clone();
    let at = name_text_start(&file, &bytes, "hero") - 4;
    declared[at..at + 4].copy_from_slice(&(MAX_NAME_LEN as u32 + 1).to_le_bytes());

    assert!(
        matches!(
            AssetFile::open(&declared),
            Err(OpenError::NameLength { index: 0, len }) if len == MAX_NAME_LEN + 1
        ),
        "a file is external data, so the reader refuses a name longer than the limit"
    );
}

#[test]
fn open_rejects_a_name_table_that_holds_a_name_that_is_not_ascii() {
    let bytes = write([(id("root"), named_data("hero", &shader(0x01)))]);
    let file = AssetFile::open(&bytes).unwrap();

    let mut declared = bytes.clone();
    let at = name_text_start(&file, &bytes, "hero");
    declared[at..at + "hero".len()].copy_from_slice("\u{e9}\u{e9}".as_bytes());

    assert!(
        matches!(
            AssetFile::open(&declared),
            Err(OpenError::NameText { index: 0 })
        ),
        "a name of the table is ASCII, so a row that holds a character of two bytes is refused"
    );
}

#[test]
fn open_rejects_a_name_table_that_does_not_follow_the_payload_table() {
    let bytes = write([(id("root"), named_data("hero", &shader(0x01)))]);
    let file = AssetFile::open(&bytes).unwrap();

    let mut shifted = bytes.clone();
    set_trailer(
        &mut shifted,
        NAMES_AT,
        &(name_table_start(&file) as u64 + 1).to_le_bytes(),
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

#[test]
fn the_format_constants_match_the_file_that_the_writer_produces() {
    let bytes = write([
        (id("root"), named_data("hero", &shader(0x01))),
        (
            id("compressed"),
            data(&CompressedRecord {
                bytecode: vec![0x11; 1024],
            }),
        ),
    ]);
    let trailer = &bytes[bytes.len() - TRAILER_LEN..];

    assert_eq!(
        &trailer[..MAGIC.len()],
        &MAGIC,
        "the trailer ends the file and starts with the magic"
    );
    assert_eq!(
        u32::from_le_bytes(trailer[MAGIC.len()..MAGIC.len() + 4].try_into().unwrap()),
        FORMAT_VERSION,
        "the format version follows the magic"
    );

    let file = AssetFile::open(&bytes).unwrap();
    for member in file.members() {
        assert_eq!(
            member.offset() % ALIGNMENT as u64,
            0,
            "every payload starts on a boundary of the alignment"
        );
    }
    assert_eq!(
        table_start(&file) % ALIGNMENT,
        0,
        "the payload table starts on a boundary of the alignment"
    );
    assert_eq!(
        trailer_u64(&bytes, NAMES_AT) % ALIGNMENT as u64,
        0,
        "the name table starts on a boundary of the alignment"
    );
}

#[test]
fn a_bundle_reports_every_member_with_its_type_its_name_and_its_sizes() {
    let stored = shader(0x2a);
    let compressed = CompressedRecord {
        bytecode: vec![0x11; 4096],
    };
    let stored_len = payload(&stored).len() as u64;
    let compressed_len = compressed.write_to_vec().unwrap().len() as u64;
    let bytes = write([
        (id("root"), named_data("hero", &stored)),
        (id("member"), data(&compressed)),
    ]);
    let file = AssetFile::open(&bytes).unwrap();

    let named = member_of(&file, "hero");
    assert_eq!(named.id(), id("root"));
    assert_eq!(named.asset_type(), ShaderAsset::TYPE);
    assert_eq!(named.type_version(), ShaderAsset::VERSION);
    assert_eq!(named.storage(), Storage::Stored { size: stored_len });
    assert_eq!(named.storage().stored_size(), stored_len);
    assert_eq!(named.storage().uncompressed_size(), stored_len);
    assert_eq!(
        &bytes[named.offset() as usize..named.offset() as usize + stored_len as usize],
        &payload(&stored)[..],
        "the offset that the table records reaches the payload of the member"
    );

    let unnamed = file
        .members()
        .find(|member| member.name().is_none())
        .expect("the file holds a member that no name reaches");
    assert_eq!(unnamed.id(), id("member"));
    assert_eq!(unnamed.asset_type(), CompressedRecord::TYPE);
    assert_eq!(unnamed.type_version(), CompressedRecord::VERSION);
    let Storage::Zstd {
        uncompressed,
        compressed,
    } = unnamed.storage()
    else {
        panic!("the member of a type that asks for zstd is stored as one frame")
    };
    assert_eq!(uncompressed, compressed_len);
    assert!(
        compressed < compressed_len,
        "the writer compressed the payload"
    );
    assert_eq!(unnamed.storage().uncompressed_size(), compressed_len);
    assert_eq!(unnamed.storage().stored_size(), compressed);

    assert_eq!(file.len(), 2, "the file reports every member that it holds");
}

#[test]
fn a_bundle_reports_its_members_when_a_payload_does_not_decode() {
    let bytes = write([(
        id("root"),
        named_data(
            "hero",
            &CompressedRecord {
                bytecode: vec![0x11; 4096],
            },
        ),
    )]);
    let file = AssetFile::open(&bytes).unwrap();
    let member = member_of(&file, "hero");
    let start = member.offset() as usize;
    let stored = member.storage().stored_size() as usize;

    let mut broken = bytes.clone();
    broken[start..start + stored].fill(0);

    let file = AssetFile::open(&broken).unwrap();
    let reported = member_of(&file, "hero");
    assert_eq!(reported.id(), member.id());
    assert_eq!(
        reported.storage(),
        member.storage(),
        "inspection reads the two tables and not the payload"
    );
    assert!(
        matches!(
            file.load::<CompressedRecord>(AssetRef::new::<CompressedRecord>(id("root"))),
            Err(DecodeError::Frame(_))
        ),
        "the payload that the table locates does not decode"
    );
}
