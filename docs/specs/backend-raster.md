# Raster passes — spec

This spec defines what a raster Pipeline declaration names, what a Render Pass opens over, and how Draw Calls are recorded inside it. It does not define Mesh Pipelines, the Command Buffer, Descriptors, Barriers, or the Gpu the work runs on.

## Intent

A game draws with a fixed set of state — primitives, culling, depth, blending — into a set of Attachments. That state has to be stated once, checked before anything reaches the Gpu, and then reused by every Draw Call of a pass. A pass has to open over its Attachments with a known render area and known load and store behaviour, so a frame that clears, draws, and keeps the result is expressible without the caller tracking the Gpu's own state.

## Non-goals

- It does not define Vulkan Instance creation, Physical Gpu enumeration, or Limits.
- It does not define opening a Gpu, its Gpu Queues, or the role each queue plays.
- It does not define Frames, the Frame border, or when destroyed Pipelines and Images are freed.
- It does not define Buffers, their placements, usages, sizes, or Device Addresses.
- It does not define Images, Formats, extents, or Image areas.
- It does not define the Resource Table, Texture Slots, or Samplers.
- It does not define Sync, Sync Points, Submissions, or queue ordering.
- It does not define Command Buffer recording activation, submission, or presentation.
- It does not define copies, their regions, or row packing.
- It does not define Barriers, which access kinds pair, or which pairs are dropped.
- It does not define Compute Pipelines or Dispatches.
- It does not define Mesh Pipelines, Mesh Shaders, Task Shaders, or mesh draws.
- It does not define Acceleration Structures, Builds, or Compaction.
- It does not define Ray Tracing Pipelines, Shader Groups, Traces, or the Shader Binding Table.
- It does not define the Swapchain, acquiring, or presenting.
- It does not define the Profiler, Zones, Samples, or Labels.

## Requirements

