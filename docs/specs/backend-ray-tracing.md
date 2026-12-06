# Ray tracing pipelines and traces — spec

This spec defines which Shader Groups a Ray Tracing Pipeline is declared from, what the Pipeline builds its Shader Binding Table from, and what a Trace records. It does not define Acceleration Structures, the Descriptor kinds its shaders read, or how a recording is submitted.

## Intent

A game shades its scene by starting rays from one ray generation Shader over a grid, and every ray must find the group that shades what it hits. The Shader Binding Table is the only thing that maps a ray to a group, and its record order, stride and region alignment come from the Gpu's Limits, so no caller can build it. The Pipeline therefore builds the table from the groups it was declared with and hands each group a stable index, so the caller only names an index and the backend keeps the layout.

## Non-goals

- It does not define Vulkan Instance opening, Physical Gpu discovery, or opening a Gpu.
- It does not define Limits values; the instance and device specs own them.
- It does not define Gpu Queues or the role a recording is submitted to.
- It does not define Frames or Deferred Destruction, beyond when a Pipeline handle becomes invalid.
- It does not define Buffers, their placements, usages, slices, or Device Addresses.
- It does not define Images, Formats, or the Resource Table.
- It does not define Sync, Sync Points, or queue ordering.
- It does not define how a Command Buffer opens, records, binds, submits, or presents.
- It does not define copies.
- It does not define Barriers, the access kinds, or the pairs that are dropped.
- It does not define Descriptor kinds, their binding index, or the count rule of a Bind; the raster, compute and command buffer specs own them, apart from the kinds one Trace reads.
- It does not define compute, raster, mesh, or Swapchain work.
- It does not define Acceleration Structures, Instances, the record offset an Instance names, Geometry, Builds, updates, Scratch, or Compaction.
- It does not define the Profiler, Zones, Samples, or Labels.

## Requirements

