# Buffers — spec

This spec defines what a buffer declaration names, which memory a buffer lives in, and how the host and the Gpu each reach it. It does not define Frames or Deferred Destruction, copies, barriers, or the Resource Table.

## Intent

A buffer is the one place where game data and Gpu data meet, and the backend must not let the two sides meet wrongly. So the placement decides who may access the memory, the usage decides what the Gpu may do with it, and the mapping decides when the host sees the Gpu's writes. A caller that reaches a buffer wrongly must learn it from a panic or an error, not from a broken capture.

## Non-goals

- It does not define Vulkan Instance opening or Physical Gpu discovery.
- It does not define the Gpu, its queues, or the Limits beyond the alignments a buffer region must respect.
- It does not define Frames, or how Deferred Destruction frees memory; it only states when a destroyed buffer's handle stops naming one.
- It does not define images or formats.
- It does not define the Resource Table, Descriptors, or Samplers; it only states what a region names.
- It does not define Syncs, Sync Points, or Submissions.
- It does not define Command Buffers, their recording, or their submission.
- It does not define a copy between two buffers or between a buffer and an image, nor the offsets a copy needs.
- It does not define barriers, or the access kinds they move a region between.
- It does not define compute, raster, mesh work, acceleration structures, or ray traces; a usage only says the Gpu may touch the buffer that way.
- It does not define the Swapchain.
- It does not define the Profiler.

## Requirements