- **R1** — A raster Pipeline declaration MUST name at least one Attachment Format, color or depth, and MUST panic with `pipeline requires at least one color or depth attachment format` when it names neither. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_panics`
- **R2** — A declaration that enables Blending MUST name at least one color format, and MUST panic with `blend state requires a color attachment format` when it names none. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_panics`
- **R3** — A declaration MUST panic with `depth test requires a depth attachment format` when it names a depth comparison and no depth format, and with `depth write requires a depth attachment format` when it enables depth write and names no depth format. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_panics`
- **R4** — A declaration MUST accept exactly six primitive assemblies — point list, line list, line strip, triangle list, triangle strip, triangle fan — and MUST NOT offer an adjacency or patch assembly. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_matrix`
- **R5** — A face culling mode MUST be one of none, front, or back, and culling MUST remove the faces of exactly one winding: for the same triangles, culling front faces and culling back faces MUST produce different output, and one of the two MUST leave every pixel of the Attachment at its clear color. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_matrix`, `cargo run -p backend-test -- --only render_cull_culls_one_winding`
- **R6** — A depth comparison MUST be disableable or MUST be one of eight comparisons — never, less, equal, less-or-equal, greater, not-equal, greater-or-equal, always — and with `less` a nearer fragment MUST replace the color of a farther one already written in the same pass and a farther fragment MUST NOT replace a nearer one. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_matrix`, `cargo run -p backend-test -- --only render_depth_test_keeps_nearer`
- **R7** — Depth write MUST be settable independently of the depth comparison: a Pipeline with depth write off MUST leave the depth an earlier Pipeline wrote, so a later fragment that the stored depth accepts MUST pass and the stored depth MUST NOT change. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_matrix`, `cargo run -p backend-test -- --only render_depth_write_off_keeps_earlier_depth`
- **R8** — Blending MUST be declared with a separate factor and combine operation for color and for alpha, MUST accept eleven factors and five operations, MUST offer the source-alpha, additive, and premultiplied presets, and MUST apply one blend state to every color Attachment of the declaration. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_matrix`, `cargo run -p backend-test -- --only render_blend_additive`
- **R9** — A declaration MUST accept one color format or several at once, including 8-bit unorm, 8-bit sRGB, 16-bit float, and 32-bit float, and the output a fragment Shader writes at one location MUST reach the color Attachment at that same index. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_matrix`, `cargo run -p backend-test -- --only render_multiple_color_attachments`
- **R10** — A declaration MAY name the Pipeline, and a named declaration and an unnamed one MUST both produce a live Pipeline. *Check:* `cargo run -p backend-test -- --only raster_pipeline_decl_matrix`
- **R11** — Opening a Render Pass MUST panic with `render requires at least one attachment` when the caller passes no color Attachment and no depth Attachment. *Check:* `cargo run -p backend-test -- --only render_no_attachments_panics`
- **R12** — A Render Pass MUST take its color Attachments in the declared order and MUST take a depth Attachment separately, and each Attachment MUST name either the color aspect or the depth aspect of an Image, which decides the Attachment layout the Render Pass pins that Image to. *Check:* `cargo run -p backend-test -- --only render_multiple_color_attachments`, `cargo run -p backend-test -- --only render_depth_test_keeps_nearer`
- **R13** — The render area MUST be the extent of the first color Attachment, or of the depth Attachment when there are no color Attachments, and every Attachment MUST share it or the Render Pass MUST panic with `every attachment shares the render area`. *Check:* `cargo run -p backend-test -- --only render_attachment_extent_mismatch_panics`
- **R14** — A Render Pass MUST open with a Viewport and a Scissor over the whole render area, so Draw Calls recorded without a Viewport and a Scissor MUST cover all of it. *Check:* `cargo run -p backend-test -- --only render_fullscreen_triangle`, `cargo run -p backend-test -- --only render_draw_indirect`, `cargo run -p backend-test -- --only render_draw_indirect_count`
- **R15** — A Viewport and a Scissor MUST be recordable on the Render Pass, and each MUST apply to the Draw Calls recorded after it until another one is recorded, and neither MUST be recordable on a Bind or a Draw Call, so one region of a recording has one owner. *Check:* `cargo run -p backend-test -- --only render_viewport_and_scissor`
- **R16** — An Attachment MUST be clearable on entry to a color or a depth value, and a Render Pass that clears and records no Draw Call MUST leave the Attachment at exactly that color in every pixel. *Check:* `cargo run -p backend-test -- --only render_clear_color`
- **R17** — An Attachment MUST be keepable on entry, and pixels outside what the Draw Calls of that pass cover MUST hold what earlier work wrote. *Check:* `cargo run -p backend-test -- --only render_load_keeps_previous_contents`
- **R18** — A Command Buffer MUST record a sequence of Render Passes: ending a Render Pass MUST return the recording with everything recorded so far, so a second Render Pass MUST be recordable in the same recording and MUST see what the first recorded once a Barrier orders them. *Check:* `cargo run -p backend-test -- --only render_load_keeps_previous_contents`
- **R19** — A Draw Call MUST name a vertex count, an instance count, a first vertex, and a first instance, and the recorded Draw Calls MUST read exactly the vertices those ranges name and run exactly those instance indices. *Check:* `cargo run -p backend-test -- --only render_vertex_fetch_by_index`, `cargo run -p backend-test -- --only render_draw_indirect`
- **R20** — The indirect form of a Draw Call MUST read arguments from a Gpu Buffer in entries of 16 bytes holding, in order, the vertex count, the instance count, the first vertex, and the first instance, and it MUST record one Draw Call per whole entry of the slice it is given. *Check:* `cargo run -p backend-test -- --only render_draw_indirect`, `cargo run -p backend-test -- --only render_draw_indirect_count`
- **R21** — The indirect-count form MUST read how many entries to run from a second Gpu Buffer and MUST run at most the maximum given when the call was recorded, so a count of 1 over two entries MUST run one Draw Call. *Check:* `cargo run -p backend-test -- --only render_draw_indirect_count`
- **R22** — An indirect Draw Call MUST panic with `one indirect Draw Call takes 16 bytes` when its argument slice is not a whole number of 16-byte entries. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R23** — A Bind MUST be the only way to record a Draw Call: it MUST bind the Pipeline, its Descriptors, and the Resource Table in one call, and the Render Pass MUST stay open across Binds, so a second Pipeline MUST record its Draw Calls in the same pass. *Check:* `cargo run -p backend-test -- --only render_depth_test_keeps_nearer`
- **R24** — Binding a Pipeline that is not live MUST fail with an invalid-graphics-pipeline error that reports the same handle, MUST NOT record a bind or a Draw Call, and MUST leave the Render Pass usable so it ends normally. *Check:* `cargo run -p backend-test -- --only render_bind_invalid_pipeline_errors`
- **R25** — A Render Pass MUST accept at most the smaller of the number of color Attachments the Gpu reports and the 16 the backend can record, and MUST panic with ``at most <n> color attachments per render`` beyond it, where `<n>` MUST be that smaller number. *Check:* `cargo run -p backend-test -- --only render_attachment_count_follows_the_gpu`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a declaration naming no color format and no depth format | create the Pipeline | panic: `pipeline requires at least one color or depth attachment format` |
| AC2 | R2 | a declaration with a depth format, Blending enabled, and no color format | create the Pipeline | panic: `blend state requires a color attachment format` |
| AC3 | R3 | a color-only declaration naming the `less` comparison | create the Pipeline | panic: `depth test requires a depth attachment format` |
| AC4 | R3 | a color-only declaration with depth write on | create the Pipeline | panic: `depth write requires a depth attachment format` |
| AC5 | R4 | one vertex and fragment Shader, six declarations, one per primitive assembly | create each Pipeline, then destroy it | six Pipelines created, no panic |
| AC6 | R5 | the same 3-vertex triangle drawn once with front culling and once with back culling, both into a target cleared to `[0,0,0,1]` | render both and read both back | the two images differ, and exactly one of them is `[0,0,0,255]` in all 4096 pixels |
| AC7 | R6 | a pipeline writing depth 0.9 covering the target, then 0.5, then 0.6 over the left half, then 0.95 over the right half, all with the `less` comparison | render and read back | the left half is `[51,204,51,255]` and the right half is `[204,51,51,255]`, equal to gold `render_depth_test_keeps_nearer` |
| AC8 | R7 | depth cleared to 1.0, then 0.9 written with depth write on, 0.1 with depth write off, and 0.5 with depth write on | render and read back | every pixel is `[0,255,0,255]`: the 0.5 fragment passed the depth the 0.9 fragment stored |
| AC9 | R8 | a target cleared to `[0.2,0.4,0.6,1.0]`, additive Blending, a fragment of `[0.2,0.2,0.2,0.0]`, and a Viewport covering 32 of 64 columns | render and read back | the left half is `[102,153,204,255]` and the right half stays `[51,102,153,255]`, equal to gold `render_blend_additive` |
| AC10 | R9 | four declarations naming 8-bit unorm, 8-bit sRGB, 16-bit float, and 32-bit float color formats | create each Pipeline, then destroy it | four Pipelines created, no panic |
| AC11 | R9 | one declaration naming two 8-bit unorm color formats, and a fragment Shader writing red at location 0 and green at location 1 | render into two 64 by 64 targets and read both back | the first target is `[255,0,0,255]` in all 4096 pixels and the second is `[0,255,0,255]` in all 4096 pixels |
| AC12 | R10 | one named declaration and one unnamed declaration | create both Pipelines | both created, no panic |
| AC13 | R11 | no color Attachment and no depth Attachment | open a Render Pass | panic: `render requires at least one attachment` |
| AC14 | R12 | a 64 by 64 color Attachment and a 64 by 64 depth Attachment, both cleared on entry | open the pass, bind a Pipeline testing depth with `less`, draw a 0.9 fragment and then a 0.5 fragment, and read the color back | the pass is accepted and every pixel holds the 0.5 fragment `[51,204,51,255]`, so the depth Attachment decided the outcome |
| AC15 | R13 | two color Attachments of 64 by 64 and of 32 by 32 | open a Render Pass | panic: `every attachment shares the render area` |
| AC16 | R14 | a pass over a 64 by 64 target with no Viewport and no Scissor recorded by the caller | record one indirect Draw Call of 3 vertices and 2 instances | the whole 64 by 64 target is drawn, equal to gold `render_draw_indirect` |
| AC17 | R14 | a 64 by 64 color Attachment cleared to `[0,0,0,1]` and one raster Pipeline drawing a full-area triangle | open the pass and record one Draw Call of 3 vertices without a Viewport and a Scissor | the whole target is drawn, equal to gold `render_fullscreen_triangle` |
| AC18 | R15 | a 32 by 32 Viewport with a full-area Scissor, then a full-area Viewport with a 16 by 16 Scissor at 40,40 | draw red, then green, and read back | red at columns 0 to 31 of rows 0 to 31, green at columns 40 to 55 of rows 40 to 55, `[0,0,0,255]` elsewhere, equal to gold `render_viewport_and_scissor` |
| AC19 | R16 | a pass clearing a color Attachment to `[0,0,0,1]` and recording no Draw Call | read back | every pixel is `[0,0,0,255]` |
| AC20 | R17 | a first pass clearing to `[0.2,0.4,0.6,1.0]` and drawing red under a 32 by 32 Viewport, then a second pass keeping the contents and drawing green under a Viewport starting at x 32 | read back after both | red at columns 0 to 31 of rows 0 to 31, green at columns 32 to 63 of rows 0 to 31, `[51,102,153,255]` elsewhere, equal to gold `render_load_keeps_previous_contents` |
| AC21 | R18 | one 64 by 64 color Attachment | open a pass that clears it and draws red under a 32 by 32 Viewport, end it, record a Barrier, then open a second pass that keeps the contents and draws green | both passes are in the one recording and the second reads what the first wrote, equal to gold `render_load_keeps_previous_contents` |
| AC22 | R19 | six `[f32; 2]` positions in a storage Buffer, read by index | draw 6 vertices as 1 instance and read back | exactly those six positions are read and the drawn square equals gold `render_vertex_fetch_by_index` |
| AC23 | R20 | an indirect arguments Buffer of one 16-byte entry holding 3 vertices, 2 instances, first vertex 0, first instance 0, sliced at 16 bytes | record the indirect Draw Call and read back | instance 0 covers columns 0 to 31 and instance 1 columns 32 to 63, equal to gold `render_draw_indirect` |
| AC24 | R21 | an indirect arguments Buffer of two entries and a count Buffer holding 1, called with a maximum of 2 | record the indirect-count Draw Call and read back | one Draw Call runs, equal to gold `render_draw_indirect_count`, so the second entry's stripes are absent |
| AC25 | R22 | an indirect argument slice of 20 bytes | record the indirect Draw Call | panic: `one indirect Draw Call takes 16 bytes`; no test |
| AC26 | R23 | one pass, four Pipelines bound in turn, the Viewport moved to the left half before the second Bind and to the right half before the fourth | render and read back | every Bind accepts its Draw Calls and the image equals gold `render_depth_test_keeps_nearer` |
| AC27 | R24 | a Pipeline destroyed and a Frame border passed | bind it inside an open Render Pass, then end the pass and submit | an invalid-graphics-pipeline error reporting the same handle, no Draw Call recorded, and the recording submits without an abort |
| AC28 | R25 | one more color Attachment than the Gpu reports | open a Render Pass | panic: `at most <n> color attachments per render`, where `<n>` is the count the Gpu reports |

## Open decisions

- `[NEEDS CLARIFICATION]` — Untested behavior: the panic when an indirect argument slice is not a whole number of 16-byte entries, and the refusal of R15 that no call records a Viewport or a Scissor outside a Render Pass. Owner: backend. Blocks: R15, R22.

## Verification

- `cargo run -p backend-test -- --group render` — R1–R21, R23, R24, R25, AC1–AC24, AC26–AC28
- `cargo run -p backend-test -- --only raster_pipeline_decl_matrix` — R4, R5, R6, R7, R8, R9, R10, AC5, AC10, AC11, AC12
- `cargo run -p backend-test -- --only raster_pipeline_decl_panics` — R1, R2, R3, AC1–AC4
- `cargo run -p backend-test -- --only render_cull_culls_one_winding` — R5, AC6
- `cargo run -p backend-test -- --only render_depth_test_keeps_nearer` — R6, R12, R23, AC7, AC14, AC26
- `cargo run -p backend-test -- --only render_depth_write_off_keeps_earlier_depth` — R7, AC8
- `cargo run -p backend-test -- --only render_blend_additive` — R8, AC9
- `cargo run -p backend-test -- --only render_multiple_color_attachments` — R9, R12, AC11
- `cargo run -p backend-test -- --only render_no_attachments_panics` — R11, AC13
- `cargo run -p backend-test -- --only render_attachment_extent_mismatch_panics` — R13, AC15
- `cargo run -p backend-test -- --only render_fullscreen_triangle` — R14, AC17
- `cargo run -p backend-test -- --only render_draw_indirect` — R14, R19, R20, AC16, AC23
- `cargo run -p backend-test -- --only render_draw_indirect_count` — R14, R20, R21, AC24
- `cargo run -p backend-test -- --only render_viewport_and_scissor` — R15, AC18
- `cargo run -p backend-test -- --only render_clear_color` — R16, AC19
- `cargo run -p backend-test -- --only render_load_keeps_previous_contents` — R17, R18, AC20, AC21
- `cargo run -p backend-test -- --only render_vertex_fetch_by_index` — R19, AC22
- `cargo run -p backend-test -- --only render_bind_invalid_pipeline_errors` — R24, AC27
- R22 — reviewer reads `crates/backend/src/vulkan/api/render.rs` and `crates/backend/src/vulkan/api/mod.rs` and records sign-off in the PR.
- `cargo run -p backend-test -- --only render_attachment_count_follows_the_gpu` — R25, AC28
