# Images — spec

This spec defines what an Image declaration asks for, what a live Image reports, which Formats exist, and how an Image's handle ends. It does not define copies, Barriers, the Resource Table, or how a Render Pass uses an Image as an Attachment.

## Intent

Game content is a lot of Images: albedo maps, depth Attachments, storage targets. Each one is declared once, from a shape, a Format, and the usages it has to serve. That declaration decides how much Gpu memory is spent and which recorded work may touch the Image, so it is checked before anything reaches the Gpu. A closed Format set keeps every shader's texel layout known up front.

## Non-goals

- It does not define the Vulkan Instance, debug reporting, or how Physical Gpus are discovered and ordered.
- It does not define the Gpu, its queues, or the Limits it reports.
- It does not define Frames or Deferred Destruction; an Image is only subject to both, as the Frame spec states them.
- It does not define buffers, their placements, or their mapping.
- It does not define Samplers or the Resource Table.
- It does not define Sync, Sync Points, or Submission.
- It does not define Command Buffers or their recording.
- It does not define copies, their regions, or their row packing.
- It does not define Barriers, the usages they move between, or the pairs they drop.
- It does not define compute Pipelines or Dispatches.
- It does not define raster Pipelines, Render Passes, or Attachments.
- It does not define mesh Pipelines.
- It does not define Acceleration Structures.
- It does not define traces or the Shader Binding Table.
- It does not define the Swapchain or the images it presents.
- It does not define the Profiler, Zones, or Labels.

## Requirements

