# Copies — spec

This spec defines the four copy directions a recording offers — Buffer to Buffer, Buffer to Image, Image to Buffer, and Image to Image — and the regions they name. It does not define the barriers that move an Image into the access a copy needs, the resources it names, or the Command Buffer that records it.

## Intent

Texel data leaves the host as bytes in a Buffer and must reach the Gpu as texels in an Image; render and dispatch results travel back the same way, and two Images exchange content when a mip level is built or a target is duplicated. One call per direction, carrying a list of regions, is what keeps a full-image upload to one recorded command instead of one per row. These copies are the only path for readback and for seeding an Image, so their region, packing and subresource rules decide whether the bytes a game writes are the bytes a shader reads.

## Non-goals

- It does not define Vulkan Instance opening, Physical Gpu discovery, or opening a Gpu.
- It does not define the Gpu Queues or the role a recording is submitted to.
- It does not define Frames or Deferred Destruction, beyond when a copy reports a handle as dead.
- It does not define Buffer declarations, placements, mapping, slices, or device addresses.
- It does not define Image shapes, format properties, mip chains, or usage declarations.
- It does not define the Resource Table, Samplers, or how a copied Image is later sampled.
- It does not define Sync, Sync Points, or which point a copy completes at.
- It does not define how a Command Buffer opens, records, binds, submits, or presents.
- It does not define what a Barrier does, which access pairs are already synchronized, or which access a Barrier moves an Image to.
- It does not define compute, raster, or mesh work, acceleration structures, or ray traces.
- It does not define the Swapchain, presentation, or the Profiler.

## Requirements

