# Gpu — spec

This spec defines what a Gpu is: how it opens on one Physical Gpu, which queues it offers, how it reports failure, and which Samplers it holds. It does not define the Vulkan Instance, the Frame, or any resource a Gpu owns.

## Intent

The game records every piece of Gpu work through one object, and that object is the only place where driver failure becomes either an error or a panic. A caller has to know which of the two to expect before it writes the call, and has to get identical results on a machine with one queue and on one with three. The Samplers work the same way: the set is fixed when the Gpu opens, so recording a Descriptor never creates driver state and never fails for want of a Sampler.

## Non-goals

- It does not define how a Vulkan Instance is declared, opened, or reports debug output, nor how Physical Gpus are discovered, filtered and ordered.
- It does not define what the Limits contain or how they are read from a Physical Gpu.
- It does not define Frames, Deferred Destruction, or when a destroyed handle goes invalid.
- It does not define Buffers, Images, or the Resource Table.
- It does not define what a Sampler Declaration's texel filter and address mode yield when a read samples an Image.
- It does not define Syncs, Sync Points, or how a caller numbers them.
- It does not define Command Buffers, recordings, Submissions, presentation, or the order work on two roles runs in.
- It does not define copies, Barriers, compute, raster, mesh, Acceleration Structures, or ray traces.
- It does not define the Swapchain or the Profiler.

## Requirements

- **R1** — A Gpu MUST report the Limits of the Physical Gpu it opened on, and MUST NOT report any other Limits. *Check:* `cargo run -p backend-test -- --only device_limits_match_physical`
- **R2** — A Gpu MUST offer three queue roles — Main, Transfer and Compute — and MUST run, to completion, the work a recording submitted to each role declares. *Check:* `cargo run -p backend-test -- --only command_buffer_queue_roles`
- **R3** — A Gpu MUST open between one and three Gpu Queues, MUST give the Main role the first, and MUST serve the Transfer and Compute roles from the queues it opened when the Physical Gpu offers fewer of them, so a shared queue MUST run those roles' Submissions in the order they were submitted and MUST NOT refuse either. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R4** — Every failure MUST report a kind of its own and MUST carry the data that identifies it: a host type-size misuse MUST carry both the Buffer size and the type size, and an invalid handle MUST carry that handle. *Check:* `cargo run -p backend-test -- --only buffer_map_type_size_mismatch`, `cargo run -p backend-test -- --only buffer_invalid_handle_errors`
- **R5** — An operation that needs its resource to exist MUST report the invalid-handle kind of that resource, carrying the same handle, and MUST NOT do the work: a size query, a map, an unmap, a Device Address request, a bind of a Pipeline, a wait on a Sync Point, and a probe of a Sync Point. *Check:* `cargo run -p backend-test -- --only buffer_invalid_handle_errors`, `cargo run -p backend-test -- --only compute_bind_invalid_pipeline_errors`, `cargo run -p backend-test -- --only render_bind_invalid_pipeline_errors`, `cargo run -p backend-test -- --only sync_wait_on_destroyed_sync_errors`
- **R6** — A removal MUST ignore a handle that names no live resource and MUST NOT panic, so removing the same handle twice MUST NOT fail. *Check:* `cargo run -p backend-test -- --only buffer_invalid_handle_errors`
- **R7** — A declaration or recording that breaks a rule of the API MUST panic and MUST NOT return an error, and a request a valid declaration can still fail on MUST return an error and MUST NOT panic. *Check:* `cargo run -p backend-test -- --only buffer_zero_size_panics`, `cargo run -p backend-test -- --only buffer_without_usage_panics`, `cargo run -p backend-test -- --only buffer_map_type_size_mismatch`
- **R8** — A lost Gpu and a Vulkan result the backend does not map MUST panic, with `Gpu lost: no recovery` and a message that begins `Unexpected Vulkan error: ` respectively, and an out-of-date result that reaches the backend outside the Swapchain flow MUST panic with `Out-of-date must be handled by the swapchain flow`; the Swapchain spec owns what presentation returns. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R9** — A Sampler Declaration MUST name a Sampler the Gpu created when it opened, so recording a Descriptor that carries one MUST NOT create a Sampler and MUST NOT fail for want of one. *Check:* `cargo run -p backend-test -- --only compute_sampled_image_read`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a Gpu opened on a Physical Gpu | read the Gpu's Limits | every field equals the Limits the Physical Gpu reports |
| AC2 | R2 | one copy on Transfer, one Dispatch on Compute, one copy on Main | submit each role and wait for its point | each effect is visible from the host: the copied pattern, then the dispatched value 1 |
| AC3 | R3 | a Physical Gpu that offers one queue for graphics, transfer and compute | submit on Transfer, Compute, then Main | all three Submissions run in that order and none is refused |
| AC4 | R4 | an upload Buffer of 4 bytes declared storage | map it as a 64-bit value, then as a 32-bit value | the first reports the host type-size kind carrying buffer size 4 and type size 8, the second succeeds |
| AC5 | R5 | a Buffer destroyed and a Frame pumped | size query, map, unmap, Device Address request | each reports the invalid-buffer kind carrying that handle |
| AC6 | R5 | a Compute Pipeline destroyed and a Frame pumped | bind it with no Descriptors | the invalid-compute-pipeline kind carrying that handle, and nothing binds |
| AC7 | R5 | a raster Pipeline destroyed and a Frame pumped | bind it inside an open Render Pass | the invalid-graphics-pipeline kind carrying that handle, and no Draw Call records |
| AC8 | R5 | a Sync destroyed and a Frame pumped | wait on its point, then probe it | both report the invalid-sync kind carrying that Sync's handle |
| AC9 | R6 | a Buffer handle removed twice | remove it the second time | no panic and no error |
| AC10 | R7 | a Buffer declaration of zero bytes, a Gpu Buffer of 64 bytes with no usage, and an upload Buffer of 64 bytes | create each | the zero-byte and the usage-less declarations panic, the upload Buffer returns a live handle |
| AC11 | R8 | a Gpu that reports it is lost | any call that maps its result | panic with `Gpu lost: no recovery` |
| AC12 | R8 | a Vulkan call outside the Swapchain flow that reports out-of-date | map its result | panic with `Out-of-date must be handled by the swapchain flow` |
| AC13 | R9 | Descriptors naming nearest, linear, nearest with repeat, nearest with edge clamp, nearest with border clamp | bind them on a Compute Pipeline and submit the Dispatch | recording reports no error and the Dispatch runs, so every declaration resolved to a Sampler the Gpu already held |

