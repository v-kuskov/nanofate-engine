# Frame — spec

This spec defines the Frame: one unit of in-flight Gpu work with its own Deferred Destruction queue and its own recording resources, and the border at which a destroyed handle becomes invalid. Ending a Frame is also where one Frame Mark is reported when the build carries Tracy, so Tracy groups the Gpu work of that Frame. This spec does not define the Gpu, the Gpu Queues, the resources that pass through Deferred Destruction, or the Command Buffers recorded inside a Frame.

## Intent

A game destroys Gpu resources while the Gpu still runs work that reads them. A free at the destroy call would let the Gpu touch freed memory, and a wait at the destroy call would put the host behind the Gpu. A Frame splits the two events: the handle dies at a border the host controls, and the memory dies only after the Gpu passed that border. Two Frames rotate, so the host records the next unit while the Gpu runs the last one.

## Non-goals

- It does not define the Vulkan Instance, Physical Gpu discovery, or Limits.
- It does not define the Gpu, the Gpu Queues, or which role each Gpu Queue serves.
- It does not define buffers, images, or the Resource Table.
- It does not define Syncs, Sync Points, or Pipeline Stages.
- It does not define Command Buffers, their recording lifetime, or what a Submission declares.
- It does not define copies, barriers, compute, raster, mesh work, acceleration structures, or ray traces.
- It does not define the Swapchain, presentation, or what presentation returns.
- It does not define the Profiler or the Frame Mark, beyond that a Frame ends where one is reported.
- It does not define which resource kinds a Deferred Destruction queue holds, or the order it frees them in.
- It does not define any other wait on the Gpu; the only wait it owns is the one opening a Frame performs.
- It does not decide when the caller opens or ends a Frame.

## Requirements

- **R1** — A Gpu MUST have at most one open Frame at a time, so opening a Frame while another is open MUST panic and MUST NOT hand back a Frame. *Check:* `cargo run -p backend-test -- --only frame_second_frame_panics`
- **R2** — Ending a Frame, explicitly or by dropping it, MUST be the Frame border, and that border MUST invalidate every handle whose destruction was queued before it and MUST NOT invalidate any other handle. *Check:* `cargo run -p backend-test -- --only frame_end_invalidates_destroyed_handles`
- **R3** — A destruction MUST only queue its handle: it MUST NOT free memory and MUST NOT invalidate the handle, so every query on a destroyed resource MUST still answer with the value the resource was created with until the Frame border. *Check:* `cargo run -p backend-test -- --only frame_end_invalidates_destroyed_handles`, `cargo run -p backend-test -- --only sync_wait_on_destroyed_sync_errors`
- **R4** — A destruction queued while no Frame is open MUST be drained by the next Frame border. *Check:* `cargo run -p backend-test -- --only frame_end_invalidates_destroyed_handles`
- **R5** — Opening a Frame MUST wait for every Gpu Queue to complete the work that last owned that Frame, then free what that work queued for Deferred Destruction and reset the resources its recordings used, so no in-flight work can touch freed memory. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R6** — A Gpu MUST hold exactly two Frames, so at most two units of Gpu work are in flight and the Frame handed out is never the one the Gpu is executing. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R7** — Frames MUST rotate without a bound: 8 borders in a row MUST each open and end a Frame. *Check:* `cargo run -p backend-test -- --only frame_rotates_many_frames`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a Frame is open | open a second Frame | a panic; no Frame is handed back |
| AC2 | R2 | a Buffer destroyed before the next Frame border | end that Frame, then query its size | an invalid-handle error carrying that Buffer's handle |
| AC3 | R3 | a 256-byte Gpu Buffer destroyed, no Frame ended since | query its size | 256, no error |
| AC4 | R3 | a Sync destroyed before the Frame border | probe its point before the border | the point still reports whether it was reached, no invalid-handle error |
| AC5 | R4 | a Buffer destroyed while no Frame is open | open and end one Frame, then query its size | an invalid-handle error carrying that Buffer's handle |
| AC6 | R5 | a Frame whose previous use has not finished | open that Frame | the open waits for it and then frees what it queued; the run reports no validation error |
| AC7 | R6 | a Gpu that opened | open the next Frame while the Gpu runs the one before it | the Gpu holds two Frames, and the one handed out is not the one the Gpu executes |
| AC8 | R7 | 8 rounds of: create a 256-byte Gpu Buffer, open a Frame, destroy the Buffer, end the Frame | query the Buffer after each border | every round reports the invalid-handle error, and the 8th Frame opens |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified: the suite checks that a second Frame panics but not that the message is `Frame is in use`; the message comes from the code only. Owner: backend. Blocks: R1, AC1.
- `[NEEDS CLARIFICATION]` — Unverified: no suite test asserts that opening a Frame waits for every Gpu Queue before it frees, nor that the frees and the command buffer resets happen only after that wait (R5); none observes the count of two Frames, so every Frame test would pass with one (R6). Owner: backend. Blocks: R5, R6, AC6, AC7.

## Verification

- `cargo run -p backend-test -- --group frame` — R1, R2, R3, R4, R7, AC1–AC3, AC5, AC8
- `cargo run -p backend-test -- --only sync_wait_on_destroyed_sync_errors` — R3, AC4
- R5, R6 — reviewer reads `crates/backend/src/vulkan/frame.rs`, `crates/backend/src/vulkan/deferred_destruction.rs` and the Frame part of `crates/backend/src/vulkan/device.rs` and records sign-off in the PR.