- **R1** — A recording MUST offer exactly four copy directions — Buffer to Buffer, Buffer to Image, Image to Buffer, and Image to Image — and each MUST accept a region list and MUST apply every region it names. *Check:* `cargo run -p backend-test -- --only copy_buffer_to_buffer_regions`, `cargo run -p backend-test -- --only copy_buffer_to_image_roundtrip`, `cargo run -p backend-test -- --only copy_depth_image_to_buffer`, `cargo run -p backend-test -- --only copy_image_to_image_region`
- **R2** — A Buffer to Buffer region MUST name its own source byte offset, its own destination byte offset, and its size, so 3 regions of 1024 bytes MUST land at 3 independent destination offsets, and every byte outside the named regions MUST keep the value it held before. *Check:* `cargo run -p backend-test -- --only copy_buffer_to_buffer_regions`
- **R3** — A Buffer to Image copy MUST write the Buffer bytes into the Image texels in the order they were given and MUST NOT convert or reorder them, so 16 by 8 texels of a 4-byte color format MUST round-trip the exact 512 bytes written. *Check:* `cargo run -p backend-test -- --only copy_buffer_to_image_roundtrip`
- **R4** — An Image to Buffer copy MUST write exactly one texel value per texel of the region, byte for byte, and MUST NOT convert or clamp it, so an 8 by 4 depth Image of 32-bit floats MUST return the 32 values it was given, each equal. *Check:* `cargo run -p backend-test -- --only copy_depth_image_to_buffer`
- **R5** — An Image to Image region MUST name one aspect, one mip level, one layer range, one texel offset, and one extent that BOTH Images cover, MUST copy the texel at the offset to the texel at the same offset of the other Image, MUST accept a non-zero texel offset, and MUST leave every texel outside the region unchanged. *Check:* `cargo run -p backend-test -- --only copy_image_to_image_region`
- **R6** — A region MUST name exactly one mip level and a contiguous array layer range of a first layer and a count, and a copy MUST NOT read or write any level or layer outside it: 2 mip levels of one Image MUST each keep the bytes copied into them, and 2 array layers MUST keep theirs while a third layer is written. *Check:* `cargo run -p backend-test -- --only copy_image_mips`, `cargo run -p backend-test -- --only copy_image_array_layers`
- **R7** — A copy MUST cover every Image shape — 1D, 2D, 3D, cube, and array — where a 3D region copies its full texel volume, a 1D region names a height and a depth of 1, and a cube copy of 6 layers MUST fill all 6 faces with their own bytes. *Check:* `cargo run -p backend-test -- --only copy_image_1d_and_3d`, `cargo run -p backend-test -- --only copy_image_cube_faces`, `cargo run -p backend-test -- --only copy_image_array_layers`
- **R8** — A region MUST name the aspect it copies, an Image to Image region MUST use that one aspect on both Images, and 4-byte color texels and 32-bit depth texels MUST both round-trip unchanged with one texel per texel of the region. *Check:* `cargo run -p backend-test -- --only copy_buffer_to_image_roundtrip`, `cargo run -p backend-test -- --only copy_depth_image_to_buffer`, `cargo run -p backend-test -- --only copy_image_to_image_region`
- **R9** — A Buffer to Image or Image to Buffer region MUST name the Buffer byte offset it starts at, and an unset row length and an unset layer height MUST pack the rows and layers tightly, so one layer of a region costs exactly width × height × 4 bytes at a 4-byte texel size: 512 bytes for 16 by 8, 256 for 8 by 8, and 128 for 4 by 2 by 4. *Check:* `cargo run -p backend-test -- --only copy_buffer_to_image_roundtrip`, `cargo run -p backend-test -- --only copy_image_mips`, `cargo run -p backend-test -- --only copy_image_1d_and_3d`
- **R10** — A Buffer to Image or Image to Buffer region MAY declare a row length in texels and a layer height in texel rows, where an unset one MUST be recorded as 0 to mean tight packing, and a declared one MUST be recorded without comparison to the region extent. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R11** — A copy MUST validate both handles before it looks at the region list, so an empty region list that names a dead resource MUST still fail with the invalid-handle error for that resource. *Check:* `cargo run -p backend-test -- --only copy_invalid_handles_error`
- **R12** — An empty region list MUST record no Gpu work and MUST return success when both handles are live; a region that runs past the Buffer or the Image area it names MUST be the caller's error, so recording MUST NOT compare a region against the size, mip count or layer count of its resource, and the case MUST surface as a Validation Layer defect. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R13** — A copy MUST return the invalid-handle error for the dead side in all four directions — both Buffers of Buffer to Buffer, the source Buffer and the destination Image of Buffer to Image, the source Image and the destination Buffer of Image to Buffer, and both Images of Image to Image — and the error MUST carry the handle it was given. *Check:* `cargo run -p backend-test -- --only copy_invalid_handles_error`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | two Buffers of 4096 bytes | a Buffer to Buffer copy of 3 regions | the recording submits and every byte arrives |
| AC2 | R2 | a destination prefilled with 0xab | regions 0→0 size 1024, 1024→2048 size 1024, 3072→3072 size 1024 | bytes 0..1024 hold source 0..1024, 2048..3072 hold source 1024..2048, 3072..4096 hold source 3072..4096, 1024..2048 stay 0xab |
| AC3 | R3 | a 16 by 8 color Image of a 4-byte format, 512 pattern bytes | copy in, then copy out | the same 512 bytes, each one equal |
| AC4 | R4 | an 8 by 4 depth Image holding i×0.5+0.25 | copy out with the depth aspect | 32 floats, each exactly equal to the one written |
| AC5 | R5 | a 16 by 16 target holding its own pattern, a different source | copy the 8 by 6 region at offset 4,2 | rows 2 through 7 in columns 4 through 11 (48 texels) hold the source texels, every other texel unchanged |
| AC6 | R6 | a 16 by 16 Image with 2 mip levels | 1024 pattern bytes into mip 0, 256 into mip 1 | mip 0 returns its 1024 bytes and mip 1 its 256 |
| AC7 | R6 | an 8 by 4 Image with 3 array layers | copy into layers 0 and 1, then 128 bytes into layer 2 | the 3-layer read returns layers 0 and 1, then layer 2 |
| AC8 | R7 | a 4 by 4 cube Image | one region of 6 layers, 64 pattern bytes each | the read returns the 6 faces in face order |
| AC9 | R7 | a 32-texel 1D Image and a 4 by 2 by 4 3D Image | whole-region copies in and out | 128 bytes for the 1D Image and 128 bytes for the 3D Image, each equal |
| AC10 | R8 | a color Image with the color aspect, a depth Image with the depth aspect | copy both out | 4 bytes per color texel, one 32-bit float per depth texel |
| AC11 | R9 | a 16 by 8 Image, a region with unset row length and unset layer height | copy 512 bytes in | the region is 512 bytes wide and every byte arrives |
| AC12 | R10 | a region declaring row length 32 on a 16-texel-wide Image | copy | the declared values reach the Gpu, nothing rejects them |
| AC13 | R11 | a dead resource and an empty region list | copy | the invalid-handle error carrying the dead handle |
| AC14 | R12 | two live resources and an empty region list | copy | success, no Gpu work recorded |
| AC15 | R13 | a dead Buffer as source | Buffer to Buffer and Buffer to Image | invalid-buffer-handle error carrying that handle |
| AC16 | R13 | a dead Buffer as destination | Buffer to Buffer and Image to Buffer | invalid-buffer-handle error carrying that handle |
| AC17 | R13 | a dead Image as source | Image to Buffer and Image to Image | invalid-image-handle error carrying that handle |
| AC18 | R13 | a dead Image as destination | Buffer to Image and Image to Image | invalid-image-handle error carrying that handle |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified by the suite: a copy records no access change of its own, so a missing Barrier into transfer access shows up as a validation-layer defect rather than as a copy error; two dead handles report the source side's error before the destination's; a region that lies outside its resource reaches the Gpu, because recording checks neither size, mip count, nor layer count; and a declared row length or layer height is recorded without comparison to the region extent, while an empty region list with two live handles records no work. Owner: backend. Blocks: R10, AC12, R12, AC14.

## Verification

- `cargo run -p backend-test -- --group copy` — R1, R2, R3, R4, R5, R6, R7, R8, R9, R11, R13, AC1–AC13, AC15–AC18 (the group also runs `image_area_barrier_transitions_one_layer`, which the Barrier spec covers)
- `cargo run -p backend-test -- --only copy_buffer_to_buffer_regions` — R1, R2, AC1, AC2
- `cargo run -p backend-test -- --only copy_buffer_to_image_roundtrip` — R1, R3, R8, R9, AC3, AC10, AC11
- `cargo run -p backend-test -- --only copy_image_to_image_region` — R1, R5, R8, AC5
- `cargo run -p backend-test -- --only copy_image_mips` — R6, R9, AC6, AC7
- `cargo run -p backend-test -- --only copy_image_array_layers` — R6, R7, AC7, AC8
- `cargo run -p backend-test -- --only copy_image_cube_faces` — R7, AC8
- `cargo run -p backend-test -- --only copy_image_1d_and_3d` — R7, R9, AC9
- `cargo run -p backend-test -- --only copy_depth_image_to_buffer` — R1, R4, R8, AC4, AC10
- `cargo run -p backend-test -- --only copy_invalid_handles_error` — R11, R13, AC13, AC15–AC18
- R10, R12 — reviewer reads the copy recording sources and records sign-off in the PR.
