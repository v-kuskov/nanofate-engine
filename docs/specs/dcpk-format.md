# DCPK pack format — spec

This spec defines a valid DCPK pack and how a reader reads it: the header, the trailer, the index, the entries, the checksum blocks, and every check the reader makes before it trusts the file. It does not define the writer, the mount table, or the source contract.

## Intent

A pack is the shipped, read-only form of content: one memory-mapped file. It must open fast and it must not be misread. The reader validates every field that it acts on before it serves the first byte. It also checks a checksum for each 64 KiB block that a read touches. A damaged or hand-made pack therefore fails at the read that touches the damage, with a reason. It does not return wrong bytes to the game.

## Non-goals

- It does not define how a pack is produced.
- It does not define which source answers a path, or in what order.
- It does not read part of a file; a read returns a whole entry.
- It does not repair, rewrite, or migrate a pack.
- It does not read packs of a format version other than the current one.
- It does not protect against a file that changes underneath the mapping after open.
- It does not compress beyond one frame per entry.

## Layout

A pack is one data region followed by three fixed records:

```
[0, data_len)                entry payloads, back to back, no padding
[data_len, index_offset)     zero padding to the 4096-byte boundary
[index_offset, +index_size)  index
[.., +header_len)            header
[.., +30)                    trailer, ending the file exactly
```

## Requirements