- **R1** — An Image declaration MUST offer exactly six shapes: a 1D line, a 1D line with array layers, a 2D rectangle, a 2D rectangle with array layers, a cube, and a 3D volume. *Check:* `cargo run -p backend-test -- --only image_shapes_and_extents`
- **R2** — A shape MUST report a three-dimension extent that uses one in every dimension it does not use: `[size,1,1]` for a 1D line, `[width,height,1]` for a 2D rectangle and a cube, `[width,height,depth]` for a 3D volume. *Check:* `cargo run -p backend-test -- --only image_shapes_and_extents`
- **R3** — A shape MUST report its layer count as the declared count for a layered shape, six for a cube, and one for a shape with no layers. *Check:* `cargo run -p backend-test -- --only image_shapes_and_extents`
- **R4** — Declaring a shape MUST panic, and MUST NOT create an Image, when any of its dimensions or its array layer count is zero. *Check:* `cargo run -p backend-test -- --only image_zero_dimension_panics`
- **R5** — A live Image MUST report the shape it was declared with, and its mip count MUST NOT change that shape. *Check:* `cargo run -p backend-test -- --only image_shapes_and_extents`, `cargo run -p backend-test -- --only image_mip_chain_bounds`
- **R6** — An Image declaration MUST default to one mip level and MUST accept every count from one to the full chain, where the full chain is the base-2 logarithm of the largest extent, rounded down, plus one: a 64 by 64 shape has seven levels. *Check:* `cargo run -p backend-test -- --only image_mip_chain_bounds`
- **R7** — A declaration MUST panic, and MUST NOT create an Image, for zero mip levels and for a count above the full chain. *Check:* `cargo run -p backend-test -- --only image_mip_chain_bounds`
- **R8** — A declaration MUST name at least one usage and MUST panic with `image usage must not be empty` when it names none. *Check:* `cargo run -p backend-test -- --only image_requires_usage_panics`
- **R9** — A declaration MUST accept six usages — sampled, storage, color Attachment, depth Attachment, transfer source, transfer destination — and MUST accept at least two at once, so that one Image MUST be copyable into and sampled out, written by a Dispatch and copied out, and used as an Attachment and copied out. *Check:* `cargo run -p backend-test -- --only compute_sampled_image_read`, `cargo run -p backend-test -- --only compute_storage_image_write`, `cargo run -p backend-test -- --only copy_depth_image_to_buffer`, `cargo run -p backend-test -- --only render_clear_color`
- **R10** — The Format set MUST be closed and MUST hold exactly 86 texel layouts: 65 uncompressed color layouts, 5 depth or stencil layouts, and 16 block-compressed layouts. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R11** — A live Image MUST report the Format it was declared with, including a depth layout, a depth-stencil layout, and a block-compressed layout. *Check:* `cargo run -p backend-test -- --only image_format_roundtrip`
- **R12** — A Format MUST report the byte count of a tightly packed extent as the texel count times the texel size, so 64 by 64 texels of a four-byte layout MUST report 16384 bytes. *Check:* `cargo run -p backend-test -- --only render_clear_color`, `cargo run -p backend-test -- --only compute_storage_image_write`
- **R13** — A block-compressed Format MUST count one 8-byte block per four texels in each of width and height, rounded up, for the BC1 and BC4 families, and one 16-byte block for the BC2, BC3, BC5, BC6H and BC7 families, and MUST panic with `a block-compressed Image is 2D` for an extent whose depth is not one. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R14** — An Image area MUST name one of exactly two aspects, color or depth, and MUST NOT offer a stencil aspect. *Check:* `cargo run -p backend-test -- --only copy_buffer_to_image_roundtrip`, `cargo run -p backend-test -- --only copy_depth_image_to_buffer`, `cargo run -p backend-test -- --only compute_depth_image_sampled`
- **R15** — An Image area that names no bound MUST default its first layer and first mip level to zero, its layer count to the Image's total layer count, and its level count to the Image's total mip level count: the defaults are totals counted from the base, so an area that names a nonzero base and no count runs past the end of the Image. *Check:* `cargo run -p backend-test -- --only copy_image_mips`, `cargo run -p backend-test -- --only copy_image_array_layers`, `cargo run -p backend-test -- --only copy_image_cube_faces`
- **R16** — Reading the shape or the Format of a live Image MUST report the declared values, and reading either through a handle that names no live Image MUST fail with an invalid-image-handle error that carries the handle it was given. *Check:* `cargo run -p backend-test -- --only image_invalid_handle_errors`
- **R17** — Destroying an Image MUST be deferred the way the Frame spec states: its memory MUST go to Deferred Destruction, and its handle MUST stop naming the Image at the next Frame border, so the Image MUST still report its shape and Format while that border has not passed. *Check:* `cargo run -p backend-test -- --only image_destroy_invalidates_handle`
- **R18** — Destroying an Image through a handle that names no live Image MUST be ignored, with no panic and no error. *Check:* `cargo run -p backend-test -- --only image_invalid_handle_errors`
- **R19** — An Image's texels MUST be reachable only by Gpu work: a copy moves them between the Image and a Buffer, a shader reads or writes them through a Descriptor, and the host never maps them. *Check:* `cargo run -p backend-test -- --only copy_buffer_to_image_roundtrip`, `cargo run -p backend-test -- --only copy_image_1d_and_3d`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | none | declare each of the six shapes | all six are accepted, each reporting its own extent and layer count |
| AC2 | R2 | a 2D rectangle 32 by 16 and a 3D volume 8 by 4 by 2 | read the extent | `[32,16,1]` and `[8,4,2]` |
| AC3 | R2 | a 1D line of 64 and a 1D line of 64 with 3 layers | read the extent | `[64,1,1]` for both |
| AC4 | R3 | a cube 16 by 16 and a 2D rectangle 32 by 16 with 4 layers | read the layer count | 6 and 4 |
| AC5 | R3 | a 1D line of 64 and a 1D line of 64 with 3 layers | read the layer count | 1 and 3 |
| AC6 | R4 | a 1D line, a 2D rectangle, and a 3D volume, each with one dimension zero | declare it | panic, and no Image is created |
| AC7 | R4 | a 1D or 2D shape with zero array layers, and a cube of zero width | declare it | panic, and no Image is created |
| AC8 | R5 | a 64 by 64 Image declared with 7 mip levels | read its shape | `[64,64,1]` |
| AC9 | R6 | a 64 by 64 Image declared with 1, 2, and 7 mip levels | create each | three Images are created, none panics |
| AC10 | R7 | a 64 by 64 Image declared with 0 mip levels | create it | panic, and no Image is created |
| AC11 | R7 | a 64 by 64 Image declared with 8 mip levels | create it | panic, and no Image is created |
| AC12 | R8 | a 2D declaration with no usage chained | create it | panic `image usage must not be empty` |
| AC13 | R9 | a sampled Image that is also transfer destination, with texels copied in | sample it in a Dispatch | every sampled texel holds the byte that was copied in |
| AC14 | R9 | a storage Image that is also transfer source | write it in a Dispatch, then copy it out | every texel holds what the Dispatch wrote |
| AC15 | R9 | a depth Attachment Image that is transfer source and destination | copy `f32` values in, then copy them out through the depth aspect | every value arrives unchanged |
| AC16 | R9 | a sampled depth Image that is also transfer destination, with `f32` depth values copied in | sample it in a Dispatch | every value the Dispatch reads equals the value copied in |
| AC17 | R10 | none | count the closed Format set | 65 + 5 + 16 = 86 layouts; no test exists |
| AC18 | R11 | an Image declared with an 8-bit four-channel normalized color layout, an 8-bit four-channel BGRA sRGB layout, a 16-bit four-channel float layout, a 32-bit float layout, a BC1 RGBA normalized layout, a BC7 RGBA sRGB layout, a 32-bit float depth layout, or a 24-bit depth with 8-bit stencil layout | read its Format | the declared Format, in all eight cases |
| AC19 | R12 | a 64 by 64 Image of a four-byte layout, holding a known pattern | copy it back through a buffer sized by its byte count | the download holds 16384 bytes and all 4096 texels are compared as four bytes each |
| AC20 | R13 | a BC1 RGBA normalized layout over an 8 by 8 extent, a BC7 RGBA sRGB layout over an 8 by 8 extent, and a BC1 RGBA normalized layout over an 8 by 8 by 2 extent | ask for the byte count | 32 bytes, then 64 bytes, then panic `a block-compressed Image is 2D`; no test exists |
| AC21 | R14 | a color Image and a 32-bit float depth Image | copy in and out through the color aspect, then through the depth aspect | the color case round trips every byte and the depth case round trips every value |
| AC22 | R15 | an 8 by 4 Image of 3 array layers, behind one full-area transition | copy all three layers out | each layer holds the bytes copied into it |
| AC23 | R15 | a 16 by 16 Image of 2 mip levels, behind one full-area transition | copy both mip levels out | each level holds its own bytes |
| AC24 | R16 | a handle of an Image destroyed before the last Frame border | read its shape, then its Format | each fails with an invalid-image-handle error carrying that handle |
| AC25 | R17 | a live 32 by 32 Image of an 8-bit four-channel normalized color layout | destroy it, then read its shape and Format before the border | the shape `[32,32,1]` and that layout |
| AC26 | R18 | an Image already destroyed a Frame ago | destroy it again | returns with no panic and no error |
| AC27 | R19 | a 2D Image being filled and read | perform any texel read or write | each goes through a buffer copy or a shader Descriptor, and no host mapping exists |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified: no test counts the closed Format set (R10), checks the 8-byte and 16-byte block sizes or the non-2D panic (R13), matches the panic texts of R4, R7, and R8 against what it asserts, exercises an Image area with a nonzero base and no layer or level count (R15), or copies through a depth-stencil Format, which leaves the stencil aspect of R14 unreachable and unexercised. Owner: backend. Blocks: R4, R7, R10, R13, R14, R15, AC17, AC20.

## Verification

- `cargo run -p backend-test -- --group image` — R1, R2, R3, R4, R5, R6, R7, R8, R11, R16, R17, R18, AC1–AC12, AC18, AC24–AC26
- `cargo run -p backend-test -- --group copy` — R9, R14, R15, R19, AC15, AC21–AC23, AC27
- `cargo run -p backend-test -- --only compute_sampled_image_read` — R9, AC13
- `cargo run -p backend-test -- --only compute_storage_image_write` — R9, R12, AC14, AC19
- `cargo run -p backend-test -- --only compute_depth_image_sampled` — R9, R14, AC16
- `cargo run -p backend-test -- --only render_clear_color` — R9, R12, AC19
- R10, R13 — reviewer reads the Image and Format sources and records sign-off in the PR.
