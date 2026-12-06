# Acceleration structures — spec

This spec defines how the backend declares an Acceleration Structure, sizes the Scratch a Build uses, records Builds and updates in a Build Batch, and compacts a finished structure. It does not define Ray Tracing Pipelines, Shader Groups, Traces, or the Shader Binding Table.

## Intent

A Trace walks one structure instead of every primitive, so the structure must be built from the geometry the game owns before any ray runs. The build costs Gpu memory whose size only the driver knows, and working memory the caller allocates, so a caller cannot guess either one: the backend asks the driver and reports both. The same structure is later refitted when geometry moves, or compacted when it has to fit, and a record-time mistake must panic before the Gpu reads a wrong address.

## Non-goals

- It does not define Vulkan Instance opening, Physical Gpu discovery, or opening a Gpu.
- It does not define Gpu Queues or the role a recording is submitted to.
- It does not define Frames or Deferred Destruction, beyond when a handle becomes invalid.
- It does not define Buffer declarations, placements, slices, or Device Addresses.
- It does not define Images, the Resource Table, or Samplers.
- It does not define Sync, Sync Points, or which point a Build completes at.
- It does not define how a Command Buffer opens, records, binds, submits, or presents.
- It does not define copies or the Barriers a caller records around geometry, beyond the ones a Build Batch records itself.
- It does not define compute, raster, mesh, or Swapchain work.
- It does not define the Profiler.
- It does not define Shader Groups, Traces, or the Shader Binding Table a Trace reads, beyond the record offset an Instance names.

## Requirements

