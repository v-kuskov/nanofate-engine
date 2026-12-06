# DCPK pack writer — spec

This spec defines what the writer guarantees when it produces a pack: the option limits, the entry rules that it enforces, and the layout that it emits. It does not define the format that a reader accepts, the mount table, or the packer tool's command line.

## Intent

Shipped content is built once and read many times. Every mistake must therefore be caught at build time, not at load time. The writer refuses ambiguous content: two entries at one path, a file and a directory at one path, or a size that the format cannot express. It then emits a pack whose layout a reader can trust without a full scan.

## Non-goals

- It does not define which packs a reader accepts beyond producing valid ones.
- It does not choose a compression method per entry; the caller does.
- It does not read, edit, append to, or rewrite an existing pack.
- It does not remove or replace an entry already added; the caller starts a new pack.
- It does not verify the output after writing.
- It does not make the output transactional; a failure leaves whatever bytes were already written.
- It does not deduplicate identical entries or chunks.

## Requirements

- **R1** — The writer MUST reject a content version of zero, a chunk size below 32768 or above 67108864, a compression level outside the range the compressor supports, and an alignment that is not a power of two or is above 2^30, each with a configuration error. *Check:* `pack::pack_writer_rejects_invalid_inputs`, `pack::writer::tests::a_compression_level_outside_the_range_is_rejected`
- **R2** — The writer MUST accept a chunk size and an alignment at both ends of the allowed range. *Check:* `pack::pack_writer_accepts_boundary_options`
- **R3** — The writer MUST reject an entry path that is empty, absolute, or contains a byte outside the allowed set, with an invalid-path error. *Check:* `pack::pack_writer_rejects_invalid_inputs`
- **R4** — The writer MUST reject a second entry with the same path with an already-exists error. *Check:* `pack::pack_rejects_file_and_directory_at_the_same_path`
- **R5** — The writer MUST reject an entry whose path is a component-boundary prefix of an existing entry path, in either direction, with a configuration error. *Check:* `pack::pack_rejects_file_and_directory_at_the_same_path`
- **R6** — The writer MUST reject an uncompressed entry longer than 4294967295 bytes and a compressed entry of zero length, each with a configuration error. *Check:* `pack::pack_writer_rejects_invalid_inputs`
- **R7** — The writer MUST read exactly the declared number of bytes from the input and MUST ignore bytes beyond it. *Check:* `pack::pack_writer_ignores_bytes_beyond_len`
- **R8** — An uncompressed entry MUST be written as one chunk aligned to the pack alignment with no checksum, and a zero-length uncompressed entry MUST use no chunk. *Check:* `pack::pack_round_trip_reads_exactly`, `pack::empty_pack_has_a_root_directory`
- **R9** — A compressed entry MUST be split into raw chunks of the configured chunk size, and every chunk MUST be aligned to the pack alignment and MUST record its xxh32 checksum. *Check:* `pack::pack_zstd_multi_chunk_reads_and_ranges`
- **R10** — The writer MUST record the xxh3-64 hash of an entry's uncompressed bytes when content hashing is enabled and MUST omit it when disabled. *Check:* `pack::pack_writer_can_disable_content_hashes`, `pack::pack_round_trip_reads_exactly`
- **R11** — On finish the writer MUST sort entries by path, MUST pad with zero bytes to the 4096-byte index boundary, and MUST write the index, then the header, then the trailer, with the trailer last. *Check:* `pack::writer::tests::index_is_aligned_and_the_trailer_is_last`
- **R12** — Every pack the writer produces MUST be accepted by a reader without a corrupt-pack error. *Check:* `pack::pack_writer_accepts_boundary_options`, `pack::pack_round_trip_reads_exactly`, `pack::pack_zstd_multi_chunk_reads_and_ranges`
- **R13** — An input that ends before the declared number of bytes MUST fail the entry with an IO error, and MUST NOT yield a pack that reads back as complete. *Check:* `pack::pack_writer_rejects_invalid_inputs`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | content version 0 | start a pack | configuration error |
| AC2 | R1 | chunk size 32767 | start a pack | configuration error |
| AC3 | R1 | chunk size 67108865 | start a pack | configuration error |
| AC4 | R1 | alignment 3 | start a pack | configuration error |
| AC5 | R1 | alignment 2^31 | start a pack | configuration error |
| AC6 | R2 | alignment 1 and 2^30; chunk size 32768 and 67108864 | finish, then open and read back | the entry bytes are unchanged |
| AC7 | R3 | entry path `` | add an entry | invalid-path error, empty-component reason |
| AC8 | R3 | entry path `A` | add an entry | invalid-path error, invalid-byte reason |
| AC9 | R4 | entry `a` added | add entry `a` again | already-exists error |
| AC10 | R5 | entry `a` added | add entry `a/b` | configuration error |
| AC11 | R5 | entry `a/b` added | add entry `a` | configuration error |
| AC12 | R6 | compressed entry of length 0 | add an entry | configuration error |
| AC13 | R6 | uncompressed entry of length 4294967296 | add an entry | configuration error |
| AC14 | R7 | input holding `abcdef`, entry length 3 | finish, then read the entry | `abc` |
| AC15 | R8 | zero-length uncompressed entry | finish, then read the entry | no bytes; the entry has no chunk |
| AC16 | R9 | compressed entry of 700000 bytes, chunk size 65536 | finish, then open and read back | more than one chunk, and the bytes are unchanged |
| AC17 | R10 | content hashing disabled | finish, then run a full verification | success |
| AC18 | R11 | any finished pack | inspect the tail | the index offset is a multiple of 4096, the last 30 bytes are the trailer, and index offset plus index size equals the header start |
| AC19 | R12 | packs written with alignment 1, alignment 2^30, chunk size 32768 and chunk size 67108864 | open and read each | no corrupt-pack error |
| AC20 | R13 | input holding 1 byte, entry length 2 | add the entry | IO error |
| AC21 | R1 | compression level below or above the supported range | start a pack | configuration error |
| AC22 | R1 | compression level at each end of the supported range | start a pack | accepted |

## Open decisions

- `[NEEDS CLARIFICATION]` — An entry cannot be removed or replaced once added, and a failed add or a failed finish leaves a partially written output with no way to resume. Must a caller be able to retry a pack, or is a fresh output per attempt the contract? Owner: VFS. Blocks: R4, R11.

## Verification

- `cargo test -p vfs --test pack` — R1–R13, AC1–AC20
- `cargo test -p vfs --lib pack::writer::tests` — R1, R11, AC18, AC21, AC22
- `cargo test -p vfs --lib pack::format::tests` — R12
- `cargo clippy --workspace --all-targets -- -D warnings`