- **R1** — A Ray Tracing Pipeline declaration MUST be a list of Shader Groups, each of them one of a ray generation group, a miss group, a hit Shader Group, or a callable group, and creating a Pipeline from a list that holds none MUST panic with ``ray tracing pipeline requires at least one shader group``. *Check:* `cargo run -p backend-test -- --only ray_tracing_pipeline_decl_panics`
- **R2** — A declaration MUST hold at least one ray generation group, and creating a Pipeline from a declaration that holds none MUST panic with ``at least one ray generation shader group``. *Check:* `cargo run -p backend-test -- --only ray_tracing_pipeline_decl_panics`, `cargo test -p backend --lib shaders::raytracing::tests::a_pipeline_without_a_raygen_is_rejected`
- **R3** — A hit Shader Group MUST hold a closest-hit Shader, MAY add an any-hit Shader, and MAY add an intersection Shader; a hit Shader Group that holds an intersection Shader MUST be a procedural hit Shader Group whose boxes only that Shader reports, so the Gpu tests no built-in primitive for it, and a hit Shader Group without one MUST test triangles. *Check:* `cargo run -p backend-test -- --only ray_tracing_blas_aabbs_build`, `cargo run -p backend-test -- --only ray_tracing_blas_triangles_build`, `cargo test -p backend --lib shaders::raytracing::tests::a_hit_group_without_an_intersection_shader_tests_triangles`
- **R4** — The recursion depth of a declaration MUST default to one, creating a Pipeline with a depth of zero MUST panic with ``ray tracing pipeline requires a recursion depth of at least one``, and creating one with a depth above the maximum the Gpu reports MUST panic with ``the Gpu allows a recursion depth of at most <n>``, where `<n>` MUST be that maximum. *Check:* `cargo run -p backend-test -- --only ray_tracing_pipeline_decl_panics`, `cargo test -p backend --lib shaders::raytracing::tests::a_pipeline_declares_a_recursion_depth_of_one`
- **R5** — A recursion depth of one MUST let a Shader that a Trace starts start no further ray, and each added level MUST allow exactly one more level of nested rays. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R6** — A declaration MUST be able to promise that every group of one kind holds its Shader — closest hit, any hit, miss, and intersection — and that the Gpu tests no built-in triangle or box, each promise MUST reach the Gpu as its own flag, and a group that breaks a promise the backend can see MUST be refused when the declaration creates the Pipeline, with a panic that names the promise and the group index, while an interface two Shaders disagree on — a payload or an attribute one writes and another reads — MUST stay the caller's risk, because the host cannot see it. *Check:* `cargo test -p backend --lib shaders::raytracing::tests::pipeline_flags_reach_the_gpu_as_their_bits`
- **R7** — The Shader Binding Table index of a group MUST be the number of earlier groups of the same kind that the declaration holds, so a group that is declared first of its kind MUST have index 0, and that index MUST be the record a Trace names a ray generation group by and a Shader names a miss, hit, or callable group by. *Check:* `cargo test -p backend --lib shaders::raytracing::tests::a_group_index_counts_the_earlier_groups_of_its_kind`, `cargo run -p backend-test -- --only ray_tracing_trace_hit_and_miss`
- **R8** — A Trace that names a ray generation index the Pipeline does not hold MUST panic with ``the Pipeline holds <n> ray generation shader groups``, where `<n>` MUST be the count the Pipeline holds. *Check:* `cargo test -p backend --lib shaders::raytracing::tests::a_raygen_index_beyond_the_pipeline_is_rejected`
- **R9** — Creating a Ray Tracing Pipeline MUST build the Shader Binding Table of that Pipeline, and the caller MUST NOT be able to declare, pass, or read a table. *Check:* `cargo run -p backend-test -- --only ray_tracing_trace_hit_and_miss`, `cargo run -p backend-test -- --only ray_tracing_descriptor_variants_bind_together`
- **R10** — The table MUST hold one record per declared group, ordered by kind as ray generation, then miss, then hit, then callable, and inside one kind by declaration order, and every kind's region MUST start on the region alignment the Gpu reports. *Check:* `cargo test -p backend --lib shaders::raytracing::tests::a_lone_raygen_region_holds_one_aligned_record`, `cargo test -p backend --lib shaders::raytracing::tests::interleaved_groups_pack_into_their_own_region`, `cargo test -p backend --lib shaders::raytracing::tests::every_region_starts_on_the_base_alignment`, `cargo test -p backend --lib shaders::raytracing::tests::two_raygens_share_the_raygen_region`
- **R11** — A record stride MUST be the group handle size the Gpu reports rounded up to the handle alignment it reports, and MUST NOT exceed the maximum stride the Gpu reports, so a stride above that maximum MUST panic with ``the Gpu allows a shader group stride of at most <n> bytes``; the table plus one region alignment MUST leave a Buffer the backend can create, and a larger one MUST panic with ``shader binding table exceeds the largest Gpu Buffer the backend creates``. *Check:* `cargo test -p backend --lib shaders::raytracing::tests::a_lone_raygen_region_holds_one_aligned_record`, `cargo test -p backend --lib shaders::raytracing::tests::every_region_starts_on_the_base_alignment`
- **R12** — A Trace MUST name a grid of three dimensions and MUST start exactly one ray generation Shader invocation for each cell of that grid, so a grid of `x` by `y` by `z` cells MUST run `x * y * z` invocations and none besides; a dimension over the maximum grid the Gpu reports for that dimension MUST panic with ``one Trace starts at most <n> rays per dimension``, where `<n>` MUST be that maximum, and a grid that holds more rays than the maximum ray count the Gpu reports MUST panic with ``one Trace starts at most <n> rays``. *Check:* `cargo run -p backend-test -- --only ray_tracing_blas_triangles_build`, `cargo run -p backend-test -- --only ray_tracing_trace_hit_and_miss`
- **R13** — The indirect form of a Trace MUST read one grid from a Buffer slice that holds exactly three 32-bit unsigned values, in order the three dimensions, which the host MUST write before the command runs; the Buffer MUST have a Device Address, and slicing a Buffer without one MUST panic with a message that names the missing Device Address; the backend MUST NOT check that the slice holds twelve bytes, so a caller MUST give exactly the three values. *Check:* `cargo run -p backend-test -- --only ray_tracing_trace_indirect`
- **R14** — A Trace MUST be recordable only through a Bind, which MUST bind the Ray Tracing Pipeline, its Descriptors and the Resource Table in one call and MUST return a context that records Traces and Barriers. *Check:* `cargo run -p backend-test -- --only ray_tracing_descriptor_variants_bind_together`
- **R15** — One Trace under a Bind MUST be able to read a storage Image, a sampler, a sampled Image, an Acceleration Structure, a uniform Buffer, and a storage Buffer that the same Bind carried. *Check:* `cargo run -p backend-test -- --only ray_tracing_descriptor_variants_bind_together`
- **R16** — Binding a Ray Tracing Pipeline MUST fail with an invalid-ray-tracing-pipeline error that reports the same handle when that handle names no live Pipeline, and MUST NOT record a bind or a Trace. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R17** — A Trace MUST record no Barrier itself: the caller MUST move every Image a Trace writes into the ray-tracing write access with a Barrier before the Trace is recorded. *Check:* `cargo run -p backend-test -- --only ray_tracing_trace_hit_and_miss`, `cargo run -p backend-test -- --only ray_tracing_trace_indirect`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a declaration that names no Shader Group | create the Ray Tracing Pipeline | panic: `ray tracing pipeline requires at least one shader group` |
| AC2 | R2 | a declaration that holds one miss group and no ray generation group | create the Pipeline | panic: `at least one ray generation shader group` |
| AC3 | R3 | a hit Shader Group that names an intersection Shader over a structure of one box | trace | the left half `[255, 255, 0, 255]`, the right half `[0, 0, 255, 255]` |
| AC4 | R4 | a ray generation group, a miss group and a hit Shader Group, and a recursion depth of 0 | create the Pipeline | panic: `ray tracing pipeline requires a recursion depth of at least one` |
| AC5 | R4 | the same three groups and a recursion depth one above the Gpu's maximum | create the Pipeline | panic: `the Gpu allows a recursion depth of at most <n>` |
| AC6 | R4 | a declaration that states no recursion depth | read the depth | 1 |
| AC7 | R5 | a recursion depth of one and a ray generation Shader that names a second ray | trace | no second ray starts, and each added level allows exactly one more; no test |
| AC8 | R6 | the no-null-any-hit promise, the no-null-miss promise and the skip-built-in-primitives promise | read the flags the Pipeline was created with | the no-null-any-hit bit, the no-null-miss bit, the skip-triangles bit and the skip-boxes bit are set, and every other bit is clear |
| AC9 | R7 | groups declared in the order ray generation, hit, miss, hit, callable | ask each group for its index | 0, 0, 0, 1, 0 |
| AC10 | R8 | a Pipeline that holds one ray generation group | trace with ray generation index 1 | panic: `the Pipeline holds 1 ray generation shader groups` |
| AC11 | R9 | a Pipeline of a ray generation group, a miss group and a hit Shader Group, and no table passed by the caller | trace | the Trace runs and every pixel matches the checked-in gold image |
| AC12 | R10 | one ray generation group, 32-byte handles, and a 64-byte region alignment | build the table | stride 32, one record at offset 0, 64 bytes in total |
| AC13 | R10 | the order ray generation, hit, miss, hit, callable, 32-byte handles, and a 64-byte region alignment | build the table | the hit records at 128 and 160, and the miss record at 64 |
| AC14 | R10 | one ray generation group and three hit Shader Groups, 24-byte handles with an 8-byte alignment, and a 64-byte region alignment | build the table | stride 24, the hit records at 64, 88 and 112, every region offset a multiple of 64, 192 bytes in total |
| AC15 | R11 | 24-byte handles with an 8-byte handle alignment and a 64-byte region alignment | build the table | stride 24, a handle size that is already a multiple of the handle alignment, so only the region alignment is exercised; the rounding and both panics are untested |
| AC16 | R12 | a grid of 32 by 32 by 1 over one quad that spans the left half of the scene | trace | 1024 pixels: the left half `[255, 255, 0, 255]`, the right half `[0, 0, 255, 255]` |
| AC17 | R13 | an arguments Buffer holding 32, 16 and 1 | trace indirectly | rows 0 to 15 hold `[255, 255, 0, 255]` in the left half and `[0, 0, 255, 255]` in the right half, rows 16 to 31 hold `[0, 0, 0, 255]` |
| AC18 | R14 | a live Ray Tracing Pipeline and its Descriptors | bind it and record a Trace through that Bind | the Trace records under that one Bind, which also bound the Pipeline's Descriptors and the Resource Table, and it reads what that Bind carried |
| AC19 | R15 | a Bind carrying a storage Image, a nearest sampler, a sampled Image, an Acceleration Structure, a uniform Buffer and a storage Buffer | trace | the left half `[255, 255, 255, 255]`, the right half `[255, 0, 0, 255]` |
| AC20 | R16 | a Ray Tracing Pipeline destroyed and a Frame border passed | bind it, then record a Trace | an invalid-ray-tracing-pipeline error reporting that same handle, and no Trace recorded; no test |
| AC21 | R17 | an Image a Trace writes | record the Trace | the recording holds no Barrier for that Image, so the caller's own Barrier decides the access the Trace writes under; no test |
| AC22 | R6 | a hit group whose any-hit and intersection Shaders are both absent | create a Pipeline that promises no null any-hit Shader, then one that skips the built-in primitives | each panics naming the promise and the group index |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified: no test nests a second ray, so the depth semantics of R5 rest on the sources and on the documented meaning of the depth. The same goes for every record-time panic and caller duty this spec states beyond the ones a test names: a direct Trace over the maximum grid or over the maximum ray count, the stride rounding and the maximum stride and table size panics, an arguments Buffer without a Device Address and one that holds fewer or more than twelve bytes, a second Trace or a Barrier through one Bind, a Bind of a handle that is not live, destroying a Pipeline twice, and an interface two Shaders disagree on, which stays the caller's risk. Owner: backend test suite. Blocks: R5, R11, R12, R13, R14, R16, AC7, AC15, AC20, AC21.

