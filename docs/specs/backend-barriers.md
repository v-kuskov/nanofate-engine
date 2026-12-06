# Barriers — spec

This spec defines the Barrier: one synchronization step that moves a Buffer region or an Image area from the usage it is in to the usage it moves to, and the batch that records several of them in one call. It does not define which usage a caller's own work needs, nor the recorded work that the Barrier orders.

## Intent

A record that writes a resource and a later record that reads it through another Pipeline Stage are ordered by nothing on their own: without a step between them the read sees old bytes, or the write and the read overlap. Hand-written Pipeline Stages, accesses and Image layouts are easy to get wrong, and a wrong one rarely fails loudly, it races or corrupts. Naming the usage before and the usage after is enough for the backend to derive all three, and because pairs that are already synchronized are dropped, a caller can be liberal about naming transitions and still pay one step per batch.

## Non-goals

- It does not define the Vulkan Instance or how Physical Gpus are discovered.
- It does not define opening the Gpu or its queue roles.
- It does not define Frames or Deferred Destruction.
- It does not define Buffer declarations, placements, usages, mapping, or addresses.
- It does not define Image declarations, formats, shapes, or mip chains.
- It does not define the bounds an Image area leaves unset; the images spec owns that default.
- It does not define the Resource Table or Sampler declarations.
- It does not define Syncs, Sync Points, or Submissions.
- It does not define Command Buffer recording or its lifetime.
- It does not define copies or their region rules.
- It does not define compute Pipelines or Dispatches.
- It does not define raster Pipelines, Render Passes, or Draw Calls.
- It does not define mesh Pipelines or mesh draws.
- It does not define Acceleration Structures, Builds, or Compaction.
- It does not define Ray Tracing Pipelines, Traces, or the Shader Binding Table.
- It does not define the Swapchain or presenting.
- It does not define the Profiler or Zones.
- It does not choose the usage a caller needs, and it does not remember the usage a resource is in between records.

## Requirements

