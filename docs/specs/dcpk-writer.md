# DCPK pack writer — spec

This spec defines what the writer guarantees when it produces a pack: the option limits, the entry rules that it enforces, and the layout that it emits. It does not define the format that a reader accepts, the mount table, or the packer tool's command line.

## Intent

Shipped content is built once and read many times. Every mistake must therefore be caught at build time, not at load time. The writer refuses ambiguous content: two entries at one path, a file and a directory at one path, or a length that the input cannot supply. It then emits a pack whose layout a reader can trust without a full scan.

## Non-goals

- It does not define which packs a reader accepts beyond producing valid ones.
- It does not choose a compression method per entry; the caller does.
- It does not read, edit, append to, or rewrite an existing pack.
- It does not remove or replace an entry already added; the caller starts a new pack.
- It does not delete, rename, or sync the output. The caller decides where the bytes go.
- It does not make a failed build recoverable; the caller starts a new pack.

## Requirements

- **R1** — The writer MUST reject a content version of zero and a compression level outside the range the compressor supports, each with a configuration error. *Check:* `pack::pack_writer_rejects_invalid_inputs`, `pack::writer::tests::a_compression_level_outside_the_range_is_rejected`
- **R2** — The writer MUST reject an entry path that is empty or not a valid relative path, with an invalid-path error. *Check:* `pack::pack_writer_rejects_invalid_inputs`
- **R3** — The writer MUST reject a second entry with the same path with an already-exists error. *Check:* `pack::pack_rejects_file_and_directory_at_the_same_path`
- **R4** — The writer MUST reject an entry whose path continues below an existing entry or that an existing entry continues below, with a configuration error. *Check:* `pack::pack_rejects_file_and_directory_at_the_same_path`
- **R5** — The writer MUST read exactly the length it is given from the input, and MUST fail with an IO error when the input supplies fewer bytes. *Check:* `pack::pack_writer_rejects_a_short_input`
- **R6** — A stored entry MUST be written as one contiguous region with equal stored and raw lengths. A zero-length stored entry MUST write no bytes. *Check:* `pack::pack_round_trip_reads_exactly`
- **R7** — A compressed entry MUST be written as one zstd frame and MUST NOT be empty. *Check:* `pack::pack_zstd_entry_reads_back`, `pack::writer::tests::a_compressed_entry_is_one_frame`
- **R8** — The writer MUST emit one xxh3-64 checksum for each 64 KiB block of the data region, and the last block MUST cover only the bytes that exist. *Check:* `pack::writer::tests::block_checksums_cover_the_data_region`
- **R9** — On finish the writer MUST sort entries by path, MUST pad with zero bytes to the 4096-byte index boundary, and MUST write the index, then the header, then the trailer, with the trailer last. *Check:* `pack::writer::tests::index_is_aligned_and_the_trailer_is_last`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | content version 0 | start a pack | configuration error |
| AC2 | R1 | compression level below or above the supported range | start a pack | configuration error |
| AC3 | R1 | compression level at each end of the supported range | start a pack | accepted |
| AC4 | R2 | entry path `` | add an entry | invalid-path error, empty-component reason |
| AC5 | R2 | entry path `A` | add an entry | invalid-path error, invalid-byte reason |
| AC6 | R3 | entry `a` added | add entry `a` again | already-exists error |
| AC7 | R4 | entry `a` added | add entry `a/b` | configuration error |
| AC8 | R4 | entry `a/b` added | add entry `a` | configuration error |
| AC9 | R5 | input holding 1 byte, entry length 2 | add the entry | IO error |
| AC10 | R6 | input holding `abcdef`, entry length 3 | finish, then read the entry | `abc` |
| AC11 | R6 | zero-length stored entry | finish, then read the entry | no bytes |
| AC12 | R7 | compressed entry of 700000 bytes | finish, then read back | the bytes are unchanged |
| AC13 | R7 | compressed entry of length 0 | add an entry | configuration error |
| AC14 | R8 | entries totalling 100000 bytes | finish | two block checksums; the second covers 34464 bytes |
| AC15 | R9 | any finished pack | inspect the tail | the index offset is a multiple of 4096, the last 30 bytes are the trailer, and index offset plus index size equals the header start |
| AC16 | R7 | a compressed entry | finish | the stored bytes start with the zstd frame magic and decompress to the entry bytes |

## Open decisions

None.

## Verification

- `cargo test -p vfs --test pack` — R1–R7, AC1, AC4–AC13
- `cargo test -p vfs --lib pack::writer::tests` — R1, R7, R8, R9, AC2, AC3, AC14, AC15, AC16
- `cargo clippy --workspace --all-targets -- -D warnings`
