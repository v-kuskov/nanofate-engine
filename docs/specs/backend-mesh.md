# Mesh — spec

This spec defines what a Mesh Pipeline declaration names and what a mesh Draw Call covers. It does not define the Render Pass the draw lands in, the Descriptors a Bind pushes, or the Gpu the work runs on.

## Intent

Geometry that a shader assembles on the Gpu needs no vertex Buffers, so the declaration must stop asking for a vertex Shader and the Draw Call must name Workgroups instead of vertices. A Task Shader runs before the Mesh Shader so a whole grid of mesh workgroups can be dropped before it launches any, which is the only culling stage that can skip work rather than discard it. The game must get the Attachment Formats it declares from a Mesh Pipeline, and it must learn a record-time mistake as a panic before a validation layer aborts the process.

## Non-goals

- It does not define Vulkan Instance creation, Physical Gpu enumeration, or Limits.
- It does not define opening a Gpu, its Gpu Queues, or what each queue role serves.
- It does not define Frames, the Frame border, or the general rules of Deferred Destruction.
- It does not define Buffers, their placements, or Buffer slices.
- It does not define Images, Formats, or Attachment extents.
- It does not define the Resource Table, Texture Slots, or Samplers.
- It does not define Sync, Sync Points, Submissions, or queue ordering.
- It does not define Command Buffer recording, submission, or presentation.
- It does not define the Render Pass, what an Attachment declares, or how a pass opens and closes.
- It does not define Barriers, which access kinds pair, or which pairs a Bind records.
- It does not define Viewports, Scissors, Draw Calls over a vertex range, or Draw Calls that read a Gpu-written count of vertices.
- It does not define how Descriptors are pushed, which binding index a slice position takes, or how a gap is recorded.
- It does not define compute Pipelines, Dispatches, or Workgroup rounding for a Dispatch.
- It does not define Acceleration Structures, Ray Tracing Pipelines, Traces, or the Shader Binding Table.
- It does not define the Swapchain, acquiring, or presenting.
- It does not define the Profiler, Zones, Samples, Labels, or Frame Marks.
- It does not define the panics a contradictory declaration raises; the raster spec owns the Attachment Format checks.

## Requirements

