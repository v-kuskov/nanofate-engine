# Command Buffer recording — spec

This spec defines what one Command Buffer recording does: how it opens, the Submission it is handed to, how it ends, what presenting it requires, and how the Resource Table and Descriptors are bound. It does not define the commands it records, the Syncs it waits on, or the resources it names.

## Intent

The game must get Gpu work to the right queue and know when that work has got to a point it can order later work against. It also needs a recording that cannot leak work it does not want: a frame that is abandoned must change nothing. One recording is one unit of submission, and one Bind is one unit of descriptor state, so the caller pays for each once.

## Non-goals

- It does not define the Vulkan Instance, its declaration, or how Physical Gpus are found.
- It does not define the Gpu, how it opens, or how one queue serves several roles.
- It does not define Frames, their rotation, or Deferred Destruction of the work a recording hands to the Gpu.
- It does not define buffers, images, formats, or their declarations.
- It does not define the Resource Table, its slots, or what a slot holds; it only states when a queued slot update reaches a recording and when a Bind reads the table.
- It does not define Syncs or how the caller numbers their points.
- It does not define copies, their regions, or the layouts they use.
- It does not define Barriers, which pairs are dropped, or the order a batch is applied in.
- It does not define compute pipelines or Dispatches, including what binding an invalid compute pipeline does.
- It does not define raster pipelines, Render Passes, Attachments, Viewports, Scissors, or Draw Calls.
- It does not define mesh pipelines or mesh Draws.
- It does not define Acceleration Structures or the Builds that fill them.
- It does not define Ray Tracing Pipelines, Shader Groups, or Traces.
- It does not define the Swapchain, its Acquired Images, or Swapchain Rebuild, beyond what handing a recording to a present consumes and reports.
- It does not define the Profiler, its Zones, its Samples, or its reports.

## Requirements