- **R1** — A buffer declaration MUST name a byte size from 1 through 4294967295, and a declaration of 0 bytes MUST panic with `buffer size must be more than 0` and MUST NOT create a buffer, on every placement. *Check:* `cargo run -p backend-test -- --only buffer_zero_size_panics`
- **R2** — A Gpu Buffer declaration MUST chain at least one usage, and one that chains none MUST panic with `buffer usage must not be empty` and MUST NOT create a buffer. *Check:* `cargo run -p backend-test -- --only buffer_without_usage_panics`
- **R3** — A Host upload declaration MUST carry copy-source usage, a Host download declaration MUST carry copy-destination usage, and a Shared declaration MUST carry Device Address usage, so each of the three MUST create without the caller chaining a usage. *Check:* `cargo run -p backend-test -- --only buffer_without_usage_panics`
- **R4** — Every usage MUST be accepted on every placement, so the five chained usages storage, uniform, indirect, Device Address and acceleration-structure build input MUST create on all four placements, giving 20 combinations that MUST each create a buffer. *Check:* `cargo run -p backend-test -- --only buffer_placements_accept_usage_matrix`
- **R5** — A Host upload Buffer MUST be host-writable through a mapping and readable by a Gpu copy that reads it as its source. *Check:* `cargo run -p backend-test -- --only buffer_map_roundtrip`
- **R6** — A Host download Buffer MUST be writable by a Gpu copy that names it as its destination and host-readable through a mapping. *Check:* `cargo run -p backend-test -- --only buffer_map_roundtrip`
- **R7** — A Shared Buffer MUST be host-mappable and shader-addressable without a copy between them, so a shader's writes to a storage region of it MUST reach the host through a mapping. *Check:* `cargo run -p backend-test -- --only compute_dispatch_writes_storage_buffer`
- **R8** — A Gpu Buffer MUST be reached by the Gpu only, so a mapping request on it MUST fail with `Memory map failed` and MUST NOT expose a pointer. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R9** — A size query MUST report the declared byte count exactly, not the aligned size of the memory block the buffer was bound to, for declarations of 1, 4, 64, 256 and 4096 bytes. *Check:* `cargo run -p backend-test -- --only buffer_size_reports_declared_size`, `cargo run -p backend-test -- --only buffer_placements_accept_usage_matrix`
- **R10** — A Device Address MUST exist only when the declaration's usages carry Device Address usage: chaining Device Address usage does, and so does acceleration-structure storage, acceleration-structure build input, or Shader Binding Table usage, because each of them chains Device Address usage itself. An address query on a buffer created without it MUST panic with `buffer address requires BufferDecl::address` and MUST NOT report an address. *Check:* `cargo run -p backend-test -- --only buffer_address_without_usage_panics`
- **R11** — Two live buffers MUST NOT report the same Device Address. *Check:* `cargo run -p backend-test -- --only buffer_device_address_arithmetic`
- **R12** — Device Address arithmetic MUST be byte arithmetic: adding or subtracting an offset MUST move the address by that many bytes, an in-place move MUST agree with the same move out of place, and subtracting two addresses MUST give the byte distance between them. *Check:* `cargo run -p backend-test -- --only buffer_device_address_arithmetic`
- **R13** — A buffer region MUST name a buffer, a byte offset and a byte size, and the whole-buffer form MUST name offset 0 with the byte size the caller gives. *Check:* `cargo run -p backend-test -- --only buffer_slice_offsets`
- **R14** — A region bound to a shader MUST start the shader's array at the region, so bytes below the offset MUST keep their contents and the byte at the offset MUST be the shader's first element. *Check:* `cargo run -p backend-test -- --only buffer_slice_offsets`
- **R15** — A region bound to a shader MUST start at a byte offset that is a multiple of the offset alignment the Gpu reports for that Descriptor kind, which is the uniform buffer offset alignment for a uniform region and the storage buffer offset alignment for a storage region. *Check:* `cargo run -p backend-test -- --only buffer_slice_offsets`
- **R16** — The backend MUST NOT compare a region's offset and size against the buffer: a region that is misaligned or reaches past the declared size MUST be recorded exactly as the caller named it. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R17** — A mapping request MUST fail with a map-type-size error that reports the buffer size and the type size in bytes when the mapped type is larger than the buffer, and MUST succeed when the type fits. *Check:* `cargo run -p backend-test -- --only buffer_map_type_size_mismatch`
- **R18** — A mapping MUST expose the whole buffer for the host to read and write, MUST last until the mapping is ended, and a second mapping after the first ends MUST read back every byte the first mapping wrote. *Check:* `cargo run -p backend-test -- --only buffer_map_roundtrip`
- **R19** — A mapping MUST invalidate the whole buffer before the host reads it and ending a mapping MUST flush the whole buffer, so a Gpu copy reads every byte the host wrote and the host reads every byte the Gpu wrote, whatever the host coherence of the memory. *Check:* `cargo run -p backend-test -- --only buffer_map_roundtrip`
- **R20** — A destroyed buffer's handle MUST keep naming the buffer until the next Frame border passes, so a size query MUST keep answering with the declared size until then, and the Frame spec's Deferred Destruction frees the memory after it. *Check:* `cargo run -p backend-test -- --only buffer_destroy_invalidates_handle`
- **R21** — Once the Frame that could still use a destroyed buffer completes, every size query, mapping request, mapping end and address query on its handle MUST fail with an invalid-buffer-handle error carrying that handle. *Check:* `cargo run -p backend-test -- --only buffer_destroy_invalidates_handle`, `cargo run -p backend-test -- --only buffer_invalid_handle_errors`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a 0-byte declaration on each of the four placements | create it | panic, and no buffer is created |
| AC2 | R2 | a 64-byte Gpu Buffer declaration with no chained usage | create it | panic, and no buffer is created |
| AC3 | R3 | a 64-byte Host upload, Host download and Shared declaration with no chained usage | create each | three buffers created |
| AC4 | R4 | each of the four placements with each of storage, uniform, indirect, Device Address and acceleration-structure build input at 256 bytes | create all 20 | 20 buffers created, each reporting 256 bytes |
| AC5 | R5 | a 256-byte Host upload Buffer the host fills through a mapping | copy it into a Host download Buffer on the Gpu, then read the download Buffer from the host | all 256 bytes the host wrote arrive |
| AC6 | R6 | a 256-byte Host download Buffer the Gpu copies into | map it and read 256 bytes | the bytes the Gpu copied |
| AC7 | R7 | a 1024-byte Shared Buffer with storage usage | bind it as a storage region, dispatch a grid of 256, then read the buffer from the host | every element holds `index * 7 + 3` |
| AC8 | R8 | a 64-byte Gpu Buffer with storage usage | request a mapping | `Memory map failed`, no pointer; no test exists |
| AC9 | R9 | declarations of 1, 4, 64, 256 and 4096 bytes | create, then query the size | each reports exactly its declared size |
| AC10 | R10 | a 64-byte Gpu Buffer with storage usage only | ask for its Device Address | panic with `buffer address requires BufferDecl::address` |
| AC11 | R11 | two live 1024-byte buffers that chain Device Address usage | ask both for their addresses | two addresses that differ |
| AC12 | R12 | the address of a live 1024-byte buffer | add 16 and subtract the base address; subtract 8 and add 8; add 32 and subtract 32 in place | 16; the base address; the base address |
| AC13 | R13 | a 1024-byte buffer | bind its whole-buffer region and dispatch | every one of the 256 elements is written by the shader |
| AC14 | R14 | a 1024-byte buffer and the storage buffer offset alignment A | bind the region at offset A of size 1024−A and dispatch | the A/4 elements below the offset keep their contents, and every element from A/4 on holds the shader's pattern for its index from the region start |
| AC15 | R15 | a region whose offset is a multiple of the storage buffer offset alignment the Gpu reports | bind it and dispatch | the dispatch is accepted and writes the region |
| AC16 | R16 | a region whose offset plus size reaches past the declared size | bind it | the backend reports no error and records the region as given; only the validation layer rejects it; no test exists |
| AC17 | R17 | a 4-byte Host upload buffer | request a mapping as an 8-byte type | a map-type-size error reporting 4 and 8 |
| AC18 | R18 | a 256-byte Host upload buffer | write bytes 0 through 255 through a mapping, end it, request a mapping again | the second mapping reads back the same 256 bytes |
| AC19 | R19 | a Host upload Buffer and a Host download Buffer | the host writes 256 bytes through a mapping and ends it, the Gpu copies the upload Buffer into the download Buffer, then the host maps the download Buffer | all 256 bytes match, through the flush of the first mapping and the invalidate of the second |
| AC20 | R20 | a 128-byte Gpu Buffer with storage usage | destroy it, then query its size before a Frame ends | 128 bytes |
| AC21 | R21 | the same destroyed buffer, after a Frame ended | query the size, request a mapping, end a mapping, ask for the address | each fails with an invalid-buffer-handle error carrying that handle |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified: no test maps a Gpu Buffer (R8), binds a misaligned or out-of-range region (R16), asks the address of a buffer whose usages carry Device Address usage indirectly through acceleration-structure storage, build input, or a Shader Binding Table (R10), maps a zero-sized type, or ends a mapping twice; and no test matches the panic texts of R1, R2, R10 against what it asserts. Owner: backend. Blocks: R1, R2, R8, R10, R16, AC16.

## Verification

- `cargo run -p backend-test -- --group buffer` — R1, R2, R3, R4, R5, R6, R9, R10, R11, R12, R17, R18, R19, R20, R21, AC1–AC6, AC9–AC12, AC17–AC21
- `cargo run -p backend-test -- --only buffer_slice_offsets` — R13, R14, R15, AC13, AC14, AC15
- `cargo run -p backend-test -- --only compute_dispatch_writes_storage_buffer` — R7, AC7
- R8, R16 — reviewer reads the buffer sources and records sign-off in the PR.
