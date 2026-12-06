# DCPK pack format — spec

This spec defines a valid DCPK pack and how a reader reads it: the header, the trailer, the index, the entries, the chunks, and every check the reader makes before it trusts the file. It does not define the writer, the mount table, or the source contract.

## Intent

A pack is the shipped, read-only form of content: one memory-mapped file. It must open fast and it must not be misread. The reader validates every field that it acts on before it serves the first byte. A damaged or hand-made pack therefore fails at open with a reason. It does not return wrong bytes to the game.

## Non-goals

- It does not define how a pack is produced.
- It does not define which source answers a path, or in what order.
- It does not compress or decompress beyond what one chunk needs.
- It does not verify the whole pack at open; entry content is verified only by a full verification.
- It does not repair, rewrite, or migrate a pack.
- It does not read packs of a format version other than the current one.
- It does not protect against a file that changes underneath the mapping after open.

## Requirements

- **R1** — The header MUST carry the 8-byte magic `DCPACK\0\0`, and the last 30 bytes of the pack MUST be a trailer whose final 8 bytes are `DCPKEND\0`. *Check:* `pack::format::tests::trailer_is_fixed_length_and_ends_with_magic`, `pack::writer::tests::index_is_aligned_and_the_trailer_is_last`
- **R2** — The header and the trailer MUST both declare format version 4. A header format version other than 4 MUST be rejected with an unsupported-version reason; a trailer format version other than 4 MUST be rejected as a bad header. *Check:* `pack::format::tests::validate_rejects_bad_header_fields`, `pack::source::tests::open_rejects_every_broken_field`
- **R3** — A pack MUST carry a content version of at least 1; zero MUST be rejected as a bad header. *Check:* `pack::format::tests::validate_rejects_bad_header_fields`
- **R4** — The index MUST start on a 4096-byte boundary, MUST be followed immediately by the header and then the trailer, and the trailer MUST end the file exactly. *Check:* `pack::format::tests::validate_accepts_a_valid_pack`, `pack::format::tests::validate_rejects_bad_header_fields`, `pack::writer::tests::index_is_aligned_and_the_trailer_is_last`
- **R5** — The header and the trailer MUST agree on header length, index offset and index size. *Check:* `pack::source::tests::open_rejects_every_broken_field`
- **R6** — The index hash MUST be the xxh3-64 hash of the index bytes; a mismatch MUST be rejected with a bad-index-hash reason. *Check:* `pack::source::tests::open_rejects_every_broken_field`
- **R7** — Entry paths MUST be strictly ascending and MUST be valid non-empty relative paths, and no entry path MAY continue below another entry path as a file-and-directory pair. *Check:* `pack::format::tests::validate_rejects_unsorted_or_nested_paths`, `pack::format::tests::decode_index_rejects_an_invalid_path`
- **R8** — An entry's chunk span MUST lie inside the chunk list, and the chunk sizes MUST sum to the entry's stored and raw sizes. *Check:* `pack::format::tests::validate_rejects_bad_entry_and_chunk_shapes`
- **R9** — Every chunk alignment MUST be a power of two no larger than 2^30, and the chunk offset MUST be a multiple of its alignment. *Check:* `pack::format::tests::validate_rejects_bad_entry_and_chunk_shapes`, `pack::format::tests::validate_rejects_alignment_above_the_limit`
- **R10** — Every chunk MUST have a non-zero stored size and a non-zero raw size. *Check:* `pack::format::tests::validate_rejects_bad_entry_and_chunk_shapes`
- **R11** — A chunk MUST carry a checksum if and only if its entry is compressed. *Check:* `pack::format::tests::validate_rejects_bad_entry_and_chunk_shapes`
- **R12** — An uncompressed entry MUST use at most one chunk, MUST have equal stored and raw chunk size, MUST NOT carry a checksum, and MUST be at most 4294967295 bytes. A zero-length uncompressed entry MUST use no chunk. *Check:* `pack::format::tests::validate_rejects_bad_entry_and_chunk_shapes`, `pack::pack_round_trip_reads_exactly`
- **R13** — A compressed entry MUST have at least one chunk and a non-zero raw and stored size. *Check:* `pack::format::tests::validate_rejects_a_zstd_entry_without_chunks`
- **R14** — Every compressed chunk except the last MUST be at least 32768 bytes raw, and every compressed chunk MUST be at most 67108864 bytes raw. *Check:* `pack::format::tests::validate_accepts_zstd_chunks_at_the_size_limits`, `pack::format::tests::validate_rejects_zstd_chunks_outside_the_size_limits`
- **R15** — Chunks MUST appear in non-decreasing offset order, MUST NOT overlap, and MUST end before the index starts. *Check:* `pack::format::tests::validate_rejects_overlapping_or_out_of_bounds_chunks`
- **R16** — Opening a pack MUST reject a malformed field, a truncated file, and a file with trailing bytes, with a corrupt-pack error that names the pack and the reason. *Check:* `pack::source::tests::open_rejects_every_broken_field`, `pack::source::tests::open_rejects_a_file_shorter_than_the_trailer`
- **R17** — A compressed chunk read MUST verify the xxh32 checksum over the stored bytes before decompression, MUST decompress to exactly the chunk's raw size, and MUST fail with a corrupt-pack error on a checksum mismatch or a decompression failure. *Check:* `pack::corrupt_zstd_chunk_is_rejected_on_read`, `pack::source::tests::read_reports_a_broken_zstd_frame_as_a_corrupt_pack`
- **R18** — A range read of a compressed entry MUST return exactly the requested bytes across chunk boundaries, MUST return no bytes for an empty range, and MUST fail with an out-of-range error past the raw length. *Check:* `pack::pack_zstd_multi_chunk_reads_and_ranges`, `pack::pack_round_trip_reads_exactly`
- **R19** — A full verification MUST fail with a corrupt-pack error when an entry's bytes do not match its recorded content hash, and MUST skip an entry that records no content hash. *Check:* `pack::corrupt_stored_data_is_caught_by_full_verify`, `pack::pack_writer_can_disable_content_hashes`
- **R20** — A pack MUST present its entries as a directory tree, MUST derive directories from entry paths that continue below them, and MUST report the root of an empty pack as an empty directory. *Check:* `pack::pack_directory_listing_merges_implicit_directories`, `pack::empty_pack_has_a_root_directory`
- **R21** — A pack MUST report an entry's uncompressed length as the file length. *Check:* `pack::package_source_metadata_and_directory_errors`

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
| AC22 | R7 | entries `a`, `a.b` and `a/b` | validate | invalid-path reason |
| AC10 | R9 | chunk alignment 3 | validate | invalid-chunk reason |
| AC11 | R11 | uncompressed entry whose chunk carries a checksum | validate | invalid-chunk reason |
| AC12 | R14 | compressed chunks of 32767 then 1 raw bytes | validate | invalid-chunk reason |
| AC13 | R14 | one compressed chunk of 67108865 raw bytes | validate | invalid-chunk reason |
| AC14 | R15 | two chunks both starting at offset 0 | validate | invalid-chunk reason |
| AC15 | R16 | a valid pack truncated by one byte | open | corrupt-pack error |
| AC16 | R17 | one flipped byte in a compressed entry's stored data | read that entry | corrupt-pack error, checksum-mismatch |
| AC23 | R17 | a compressed chunk whose stored bytes match the recorded checksum but do not form a zstd frame | read that entry | corrupt-pack error, decode reason |
| AC17 | R18 | compressed entry of 700000 bytes, chunk size 65536 | range read 65535..65537 | the two expected bytes |
| AC18 | R19 | stored entry with one stored byte flipped, content hash recorded | full verification | corrupt-pack error |
| AC19 | R20 | entries `a.txt`, `sub/b.txt`, `sub/deep/c.txt` | list the root | `a.txt` file, `sub` directory |
| AC20 | R21 | entry `a.txt` whose raw length is 3 | metadata of `a.txt` | file, length 3 |
| AC21 | R2 | header format version 99 | open | corrupt-pack error, unsupported-version 99 |