- **R1** — A Barrier MUST name exactly one resource side: one byte region of one Buffer, by offset and size, or one area of one Image, by aspect and by ranges of mip levels and array layers. *Check:* `cargo run -p backend-test -- --only barrier_buffer_read_write_transition`, `cargo run -p backend-test -- --only barrier_image_transfer_to_sampled_roundtrip`, `cargo run -p backend-test -- --only image_area_barrier_transitions_one_layer`
- **R2** — The Image usages MUST be exactly these and no other: no usage, sampled read by a fragment shader, sampled read by a compute shader, sampled read by any shader, compute storage read, compute storage write, compute storage read and write, ray tracing storage read, ray tracing storage write, ray tracing storage read and write, color attachment write, color attachment read and write, depth attachment write, depth attachment read, transfer write, transfer read, and present. *Check:* `cargo run -p backend-test -- --only barrier_image_transfer_to_sampled_roundtrip`, `cargo run -p backend-test -- --only barrier_read_read_keeps_contents`, `cargo run -p backend-test -- --only compute_storage_image_write`, `cargo run -p backend-test -- --only render_depth_test_keeps_nearer`, `cargo run -p backend-test -- --only render_load_keeps_previous_contents`, `cargo run -p backend-test -- --only ray_tracing_trace_hit_and_miss`, `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R3** — The Buffer usages MUST be exactly these and no other: no usage, vertex fetch, index fetch, indirect command read, transfer read, transfer write, graphics uniform read, compute uniform read, graphics storage read, compute storage read, compute storage write, compute storage read and write, ray tracing storage read, ray tracing storage write, ray tracing storage read and write, ray query read, build input read, acceleration structure read, and acceleration structure write. *Check:* `cargo run -p backend-test -- --only barrier_buffer_read_write_transition`, `cargo run -p backend-test -- --only profiler_repeated_zone_sums_one_sample`
- **R4** — A usage MUST fix the Pipeline Stage its side of the Barrier waits in and releases to, as follows: transfer usages in the transfer stage; compute storage usages, a sampled compute read and a compute uniform read in the compute stage; a graphics uniform read and a graphics storage read in the vertex and fragment stages together; a sampled fragment read in the fragment stage; a sampled read by any shader in the all-graphics, compute and ray-tracing-shader stages together; color attachment usages in the color-attachment-output stage; a depth attachment write in the early and late fragment-test stages together; a depth attachment read in the early fragment-test stage; ray tracing storage usages in the ray-tracing-shader stage; a ray query read in the compute and fragment stages together; build and structure usages in the acceleration-structure-build stage, and an acceleration structure read in the ray-tracing-shader stage as well; a vertex fetch in the vertex-input stage; an index fetch in the index-input stage; an indirect command read in the draw-indirect stage; and no usage and present in no stage. *Check:* `cargo run -p backend-test -- --only barrier_buffer_read_write_transition`, `cargo run -p backend-test -- --only barrier_image_transfer_to_sampled_roundtrip`
- **R5** — An Image usage MUST fix the layout the Barrier leaves the Image in: undefined for no usage, shader-read-only for sampled reads, general for compute and ray tracing storage usages, color-attachment for color attachment usages, depth-attachment for depth attachment usages, transfer-destination for a transfer write, transfer-source for a transfer read, and present for present. *Check:* `cargo run -p backend-test -- --only barrier_image_transfer_to_sampled_roundtrip`, `cargo run -p backend-test -- --only compute_storage_image_write`, `cargo run -p backend-test -- --only image_area_barrier_transitions_one_layer`, `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R6** — A Barrier MUST order the work recorded before it that uses the before-usage against the work recorded after it that uses the after-usage, and MUST NOT order any other pair of records. *Check:* `cargo run -p backend-test -- --only barrier_buffer_read_write_transition`, `cargo run -p backend-test -- --only barrier_image_transfer_to_sampled_roundtrip`
- **R7** — A pair whose before-usage and after-usage both only read MUST be dropped when it names a Buffer, and MUST be dropped when it names an Image only if both usages leave the same layout; a pair with a write on either side, and a read pair that changes the layout, MUST be recorded. *Check:* `cargo run -p backend-test -- --only barrier_read_read_keeps_contents`, `cargo run -p backend-test -- --only image_area_barrier_transitions_one_layer`
- **R8** — Dropping a pair MUST NOT change the resource contents, MUST NOT return an error, and MUST NOT end the recording, so the work after the batch sees the resource unchanged in the usage it already had. *Check:* `cargo run -p backend-test -- --only barrier_read_read_keeps_contents`
- **R9** — A batch MUST be recorded as one Gpu step whatever its length, MUST NOT be split into one step per entry, and MUST NOT order its entries against one another; every entry MUST be in force for the work recorded after the call and none for the work recorded before it; a batch MUST accept an entry that repeats a Buffer region, because the repeat is a no-op, and MUST panic on an entry that names the same Image subresource range twice, because one call must not chain two layout transitions of it. *Check:* `cargo run -p backend-test -- --only barrier_repeated_image_subresource_panics`, `cargo run -p backend-test -- --only barrier_image_transfer_to_sampled_roundtrip`, `cargo run -p backend-test -- --only render_depth_test_keeps_nearer`
- **R10** — An empty batch, and a batch whose every pair is dropped, MUST succeed and MUST NOT record a step. *Check:* `cargo run -p backend-test -- --only barrier_read_read_keeps_contents`
- **R11** — An Image area MUST name exactly one aspect, either color or depth; there MUST be no stencil aspect. *Check:* `cargo run -p backend-test -- --only copy_depth_image_to_buffer`, `cargo run -p backend-test -- --only render_depth_test_keeps_nearer`
- **R12** — An Image area Barrier MUST apply to every texel of exactly the layers and levels it names, and MUST leave every layer and level outside it untouched. *Check:* `cargo run -p backend-test -- --only image_area_barrier_transitions_one_layer`
- **R13** — A Barrier's resource MUST be checked for liveness only when its pair is recorded: a recorded pair whose Buffer or Image is not live MUST fail with an invalid-buffer-handle or invalid-image-handle error that reports that handle and MUST record none of the batch, while a dropped pair MUST succeed even when its resource is not live. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R14** — A Barrier recorded through a Bind MUST record the same step as one recorded on a bare recording, and the Bind MUST stay in force across it. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a Shared Buffer of 256 u32 and a Dispatch that writes `index * 3 + 1` into each element | record a compute-storage-write to compute-storage-read Barrier over the whole region, then a Dispatch that reads it into a second Buffer | the second Buffer holds `(index * 3 + 1) * 2 + 7` in all 256 elements |
| AC2 | R1 | an 8x4 RGBA8 Image with two layers, layer 0 filled through a transfer write | record an area Barrier over layer 1 only from transfer write to transfer write, then a copy into layer 1 | the readback of both layers is the layer 0 pattern over 128 bytes followed by the layer 1 pattern over 128 bytes |
| AC3 | R2 | an 8x8 RGBA8 storage Image in the no-usage state | record a no-usage to compute-storage-write Barrier, Dispatch into the Image, then a compute-storage-write to transfer-read Barrier and copy it out | the copied texels match the stored reference image at tolerance 0 |
| AC4 | R3 | a download Buffer a first transfer copy filled, and a second copy into it | record a transfer-write to transfer-write Barrier over the whole Buffer region between the two copies | the Barrier records without error and the second copy runs, so both sides name a declared Buffer usage |
| AC5 | R4 | a Shared Buffer of 256 u32 written by a Dispatch through the compute storage write usage | record a compute-storage-write to compute-storage-read Barrier, then the reading Dispatch | the result Buffer holds `(index * 3 + 1) * 2 + 7` in all 256 elements, so the compute stage write had completed before the compute stage read began |
| AC6 | R5 | an 8x8 RGBA8 Image filled by a transfer write | record one batch of transfer-write to sampled-compute-read for it and no-usage to compute-storage-write for a storage Image, then a Dispatch that samples the first Image into the second | all 64 texels, 256 bytes, of the storage Image equal the sampled Image, byte for byte |
| AC7 | R6 | a transfer write into an 8x8 RGBA8 Image | record the transfer-write to sampled-compute-read Barrier, then a Dispatch that samples the Image | the Dispatch reads exactly the bytes the copy wrote, so a missing step would read the Image before the layout and contents were ready |
| AC8 | R7 | an 8x8 sampled Image, already in the sampled compute read usage, and two output Buffers | record a sampled-read to sampled-read Barrier between the two sampling Dispatches | the pair is dropped, both Dispatches run, and both output Buffers hold the same 64 values |
| AC9 | R8 | the same read-to-read pair | record the batch and then the second Dispatch | the recording continues without error and no texel of the Image changed |
| AC10 | R9 | an 8x8 sampled Image and an 8x8 storage Image | record one batch holding the transfer-write to sampled-read pair of the first and the no-usage to compute-storage-write pair of the second, then one Dispatch | both entries are in force for that one Dispatch, which reads the first Image and writes the second |
| AC11 | R10 | one sampled-read to sampled-read pair | record that single-entry batch between two sampling Dispatches | the call succeeds, no step is recorded, and the second Dispatch runs |
| AC12 | R11 | an 8x4 Depth32Float Image | record a depth-aspect Barrier from no usage to transfer write, copy 32 values in, record a transfer-write to transfer-read depth-aspect Barrier, copy out | all 32 Depth32Float values come back unchanged |
| AC13 | R12 | an 8x4 RGBA8 Image with two layers, layer 0 holding a pattern | record an area Barrier over layer 1 and copy a second pattern into layer 1 | every byte of layer 0 still equals the first pattern |
| AC14 | R13 | a Shared Buffer that a Dispatch writes | destroy the Buffer, then record a compute-storage-write to compute-storage-read Barrier over its region | an invalid-buffer-handle error that reports that Buffer and no entry of the batch recorded; no test |
| AC15 | R14 | a Compute Pipeline bound to a Dispatch | record a compute-storage-write to compute-storage-read Barrier through the Bind, then a second Dispatch | the same step is recorded as on a bare recording, the Bind stays in force, and the second Dispatch runs under it; no test |

