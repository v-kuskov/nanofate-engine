# Compute — spec

This spec defines what a Compute Pipeline declaration names, what a Dispatch covers, and how a Bind records Dispatches. It does not define the Command Buffer, the Descriptors it pushes, the Barrier rules, or the Gpu the work runs on.

## Intent

Compute work must overlap rendering, so a game records Dispatches next to its Draw Calls and submits them on the Compute Queue. The game must be able to state a grid in shader invocations and trust that the backend rounds it to whole Workgroups, and it must learn the grid bound before a validation layer aborts the process. One binding must serve a chain of Dispatches that produce and consume Buffers and Images, because rebinding costs every call.

## Non-goals

- It does not define Vulkan Instance creation, Physical Gpu enumeration, or Limits reporting.
- It does not define opening a Gpu, its Gpu Queues, or the role each queue plays.
- It does not define Frames, the Frame border, or the general rules of Deferred Destruction.
- It does not define Buffers, their placements, usages, sizes, or Device Addresses.
- It does not define Images, Formats, or Image areas.
- It does not define the Resource Table, Texture Slots, or Samplers.
- It does not define Sync, Sync Points, Submissions, or queue ordering.
- It does not define Command Buffer recording activation, submission, or presentation.
- It does not define copies, their regions, or row packing.
- It does not define Barriers, which access kinds pair, or which pairs are dropped.
- It does not define Descriptor binding: binding index, gaps, the count rule, or which Descriptor serves which shader slot.
- It does not define raster pipelines, Render Passes, Attachments, Draw Calls, Viewports, or Scissors.
- It does not define Mesh Pipelines, Mesh Shaders, or Task Shaders.
- It does not define Acceleration Structures, Builds, or Compaction.
- It does not define Ray Tracing Pipelines, Shader Groups, Traces, or the Shader Binding Table.
- It does not define the Swapchain, acquiring, or presenting.
- It does not define the Profiler, Zones, Samples, or Labels.

## Requirements