- **R1** — A triangle range MUST declare at least one vertex, MUST read indices as `u32` triples whose byte size is a multiple of 12, and MUST NOT accept a vertex stride smaller than one position; the range's primitive count MUST be its index byte size divided by 12. *Check:* `cargo test -p backend --lib acceleration_structure::indices_must_hold_whole_triangles`, `cargo test -p backend --lib acceleration_structure::a_stride_smaller_than_one_position_is_rejected`, `cargo test -p backend --lib acceleration_structure::every_geometry_range_contributes_its_own_primitives`
- **R2** — A position format MUST be one of exactly six: three `f32` (12 bytes, 4-byte aligned), two `f32` (8, 4), three `f16` (6, 2), two `f16` (4, 2), four snorm16 (8, 2), and two snorm16 (4, 2), and a position size MUST be a multiple of its alignment, which MUST be a power of two. *Check:* `cargo test -p backend --lib acceleration_structure::vertex_alignment_divides_one_position`
- **R3** — A box range MUST read at least one 24-byte box, MUST accept a byte stride of at least 24 that is a multiple of 8, and MUST panic with a message that names the rule it broke when the box count is zero or the stride is smaller than one box or not a multiple of 8. *Check:* `cargo test -p backend --lib acceleration_structure::an_aabb_range_needs_a_box`, `cargo test -p backend --lib acceleration_structure::an_aabb_stride_smaller_than_one_box_is_rejected`, `cargo test -p backend --lib acceleration_structure::an_aabb_stride_must_be_a_multiple_of_eight`, `cargo test -p backend --lib acceleration_structure::an_aabb_range_counts_its_own_boxes`
- **R4** — An Instance MUST be exactly 64 bytes and hold three transform rows with the translation in their last column and the fourth row dropped, the instance index in the low 24 bits with the mask above it, the Shader Binding Table record offset with the instance flags above it, and the Device Address of the structure it places; that record offset MUST name the hit Shader Group a hit on the Instance starts, counted from zero for the first hit Shader Group the Pipeline holds; an instance range MUST read whole Instances, and a byte size that is not a multiple of 64 MUST panic. *Check:* `cargo test -p backend --lib acceleration_structure::instance_record_matches_the_gpu_layout`, `cargo test -p backend --lib acceleration_structure::instance_fields_pack_into_their_bits`, `cargo run -p backend-test -- --only ray_tracing_tlas_build_from_instances`
- **R5** — The instance flags MUST be settable independently — no back-face culling, forced opaque, forced transparent, and flipped facing — and MUST pack above the record offset, so setting one MUST NOT disturb the offset or any other flag. *Check:* `cargo test -p backend --lib acceleration_structure::instance_flags_pack_above_the_record_offset`
- **R6** — Geometry Flags MUST be a set of assumptions that combine: claiming nothing, opaque so no any-hit shader runs, and an any-hit shader at most once per primitive; every combination MUST be accepted and MUST reach the Gpu as its own bits. *Check:* `cargo test -p backend --lib acceleration_structure::geometry_flags_reach_the_gpu_as_their_bits`
- **R7** — Creating a structure MUST take its declaration only: the Gpu allocates the storage, the caller names no size, and the handle MUST report both the structure's Device Address and the whole buffer region that holds it. *Check:* `cargo run -p backend-test -- --only ray_tracing_scratch_size_reports_alignment`, `cargo run -p backend-test -- --only ray_tracing_compaction_shrinks_storage`
- **R8** — The backend MUST report the Scratch size a Build and an Update each need in bytes, MUST report nonzero sizes for both, and MUST report an alignment that every Scratch address has and that is a power of two. *Check:* `cargo run -p backend-test -- --only ray_tracing_scratch_size_reports_alignment`
- **R9** — Recording a Build Batch MUST panic with a message that names the required count when an entry's Scratch region holds fewer bytes than that entry needs, and with a message that names the alignment when the Scratch address is not a multiple of the reported Scratch alignment. *Check:* `cargo run -p backend-test -- --only ray_tracing_scratch_size_reports_alignment`
- **R10** — Build Flags MUST combine one speed choice — fast trace, fast build, or low memory — with update permission and compaction permission, MUST accept every combination without rejection, and a declaration that names no Build Flags MUST build with fast trace. *Check:* `cargo test -p backend --lib acceleration_structure::build_flags_reach_the_gpu_as_their_bits`
- **R11** — A Build Batch MUST be the Builds one call records, and the Gpu MUST run them in any order, so a top-level structure MUST NOT read a bottom-level structure the same Build Batch builds, and a caller MUST record that pair as two calls. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R12** — A Build Batch MUST move each structure it writes from acceleration structure read to acceleration structure write and back to read, and MUST NOT move any other buffer: the caller MUST bring every buffer a range reads, and an instance buffer a top-level structure reads, to acceleration structure build read before the call. *Check:* `cargo run -p backend-test -- --only ray_tracing_blas_triangles_build`, `cargo run -p backend-test -- --only ray_tracing_tlas_build_from_instances`
- **R13** — An Update MUST name a declaration that carries update permission, and a declaration without it MUST panic with a message that names that permission. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R14** — An Update MUST refit in place only geometry of the same shape: the same range count, the same primitive count per range, and the same position formats and strides, while the positions and the instance transforms MAY change; after it, the same handle MUST trace the new geometry. *Check:* `cargo run -p backend-test -- --only ray_tracing_build_update_refits`
- **R15** — Compaction MUST be a query, then a copy: the sizes MUST be read only after the submission that wrote them has completed, and each size MUST be usable as the size the target structure is created with. *Check:* `cargo run -p backend-test -- --only ray_tracing_compaction_shrinks_storage`
- **R16** — A compaction target MUST be created from the source with the reported size and the source's structure type, MUST hold fewer bytes than the source after the copy, MUST trace the same hits, and the source MUST stay live until the caller destroys it; only a source whose Build named compaction permission MAY be compacted, and the backend MUST NOT detect a source without it, so not compacting one is the caller's duty. *Check:* `cargo run -p backend-test -- --only ray_tracing_compaction_shrinks_storage`