- **R1** — A recording MUST belong to exactly one Gpu Queue role: the Main Queue when the caller names none, and the role the caller names otherwise, and every command it records MUST run on that role's queue. *Check:* `cargo run -p backend-test -- --only command_buffer_queue_roles`
- **R2** — Opening a recording MUST apply every Resource Table slot update queued since the last recording opened, so a shader in the new recording reads the Image that slot was last given. *Check:* `cargo run -p backend-test -- --only texture_resource_table_returns_the_image_it_names`
- **R3** — Submitting and presenting MUST each consume the recording, so a recording ends exactly once and the Gpu receives its work once. *Check:* `cargo run -p backend-test -- --only command_buffer_queue_roles`, `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R4** — A recording dropped without being submitted or presented MUST run none of the work it recorded and MUST leave every resource it named holding the contents it had before. *Check:* `cargo run -p backend-test -- --only command_buffer_drop_abandons_work`
- **R5** — A Submission MUST NOT run its recorded work before every Sync Point in its wait list is reached. *Check:* `cargo run -p backend-test -- --only command_buffer_cross_queue_ordering`
- **R6** — A Submission MUST hand back one Sync Point per point it was given to signal, in the order they were given, each carrying the value and Pipeline Stage it signalled, and MUST hand back no point when it signals none. *Check:* `cargo run -p backend-test -- --only command_buffer_submit_signals_points`, `cargo run -p backend-test -- --only command_buffer_cross_queue_ordering`
- **R7** — A Submission MUST signal exactly the value it was given and MUST NOT advance its Sync to a later value. *Check:* `cargo run -p backend-test -- --only command_buffer_submit_signals_points`
- **R8** — Submitting with a wait point or a signal point that names no live Sync MUST fail with the invalid-Sync-handle error carrying that handle and MUST NOT hand the work to the Gpu. *Check:* `cargo run -p backend-test -- --only command_buffer_submit_invalid_sync_errors`
- **R9** — Two Submissions to one Gpu Queue MUST reach the Gpu in the order the caller submitted them. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R10** — Work a recording on another role's queue records MUST be ordered against Main Queue work only through a Sync Point that one Submission signals and the other waits on. *Check:* `cargo run -p backend-test -- --only command_buffer_cross_queue_ordering`
- **R11** — Presenting MUST consume the recording together with the Acquired Image, so the caller MUST record the Barrier into present access first, and a present that reports out of date MUST be an outcome and MUST NOT panic. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R12** — One Bind MUST bind the Resource Table at Set 0 and the Descriptors the caller passes at Set 1, so one Bind serves a table read and a push-descriptor read together. *Check:* `cargo run -p backend-test -- --only texture_resource_table_returns_the_image_it_names`, `cargo run -p backend-test -- --only compute_sampled_image_read`, `cargo run -p backend-test -- --only compute_descriptor_gap_preserves_binding`
- **R13** — The position of a Descriptor in the list a Bind takes MUST be its binding index, and an empty Descriptor MUST leave that index unwritten without moving the entries after it. *Check:* `cargo run -p backend-test -- --only compute_descriptor_gap_preserves_binding`
- **R14** — A Bind MUST validate what it is given before it records: it MUST accept at most 16 Descriptors and MUST panic above that count, and every Descriptor MUST name a live resource, so a dead one MUST fail with the invalid-handle error naming it and MUST record nothing. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a 64 KiB upload Buffer and a 64 KiB download Buffer | record a copy on the Transfer Queue role, then the same copy on the Main Queue role, and submit each | the destination holds the source bytes after each submission |
| AC2 | R2 | a Resource Table slot given one Image, then a second Image | open a recording and have the shader read that slot | all 16 texels, all 4 channels, read the second Image |
| AC3 | R3 | an opened recording holding a Barrier into present access and a copy of an upload Buffer into the Acquired Image | present it | presenting consumes the recording and the image, and every frame reports shown |
| AC4 | R4 | a 64 KiB download Buffer holding `0xab` | record a copy, drop the recording, end a Frame, then record the same copy and submit it | the destination holds `0xab` before the second submission and the source bytes after it |
| AC5 | R5 | a Transfer Queue Submission that copies into a shared Buffer and signals a point at the transfer stage | submit on the Main Queue, wait on that point, and copy out of the shared Buffer | the shared Buffer holds the source bytes and the Main Queue destination holds them too |
| AC6 | R6 | two Syncs with the next points at 2 and 1 | submit signalling both | the Submission holds two points, value 2 then value 1 |
| AC7 | R6 | an opened recording and no Sync to signal | submit | the Submission holds no point |
| AC8 | R7 | a Sync signalled at value 2 by a Submission | ask whether the Sync reached its next point, 3 | not reached |
| AC9 | R8 | a Sync destroyed before use | submit with its point in the wait list | an invalid-Sync-handle error carrying the destroyed Sync |
| AC10 | R8 | a Sync destroyed before use | submit with its point in the signal list | an invalid-Sync-handle error carrying the destroyed Sync |
| AC11 | R9 | one recording that fills a shared Buffer on the Main Queue role, a second that copies out of it | submit both on the Main Queue role with no point between them | the second Submission reads the bytes the first wrote |
| AC12 | R10 | two recordings, one on the Transfer Queue role and one on the Main Queue role, over one shared Buffer | submit the Main Queue recording with the Transfer point in its wait list | the Main Queue work reads what the Transfer Queue work wrote; no other ordering is recorded |
| AC13 | R11 | an Acquired Image copied into, with the Barrier into present access already recorded | keep presenting on a Swapchain the surface outgrew | within 8 attempts a present reports suboptimal or out of date, or the acquire reports the surface outgrew the Swapchain; no present panics |
| AC14 | R12 | a Resource Table entry naming one Image, a compute pipeline that reads the table and writes a storage Buffer | one Bind with only the storage Buffer Descriptor | the storage Buffer holds the 16 texels, 4 channels each, of the Image the table names |
| AC15 | R13 | 64 values in the first Descriptor, an empty second Descriptor, 64 values in the third | Bind, then dispatch one invocation per value | element `i` of the third binding holds `i * 6 + 1` |
| AC16 | R14 | a Bind given 17 Descriptors | bind | a panic carrying `at most 16 descriptors per bind` |
| AC17 | R14 | a Descriptor naming an Image destroyed at the previous Frame border | bind | the invalid-Image-handle error carrying that Image, and no binding recorded |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified: no test submits twice to one Gpu Queue without an intervening point and asserts the order the work ran in, and no test binds 17 Descriptors or a Descriptor whose resource died at the previous Frame border, so R9 and R14 rest on the sources alone. Owner: backend.

## Verification

- `cargo run -p backend-test -- --group command_buffer` — R1, R3, R4, R5, R6, R7, R8, R10, AC1, AC4–AC10, AC12
- `cargo run -p backend-test -- --only command_buffer_queue_roles` — R1, R3, AC1
- `cargo run -p backend-test -- --only command_buffer_submit_signals_points` — R3, R6, R7, AC6, AC7, AC8
- `cargo run -p backend-test -- --only command_buffer_drop_abandons_work` — R4, AC4
- `cargo run -p backend-test -- --only command_buffer_submit_invalid_sync_errors` — R8, AC9, AC10
- `cargo run -p backend-test -- --only command_buffer_cross_queue_ordering` — R5, R6, R10, AC5, AC12
- `cargo run -p backend-test -- --only texture_resource_table_returns_the_image_it_names` — R2, R12, AC2, AC14
- `cargo run -p backend-test -- --only compute_sampled_image_read` — R12
- `cargo run -p backend-test -- --only compute_descriptor_gap_preserves_binding` — R12, R13, AC15
- `cargo run -p backend-test -- --only swapchain_window_survives_resize` — R3, R11, AC3, AC13
- R9, R14 — reviewer reads the command-buffer recording sources and records sign-off in the PR.