- **R1** — A Compute Pipeline declaration MUST name exactly one Shader, that Shader MUST be a compute Shader, and the Workgroup Size the Pipeline reports MUST be the one the Shader declares; the caller MUST NOT supply a Workgroup Size. *Check:* `cargo test -p backend --lib vulkan::shaders::tests::merge_keeps_workgroup_size`, `cargo run -p backend-test -- --only compute_dispatch_rounds_up_workgroups`
- **R2** — Creating a Compute Pipeline MUST panic with the message ``compute shader does not declare a workgroup size`` when the Shader declares no Workgroup Size, so a Pipeline never dispatches at a size nobody declared. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R3** — A Dispatch of a grid MUST start `ceil(grid / workgroup_size)` whole Workgroups in each dimension, so every invocation below that rounded-up bound MUST run and no invocation at or past it MUST run: a grid of 130 at 64 invocations per Workgroup runs 192 invocations. *Check:* `cargo run -p backend-test -- --only compute_dispatch_rounds_up_workgroups`, `cargo run -p backend-test -- --only compute_dispatch_indirect`
- **R4** — A Dispatch MUST panic when recorded with the message ``one Dispatch starts at most <n> workgroups per dimension`` when a dimension's rounded-up Workgroup count exceeds the Gpu's maximum grid for that dimension, where `<n>` MUST be that dimension's maximum. *Check:* `cargo run -p backend-test -- --only compute_dispatch_grid_limit_panics`
- **R5** — A Dispatch MUST run its Pipeline's Shader over every cell of the rounded-up grid, and every value that Shader writes through its Descriptors MUST be readable by the host once the recording completes: 256 invocations at 64 per Workgroup MUST leave 256 host-readable elements. *Check:* `cargo run -p backend-test -- --only compute_dispatch_writes_storage_buffer`, `cargo run -p backend-test -- --only compute_uniform_buffer_read`, `cargo run -p backend-test -- --only compute_sampled_image_read`, `cargo run -p backend-test -- --only compute_depth_image_sampled`, `cargo run -p backend-test -- --only compute_storage_image_write`
- **R6** — The indirect form of a Dispatch MUST read one grid from a slice of a Buffer that holds exactly one entry of three 32-bit unsigned values, in order the Workgroup counts of the three dimensions; that Buffer MUST be declared for indirect use and the host MUST write the counts before the command runs; the counts MUST stay inside the largest grid the Gpu reports, and the backend MUST NOT read them on the host, so a grid over that bound MUST reach the Gpu and surface as a Validation Layer defect. *Check:* `cargo run -p backend-test -- --only compute_dispatch_indirect`
- **R7** — An indirect Dispatch MUST fail with an invalid-Buffer error that reports the same Buffer when the slice names no live Buffer, and MUST NOT record the Dispatch. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R8** — Binding a Compute Pipeline MUST fail with an invalid-compute-pipeline error that reports the same handle when that handle names no live Pipeline, and MUST NOT record a bind or a Dispatch. *Check:* `cargo run -p backend-test -- --only compute_bind_invalid_pipeline_errors`
- **R9** — Destroying a Compute Pipeline MUST leave every other live Pipeline dispatching the work its Shader describes. *Check:* `cargo run -p backend-test -- --only compute_pipeline_create_and_destroy`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a compute Shader declaring a Workgroup Size of 64 by 1 by 1 | create the Pipeline and dispatch 130 invocations | the recording is accepted and the grid rounds by 64, the value the Shader declares |
| AC2 | R2 | a compute Shader that declares no Workgroup Size | create the Pipeline | panic: `compute shader does not declare a workgroup size`; no test |
| AC3 | R3 | 256 storage Buffer elements holding a sentinel, 64 invocations per Workgroup | dispatch 130 invocations | elements 0 to 191 hold the value the Shader computed, elements 192 to 255 keep the sentinel |
| AC4 | R4 | a maximum grid of `n` Workgroups on the first dimension | dispatch `n + 1` invocations at 1 per Workgroup | panic: `one Dispatch starts at most <n> workgroups per dimension` |
| AC5 | R5 | a storage Buffer of 256 sentinel elements | dispatch 256 invocations, then read the Buffer on the host | every element equals `index * 7 + 3` |
| AC6 | R6 | an indirect arguments Buffer holding the Workgroup counts 2, 1, 1 | record the indirect Dispatch | 128 invocations run, elements 128 to 255 keep the sentinel |
| AC7 | R7 | an arguments Buffer that was destroyed | record the indirect Dispatch | an invalid-Buffer error reporting that Buffer, and no Dispatch recorded; no test |
| AC8 | R8 | a Compute Pipeline handle that was destroyed | bind it | an invalid-compute-pipeline error reporting that same handle, and nothing bound |
| AC9 | R9 | two live Pipelines over the same Shader, the first destroyed before the second dispatches | dispatch with the second Pipeline | every element equals `index * 7 + 3` |

## Open decisions

- `[NEEDS CLARIFICATION]` — Untested behaviors: the panic when an indirect argument slice is not one entry and its mention that a Buffer of several grids is then sliced once per Dispatch, the absence of any check of a grid the Gpu reads against the maximum grid, the rule that a Bind is the only way to record a Dispatch and stays live across a Barrier, and a second destroy of the same Compute Pipeline handle being ignored. Owner: backend. Blocks: R6.

## Verification

- `cargo run -p backend-test -- --group compute` — R1, R3, R5, R6, R8, R9, AC1, AC3, AC5, AC6, AC8, AC9
- `cargo run -p backend-test -- --only compute_dispatch_grid_limit_panics` — R4, AC4
- `cargo test -p backend --lib vulkan::shaders::tests::merge_keeps_workgroup_size` — R1, AC1
- R2, R7 — reviewer reads `crates/backend/src/vulkan/shaders/compute.rs` and `crates/backend/src/vulkan/api/compute.rs` and records sign-off in the PR.