- **R1** — A Mesh Pipeline declaration MUST name a Mesh Shader and a Fragment Shader, MUST take a Task Shader only as an option, and MUST create a live Mesh Pipeline from one Mesh Shader whether or not a Task Shader is declared. *Check:* `cargo run -p backend-test -- --only mesh_pipeline_create_and_destroy`
- **R2** — A Mesh Pipeline MUST be compiled with no vertex fetch: it MUST carry no vertex input state and no primitive assembly, so the topology the declaration names MUST NOT apply and its Workgroup Size, output topology, maximum vertices and maximum primitives MUST come from what the Mesh Shader declares. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R3** — A direct mesh Draw Call MUST name its grid in Mesh Shader Workgroups per dimension, MUST run the Mesh Shader once per Workgroup of that grid, and MUST NOT round the counts: a grid of 2 by 2 by 1 MUST run the Mesh Shader 4 times. *Check:* `cargo run -p backend-test -- --only mesh_draw_tasks`
- **R4** — The indirect form of a mesh Draw Call MUST read one entry of 12 bytes per draw, holding three 32-bit unsigned Workgroup counts in dimension order, from the entries the slice's offset and size select, MUST record the slice size divided by 12 draws, and MUST read a Buffer declared for indirect use that the host wrote before the command runs. *Check:* `cargo run -p backend-test -- --only mesh_draw_tasks_indirect`
- **R5** — A mesh Draw Call MUST be recordable only through a Bind that binds the Mesh Pipeline, its push Descriptors and the Resource Table in one call, and that Bind MUST borrow the Render Pass exclusively, so no other recording interleaves and no Draw Call is recordable without it. *Check:* `cargo run -p backend-test -- --only mesh_draw_tasks`, `cargo run -p backend-test -- --only mesh_task_shader_culls`
- **R6** — Binding a Mesh Pipeline MUST fail with an invalid-Mesh-Pipeline error that reports that same handle when the handle names no live Pipeline, and MUST NOT bind a Pipeline, a Descriptor, or the Resource Table. *Check:* `cargo run -p backend-test -- --only mesh_pipeline_create_and_destroy`
- **R7** — Destroying a Mesh Pipeline MUST ignore a handle that is not live, MUST free the Pipeline and its Pipeline Layout through Deferred Destruction, and MUST make the handle name no live Pipeline once the Frame border it was destroyed before is passed, so a later Bind of it fails. *Check:* `cargo run -p backend-test -- --only mesh_pipeline_create_and_destroy`
- **R8** — A Mesh Pipeline MUST render into the Attachment Formats its declaration names, and the tiles its Workgroups emit MUST land where the Workgroup positions put them in the full render area. *Check:* `cargo run -p backend-test -- --only mesh_draw_tasks`, `cargo run -p backend-test -- --only mesh_draw_tasks_indirect`, `cargo run -p backend-test -- --only mesh_task_shader_culls`
- **R9** — A Mesh Pipeline with a Task Shader MUST run that Task Shader once per Workgroup of the recorded grid, MUST run the Mesh Shader only for the workgroups the Task Shader launches, and MUST leave every cell no launched workgroup covers at the value the Render Pass put there: a grid of 2 by 1 by 1 whose first Workgroup launches 1 by 1 by 1 MUST draw one tile and leave the other three quarters at the clear value. *Check:* `cargo run -p backend-test -- --only mesh_task_shader_culls`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | one Mesh Shader and one Fragment Shader | create a Pipeline with a Task Shader and a second one without | both calls return a live Mesh Pipeline and neither fails |
| AC2 | R2 | a Mesh Shader declaring 1 by 1 by 1 Workgroups and triangles of at most 4 vertices and 2 primitives | create the Pipeline and draw 2 by 2 by 1 | four tiles render with no vertex Buffer created for the draw; no test |
| AC3 | R3 | a 64 by 64 render area cleared to opaque black and a Mesh Shader that colors its tile by Workgroup index | draw 2 by 2 by 1 | four tiles render, one red, one green, one blue and one white, and every texel matches the gold `mesh_draw_tasks` Image |
| AC4 | R4 | one indirect entry holding 2, 1, 1 | draw the indirect form over that 12-byte slice | two tiles render, the half no Workgroup covers stays opaque black, and every texel matches the gold `mesh_draw_tasks_indirect` Image |
| AC5 | R5 | a Render Pass over a live Mesh Pipeline | bind that Pipeline and record one mesh Draw Call through that Bind | the Draw Call records under that one binding, with no binding call between the Bind and the draw, and every texel matches the gold `mesh_draw_tasks` Image |
| AC6 | R6 | a Mesh Pipeline handle destroyed and then drained at a Frame border | bind it | an invalid-Mesh-Pipeline error reporting that same handle, and nothing bound |
| AC7 | R7 | two live Mesh Pipelines, both destroyed and drained at a Frame border | bind one of them inside an open Render Pass | an invalid-Mesh-Pipeline error reporting that same handle, and the Render Pass still ends and the recording submits without an abort |
| AC8 | R8 | a Render Pass over one R8G8B8A8Unorm color Attachment, cull off and no depth | draw with the Mesh Pipeline | every emitted tile lands where its Workgroup position puts it in the full 64 by 64 render area, equal to gold `mesh_draw_tasks` |
| AC9 | R9 | a Task Shader that launches 1 by 1 by 1 from its first Workgroup and nothing from its second | draw 2 by 1 by 1 | one tile renders red, the quarter no launched Workgroup covers keeps the opaque black the pass cleared, and every texel matches the gold `mesh_task_shader_culls` Image |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified: no test separates a Mesh Pipeline from a vertex one on the missing vertex fetch and the ignored topology, so R2 and AC2 rest on the sources. No test exercises the other record-time mistakes of this capability either: an indirect mesh Draw Call panics on a slice that is not a whole number of 12-byte entries, fails with an invalid-Buffer error when its entries slice or its count slice names no live Buffer, its counted form runs the entries a Gpu-written count names, and no Workgroup grid is checked against Limits. Owner: backend owner. Blocks: R2, AC2.

## Verification

- `cargo run -p backend-test -- --group mesh` — R1, R3, R4, R5, R8, R9, AC1, AC3, AC4, AC5, AC8, AC9
- `cargo run -p backend-test -- --only mesh_pipeline_create_and_destroy` — R1, R6, R7, AC1, AC6, AC7
- `cargo run -p backend-test -- --only mesh_draw_tasks` — R3, R5, R8, AC3, AC5, AC8
- `cargo run -p backend-test -- --only mesh_draw_tasks_indirect` — R4, R8, AC4, AC8
- `cargo run -p backend-test -- --only mesh_task_shader_culls` — R5, R8, R9, AC5, AC8, AC9
- R2 — reviewer reads the mesh Pipeline creation path and records sign-off in the PR.