## Open decisions

- `[NEEDS CLARIFICATION]` — Untested behaviors: the error kind and the record-nothing rule for a recorded pair whose resource is not live, the step a Bind records and whether the Bind stays in force, the read-read drop when the pair names a Buffer region, and the layers and levels an area covers when the counts an unset area leaves to the images spec run from a nonzero base. Owner: backend. Blocks: R7, R13, R14.
- `[NEEDS CLARIFICATION]` — Sixteen of the nineteen Buffer usages have no caller and no test (no usage, vertex fetch, index fetch, indirect command read, transfer read, graphics uniform read, compute uniform read, graphics storage read, compute storage read and write, ray tracing storage read, ray tracing storage write, ray tracing storage read and write, ray query read, build input read, acceleration structure read, acceleration structure write), and six of the seventeen Image usages have none either (sampled fragment read, compute storage read, compute storage read and write, ray tracing storage read, ray tracing storage read and write, depth attachment read). The sets stay as they are, because a mesh-shading engine keeps a vertex-shader fallback and the ray paths need the build-input and ray query accesses, so the mapping of those usages rests on the driver documentation alone. Owner: backend. Blocks: R2, R3.

## Verification

- `cargo run -p backend-test -- --group barrier` — R1, R2, R3, R4, R6, R7, R8, R9, R10, AC1, AC5, AC6, AC7, AC8, AC9, AC10, AC11
- `cargo run -p backend-test -- --only barrier_repeated_image_subresource_panics` — R9, AC9, AC10
- `cargo run -p backend-test -- --only image_area_barrier_transitions_one_layer` — R1, R5, R7, R12, AC2, AC13
- `cargo run -p backend-test -- --only copy_depth_image_to_buffer` — R11, AC12
- `cargo run -p backend-test -- --only compute_storage_image_write` — R2, R5, AC3
- `cargo run -p backend-test -- --only render_depth_test_keeps_nearer` — R2, R9, R11
- `cargo run -p backend-test -- --only render_load_keeps_previous_contents` — R2, R5
- `cargo run -p backend-test -- --only ray_tracing_trace_hit_and_miss` — R2
- `cargo run -p backend-test -- --only swapchain_window_survives_resize` — R2, R5
- `cargo run -p backend-test -- --only profiler_repeated_zone_sums_one_sample` — R3, AC4
- `cargo run -p backend-test -- --group copy` — R11, R12
- R13, R14 — reviewer reads `crates/backend/src/vulkan/api/barrier.rs` and `crates/backend/src/vulkan/api/compute.rs` and records sign-off in the PR.