## Open decisions

- `[NEEDS CLARIFICATION: unverified]` — No test covers these Gpu subjects: how many Samplers open creates (36 — 2 texel filters × 2 mip filters × 3 address modes, with the 5 anisotropy choices only under a linear texel filter and none under a nearest one; this spec owns that number, the Resource Table spec owns what a declaration yields), which roles share one Gpu Queue on a machine with fewer than three, a driver that rejects an enabled extension or feature, a surface, Frame or Sampler that cannot be created, the panic `Physical Gpu supporting graphics, transfer and compute`, the memory-shortage, driver-rejection and Shader-reflection error kinds, and a lost Gpu or an unmapped Vulkan result (R3, R8). Owner: backend maintainer. Blocks: R3, AC3, and the unexercised halves of R4, R8.

## Verification

- `cargo run -p backend-test -- --only device_limits_match_physical` — R1, AC1
- `cargo run -p backend-test -- --only command_buffer_queue_roles` — R2, AC2
- `cargo run -p backend-test -- --only buffer_map_type_size_mismatch` — R4, R7, AC4
- `cargo run -p backend-test -- --only buffer_invalid_handle_errors` — R4, R5, R6, AC5, AC9
- `cargo run -p backend-test -- --only compute_bind_invalid_pipeline_errors` — R5, AC6
- `cargo run -p backend-test -- --only render_bind_invalid_pipeline_errors` — R5, AC7
- `cargo run -p backend-test -- --only sync_wait_on_destroyed_sync_errors` — R5, AC8
- `cargo run -p backend-test -- --only buffer_zero_size_panics` — R7, AC10
- `cargo run -p backend-test -- --only buffer_without_usage_panics` — R7, AC10
- `cargo run -p backend-test -- --only compute_sampled_image_read` — R9, AC13
- R3, R8 — reviewer reads `crates/backend/src/vulkan/device.rs` and `crates/backend/src/error.rs` and records sign-off in the PR.