- **R17** — A Build MUST name the declaration its structure was created from — the same structure type, the same primitive counts per range, and the same Build Flags — because those counts and flags fix the size the structure and its scratch were created with; a Build that names any other declaration MUST panic with a message that names the structure and what differs, and MUST record no Build. *Check:* `cargo run -p backend-test -- --only acceleration_structure_build_mismatch_panics`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | two triangle ranges whose index regions are 300 and 96 bytes | report the primitive count of each range | 25 and 8 |
| AC2 | R1 | an index region of 8 bytes | declare a triangle range | panic naming the multiple of three indices |
| AC3 | R2 | each of the six position formats | compare its size with its alignment | the size is a multiple of the alignment and every alignment is a power of two |
| AC4 | R3 | one box and a stride of 16 | declare a box range | panic naming the missing whole box |
| AC5 | R3 | one box and a stride of 25 | declare a box range | panic naming the multiple of eight bytes |
| AC6 | R4 | an Instance of a translated structure | measure the Instance, then trace two Instances one unit apart | the Instance is 64 bytes and every ray of the frame hits |
| AC7 | R4 | an Instance buffer of 65 bytes | declare an instance range | panic naming the multiple of an Instance; no test |
| AC8 | R4 | a Pipeline of two hit Shader Groups and an Instance whose record offset is 1 | trace | every hit is shaded by the second hit Shader Group; no test |
| AC9 | R5 | a record offset of 7 with flipped facing and forced transparency | read the packed flags word | the low 24 bits hold 7 and both flags sit above bit 23 |
| AC10 | R6 | opaque plus any-hit-once | combine the Geometry Flags | both assumption bits are set |
| AC11 | R7 | a created triangle structure | ask for its Device Address and its storage | the address is a value and the storage is one region of a nonzero size |
| AC12 | R8 | one triangle declaration | report the Build Scratch size, the Update size, and the alignment | both sizes are above zero and the alignment is a power of two |
| AC13 | R9 | a Scratch slice one byte past an aligned address | record a Build | panic naming the required alignment |
| AC14 | R10 | fast build with update and compaction permission | read the Build Flags | the speed bit, the update bit, and the compaction bit are all set |
| AC15 | R11 | one Build Batch holding a bottom-level Build and a top-level Build that reads it | record the batch | the Gpu runs the two in any order, so the top-level structure must be built in a second call; no test |
| AC16 | R12 | a structure whose geometry Buffers reached acceleration structure build read | record a Build, submit it, then trace the structure | the Trace hits the built geometry and the validation layer reports no Barrier error |
| AC17 | R13 | a declaration that carries no update permission | record an Update | panic naming the missing update permission; no test |
| AC18 | R14 | a quad spanning the left half, built with update permission | move the vertices to the right half and record an Update | the left half turns from hit to miss and the right half from miss to hit |
| AC19 | R15 | a source built with compaction permission | record its size into a one-result query, submit, then read the sizes | one size is returned, and the target created from it takes the compaction copy |
| AC20 | R16 | a source built with compaction permission and a target of the reported size | record the compaction copy, then trace both | the target's storage holds fewer bytes than the source's and traces the same hits |
| AC21 | R16 | a source whose Build named no compaction permission | record the compaction copy | the backend records it and detects nothing, so the caller has broken the rule; no test |

| AC22 | R17 | a structure created from a declaration of 2 triangles and fast-trace flags | record a Build that names 1 triangle, then one that names fast-build flags | each panics naming the structure and the differing count or flags, and each Build records nothing |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified: no test declares an empty range list, more than 16 ranges, a range over a Limit the Gpu reports, an instance index or a record offset over 24 bits, a geometry buffer without a Device Address or at an address off its required alignment, or a Scratch region smaller than the reported size, so those panics rest on the sources; the only half of R9 a test exercises is the alignment one, AC13. No test creates a compaction query with zero results or records a source count that differs from it, destroys a structure or a query twice, drives a dead handle through a Build, a copy, a size read or a storage report, or compacts a source built without compaction permission. Owner: backend test suite. Blocks: R4, R9, R13, R16, AC7, AC8, AC17, AC21.

## Verification

- `cargo run -p backend-test -- --group raytracing` — R4, R7, R8, R9, R12, R14, R15, R16, R17, AC6, AC11, AC12, AC13, AC16, AC18, AC19, AC20, AC22 (the group also runs the trace, descriptor and pipeline-declaration tests, which the ray tracing spec covers)
- `cargo run -p backend-test -- --only ray_tracing_scratch_size_reports_alignment` — R7, R8, R9, AC11, AC12, AC13
- `cargo run -p backend-test -- --only ray_tracing_blas_triangles_build` — R7, R12, AC16
- `cargo run -p backend-test -- --only ray_tracing_blas_aabbs_build` — R7, R12, AC16
- `cargo run -p backend-test -- --only acceleration_structure_build_mismatch_panics` — R17, AC22
- `cargo run -p backend-test -- --only ray_tracing_tlas_build_from_instances` — R4, R7, R12, AC6
- `cargo run -p backend-test -- --only ray_tracing_build_update_refits` — R14, AC18
- `cargo run -p backend-test -- --only ray_tracing_compaction_shrinks_storage` — R7, R15, R16, AC11, AC19, AC20
- `cargo test -p backend --lib acceleration_structure` — R1, R2, R3, R4, R5, R6, R10, AC1, AC2, AC3, AC4, AC5, AC6, AC9, AC10, AC11, AC14
- R11, R13 — reviewer reads the Build Batch and Update sources and records sign-off in the PR.