## Verification

- `cargo run -p backend-test -- --group raytracing` — R1, R2, R3, R4, R6, R7, R9, R12, R13, R14, R15, R17, AC1, AC2, AC3, AC4, AC5, AC6, AC8, AC9, AC10, AC11, AC16, AC17, AC18, AC19 (the group also runs the build, update and compaction tests, which the acceleration structures spec covers)
- `cargo run -p backend-test -- --only ray_tracing_pipeline_decl_panics` — R1, R2, R4, AC1, AC2, AC4, AC5
- `cargo run -p backend-test -- --only ray_tracing_pipeline_refuses_a_broken_promise` — R6, AC22
- `cargo run -p backend-test -- --only ray_tracing_trace_hit_and_miss` — R7, R9, R12, R17, AC11
- `cargo run -p backend-test -- --only ray_tracing_blas_triangles_build` — R3, R12, AC16
- `cargo run -p backend-test -- --only ray_tracing_blas_aabbs_build` — R3, AC3
- `cargo run -p backend-test -- --only ray_tracing_trace_indirect` — R13, R17, AC17
- `cargo run -p backend-test -- --only ray_tracing_descriptor_variants_bind_together` — R9, R14, R15, AC18, AC19
- `cargo test -p backend --lib shaders::raytracing::tests` — R2, R3, R4, R6, R7, R8, R10, R11, AC2, AC6, AC8, AC9, AC10, AC12, AC13, AC14, AC15
- R5, R16 — reviewer reads the declaration, trace and bind sources and records sign-off in the PR, covering AC7 and AC20.