## Open decisions

- `[NEEDS CLARIFICATION]` — A verification that is not full performs no work and always succeeds, so it cannot fail and cannot report anything. Must a non-full verification check the structure, or is a call that always succeeds intended? Owner: VFS. Blocks: R19.
- `[NEEDS CLARIFICATION]` — An uncompressed entry carries no per-chunk checksum, so damage to its stored bytes is invisible unless a content hash was recorded and a full verification runs. Must an uncompressed entry carry a checksum? Owner: VFS. Blocks: R11, R19.
- `[NEEDS CLARIFICATION]` — A chunk bounds one decompression window and one checksum. An uncompressed entry uses at most one chunk, so the chunk list buys it nothing. Must an uncompressed entry be split into chunks, or is one chunk per entry intended? Owner: VFS. Blocks: R11, R12.

## Verification

- `cargo test -p vfs --lib pack::format::tests` — R1–R15, AC1, AC8–AC14, AC22
- `cargo test -p vfs --lib pack::source::tests` — R2, R3, R5, R6, R16, R17, AC2–AC7, AC15, AC23
- `cargo test -p vfs --lib pack::writer::tests` — R1, R4, AC1
- `cargo test -p vfs --test pack` — R12, R16–R21, AC1, AC16–AC20
- `cargo clippy --workspace --all-targets -- -D warnings`