- **R1** — The header MUST carry the 8-byte magic `DCPACK\0\0`, and the last 30 bytes of the pack MUST be a trailer whose final 8 bytes are `DCPKEND\0`. *Check:* `pack::format::tests::trailer_is_fixed_length_and_ends_with_magic`, `pack::writer::tests::index_is_aligned_and_the_trailer_is_last`
- **R2** — The header and the trailer MUST both declare format version 5. A header format version other than 5 MUST be rejected with an unsupported-version reason; a trailer format version other than 5 MUST be rejected as a bad header. *Check:* `pack::format::tests::validate_rejects_bad_header_fields`, `pack::source::tests::open_rejects_every_broken_field`
- **R3** — A pack MUST carry a content version of at least 1; zero MUST be rejected as a bad header. *Check:* `pack::format::tests::validate_rejects_bad_header_fields`
- **R4** — The index MUST start on a 4096-byte boundary, MUST be followed immediately by the header and then the trailer, and the trailer MUST end the file exactly. *Check:* `pack::format::tests::validate_accepts_a_valid_pack`, `pack::format::tests::validate_rejects_bad_header_fields`, `pack::writer::tests::index_is_aligned_and_the_trailer_is_last`
- **R5** — The header and the trailer MUST agree on header length, index offset and index size. *Check:* `pack::source::tests::open_rejects_every_broken_field`
- **R6** — The index hash MUST be the xxh3-64 hash of the index bytes; a mismatch MUST be rejected with a bad-index-hash reason. *Check:* `pack::source::tests::open_rejects_every_broken_field`
- **R7** — Entry paths MUST be strictly ascending, MUST be valid non-empty relative paths, and no entry path MAY continue below another entry path as a file-and-directory pair. *Check:* `pack::format::tests::validate_rejects_unsorted_or_nested_paths`, `pack::format::tests::decode_index_rejects_an_invalid_path`
- **R8** — An entry MUST be either stored with its length or compressed with its stored and raw lengths, and MUST NOT be able to state two different sizes for a stored entry. Every entry's stored bytes MUST lie inside the data region. *Check:* `pack::format::tests::validate_rejects_bad_entries`
- **R9** — A stored entry MUST have equal stored and raw lengths, and MAY be empty. A compressed entry MUST have a non-zero stored and a non-zero raw length. *Check:* `pack::format::tests::validate_rejects_bad_entries`, `pack::pack_round_trip_reads_exactly`
- **R10** — The index MUST carry one xxh3-64 checksum for each 64 KiB block of the data region. The blocks partition the data region from offset 0 in 64 KiB steps, so the last block covers only the bytes that exist. An empty data region MUST carry no checksum. *Check:* `pack::format::tests::validate_rejects_a_wrong_block_count`, `pack::writer::tests::block_checksums_cover_the_data_region`
- **R11** — A read MUST verify the checksum of every block that covers the entry's stored bytes before it serves a byte, MUST verify nothing for an entry of zero stored bytes, and MUST fail with a corrupt-pack error on a mismatch. *Check:* `pack::corrupt_stored_data_is_rejected_on_read`, `pack::corrupt_zstd_chunk_is_rejected_on_read`, `pack::source::tests::a_corrupt_block_is_rejected_on_read`
- **R12** — A compressed entry read MUST decompress to exactly its raw length, and MUST fail with a corrupt-pack error when it cannot. *Check:* `pack::pack_zstd_entry_reads_back`, `pack::source::tests::read_reports_a_broken_zstd_frame_as_a_corrupt_pack`, `pack::source::tests::a_frame_of_another_length_is_rejected`
- **R13** — Opening a pack MUST reject a malformed field, a truncated file, and a file with trailing bytes, with a corrupt-pack error that names the pack and the reason. *Check:* `pack::source::tests::open_rejects_every_broken_field`, `pack::source::tests::open_rejects_a_file_shorter_than_the_trailer`
- **R14** — A pack MUST present its entries as a directory tree, MUST derive directories from entry paths that continue below them, and MUST report the root of an empty pack as an empty directory. *Check:* `pack::pack_directory_listing_merges_implicit_directories`, `pack::empty_pack_has_a_root_directory`
- **R15** — A pack MUST report an entry's uncompressed length as the file length. *Check:* `pack::package_source_metadata_and_directory_errors`
- **R16** — A stored entry read MUST return the payload bytes without a copy beyond the mapping. *Check:* `pack::source::tests::stored_entries_are_slices_of_the_mapping`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a pack written with one stored entry | inspect the last 30 bytes | they decode as a trailer ending in `DCPKEND\0` |
| AC2 | R2 | trailer format version 99 | open | corrupt-pack error, bad-header |
| AC3 | R3 | header content version 0 | open | corrupt-pack error, bad-header |
| AC4 | R4 | header and trailer index offset 1 | open | corrupt-pack error, index-out-of-bounds |
| AC5 | R4 | one byte appended to a valid pack | open | corrupt-pack error, bad-header |
| AC6 | R5 | trailer index size 0 | open | corrupt-pack error |
| AC7 | R6 | one flipped byte inside the index | open | corrupt-pack error, bad-index-hash |
| AC8 | R7 | entries `b` then `a` | validate | unsorted-paths reason |
| AC9 | R7 | entries `a` and `a/b` | validate | invalid-path reason |
| AC10 | R8 | an entry whose stored length runs past the data region | validate | index-out-of-bounds reason |
| AC11 | R9 | a compressed entry with a zero raw length | validate | bad-header reason |
| AC12 | R10 | a data region of 100000 bytes with one block checksum | validate | bad-header reason |
| AC13 | R11 | a stored entry with one flipped payload byte | read that entry | corrupt-pack error, checksum-mismatch |
| AC14 | R11 | a compressed entry with one flipped stored byte | read that entry | corrupt-pack error, checksum-mismatch |
| AC15 | R12 | a compressed entry whose stored bytes match the block checksums but do not form a zstd frame | read that entry | corrupt-pack error, decode reason |
| AC16 | R13 | a valid pack truncated by one byte | open | corrupt-pack error |
| AC17 | R14 | entries `a.txt`, `sub/b.txt`, `sub/deep/c.txt` | list the root | `a.txt` file, `sub` directory |
| AC18 | R15 | entry `a.txt` whose raw length is 3 | metadata of `a.txt` | file, length 3 |
| AC19 | R2 | header format version 99 | open | corrupt-pack error, unsupported-version 99 |
| AC20 | R16 | a stored entry | read it | the bytes point into the mapping |

## Open decisions

None.

## Verification

- `cargo test -p vfs --lib pack::format::tests` — R1–R10, AC1, AC8–AC12
- `cargo test -p vfs --lib pack::source::tests` — R2, R3, R5, R6, R11–R13, R16, AC2–AC7, AC15, AC16, AC19, AC20- `cargo test -p vfs --lib pack::writer::tests` — R1, R4, R10, AC1
- `cargo test -p vfs --test pack` — R9, R11, R12, R14, R15, AC13, AC14, AC17, AC18
- `cargo clippy --workspace --all-targets -- -D warnings`
