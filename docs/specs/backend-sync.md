# Sync — spec

This spec defines the timeline a caller numbers to order Gpu work and to make the host wait on it. It does not define Command Buffers, what a Submission records, the Gpu Queues, or how Deferred Destruction frees memory.

## Intent

Work runs on several Gpu Queues and the host runs ahead of the Gpu. The caller needs one cheap, reusable marker per unit of work, so it can order work it has not submitted yet and wait only for what it depends on. A Sync is that marker: a timeline the caller numbers, so reaching a point is a comparison of values rather than a new object per wait.

## Non-goals

- It does not define Vulkan Instance opening or Physical Gpu discovery.
- It does not define the Gpu, its queues, or which role each queue serves.
- It does not define Frames, or how Deferred Destruction frees memory. It only states when a destroyed Sync stops being usable.
- It does not define buffers, images, or the Resource Table.
- It does not define Command Buffers or presentation, or what a Submission declares, signals, and hands back; the Command Buffer recording spec owns those.
- It does not define copies, barriers, compute, raster, mesh work, acceleration structures, or ray traces.
- It does not define the Swapchain or what presentation returns.
- It does not define the Profiler.

## Requirements

- **R1** — A Sync MUST start its timeline at value 0, so the first point of a fresh Sync MUST report reached before any Submission signals that Sync. *Check:* `cargo run -p backend-test -- --only sync_first_point_is_reached`, `cargo run -p backend-test -- --only sync_signal_and_wait`
- **R2** — A point MUST name one Sync, one 64-bit value, and one Pipeline Stage, and the first point of a Sync MUST name value 0. *Check:* `cargo run -p backend-test -- --only sync_first_point_is_reached`
- **R3** — A Pipeline Stage MUST be one of 16 choices: every command, transfer, compute shader, task shader, mesh shader, every graphics stage, ray tracing shader, acceleration structure build, vertex shader, fragment shader, vertex input, index input, draw indirect, color attachment output, early fragment tests, late fragment tests. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R4** — Advancing a point MUST add exactly 1 to its value and MUST keep its Sync and its Pipeline Stage; naming a stage on a point MUST keep the value and MUST change only the stage. *Check:* `cargo run -p backend-test -- --only sync_point_values_advance`, `cargo run -p backend-test -- --only sync_first_point_is_reached`
- **R5** — A point MUST be reached once a Submission signals its Sync at that value or a higher one, so signalling a later point of a Sync MUST also reach every earlier point of the same Sync, and MUST NOT reach a later point of it. *Check:* `cargo run -p backend-test -- --only sync_signal_and_wait`, `cargo run -p backend-test -- --only sync_point_values_advance`, `cargo run -p backend-test -- --only command_buffer_submit_signals_points`
- **R6** — A reach query MUST return without waiting for the Gpu, MUST report not reached for a point whose value no Submission has signalled, and MUST report reached again for every later query once it reported reached. *Check:* `cargo run -p backend-test -- --only sync_first_point_is_reached`, `cargo run -p backend-test -- --only sync_point_values_advance`, `cargo run -p backend-test -- --only sync_signal_and_wait`
- **R7** — A host wait on a point MUST return only after the Gpu reached that point, MUST wait on the value of the point and MUST NOT depend on the Pipeline Stage the point names, and MUST have seen the work of the Submission that signalled it complete when it returns. *Check:* `cargo run -p backend-test -- --only sync_signal_and_wait`, `cargo run -p backend-test -- --only sync_point_values_advance`, `cargo run -p backend-test -- --only command_buffer_cross_queue_ordering`
- **R8** — A destroyed Sync MUST stay live and usable until the Frame that could use it completes, and after that Frame every reach query and every host wait on its points MUST fail with an invalid-Sync-handle error carrying its handle. *Check:* `cargo run -p backend-test -- --only sync_wait_on_destroyed_sync_errors`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a Sync just created | query its first point | reached |
| AC2 | R2 | the first point of a Sync | read its value | 0 |
| AC3 | R3 | a point of a Sync | name each of the 16 Pipeline Stage choices on it | every choice is accepted, and the point keeps its Sync and its value |
| AC4 | R4 | the first point of a Sync | advance it | value 1 |
| AC5 | R4 | the point of value 1 | advance it again | value 2 |
| AC6 | R4 | the point of value 1 | name the transfer stage on it, then advance it | value 1 after the stage is named, value 2 after it is advanced |
| AC7 | R5 | a Submission signals value 1 of a Sync | query values 0 and 1 | both reached |
| AC8 | R5 | a Submission signals value 1 of a Sync | query value 2 of that Sync | not reached |
| AC9 | R6 | a live Sync, nothing submitted | query value 1 | not reached, no block |
| AC10 | R7 | a copy on the Main Queue, a Submission signalling value 1 | host wait on value 1 | returns, and the copied bytes are in the destination |
| AC11 | R7 | a point named at the transfer stage, a Submission signalling it | host wait on that point | returns, and the Sync reports value 1 and value 0 both reached |
| AC12 | R8 | a live Sync with a point of value 1 | destroy it, then query the point before a Frame ends | not reached, no error |
| AC13 | R8 | the same destroyed Sync | query the point, then host-wait on it after a Frame ended | invalid-Sync-handle error carrying its handle, both times |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified: no test asserts the Pipeline Stage a fresh point names, that a host wait has no timeout, so a point nothing signals blocks the waiting thread until the thread ends, that destroying a Sync that names no live Sync is ignored, that a Sync's timeline is one 64-bit counter, or that creating a Sync the driver refuses returns the mapped error instead of panicking. Owner: backend.

## Verification

- `cargo run -p backend-test -- --group sync` — R1, R2, R4, R5, R6, R7, R8, AC1, AC2, AC4–AC13
- `cargo run -p backend-test -- --only command_buffer_submit_signals_points` — R5
- `cargo run -p backend-test -- --only command_buffer_cross_queue_ordering` — R7, AC10
- R3 — reviewer reads the Sync sources and records sign-off in the PR.
