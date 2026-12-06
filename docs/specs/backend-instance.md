# Vulkan Instance and Physical Gpu — spec

This spec defines how a Vulkan Instance is declared, created and used to enumerate Physical Gpus, and what each Physical Gpu reports before a Gpu is opened from it. It does not define the Gpu, its queues, or any resource the Gpu holds.

## Intent

The game must find the graphics processor it draws on and learn what work that processor accepts before it records any. Enumeration reduces the machine to a small ordered listing of Gpus the backend can draw on, so opening one is a choice the caller makes without knowing Vulkan rules. The Limits a Physical Gpu reports are the numbers every later declaration and submission is held to.

## Non-goals

- It does not define the Gpu, the Gpu Queues, or the Samplers the Gpu pre-creates.
- It does not define Frames, Deferred Destruction, or Command Buffers.
- It does not define Buffers, Images, Formats, or the Resource Table.
- It does not define Sync, Sync Points, Submissions, or Barriers.
- It does not define copies, compute, raster, mesh, Acceleration Structures, or ray traces.
- It does not define the Swapchain or its rebuild, beyond the no-surface error a headless Vulkan Instance produces.
- It does not define the Profiler.
- It does not define how later code enforces a Limit; it defines only what the Limits report.

## Requirements

- **R1** — Creating a Vulkan Instance MUST load the Vulkan loader and MUST request Vulkan 1.3; when the loader or an entry point the backend needs is missing it MUST fail with an error whose text begins `Vulkan loading failed:`, when the driver provides no Vulkan 1.3 it MUST fail with the error `Incompatible driver`, and neither failure MUST panic. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R2** — Enumeration MUST list a Physical Gpu only when all of these hold: one Gpu Queue offers graphics, transfer and compute at the same time, the kind is discrete or integrated, the mesh shader extension is present with the mesh shader and task shader features, and the deferred host operations, acceleration structure, ray tracing pipeline and ray query extensions are present with the acceleration structure, ray tracing pipeline and ray query features. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R3** — A Vulkan Instance declaration without native handles MUST open a Vulkan Instance that still enumerates Physical Gpus, and the Gpu opened from it MUST have no surface. *Check:* `cargo run -p backend-test -- --only swapchain_requires_surface`
- **R4** — The kind of a Physical Gpu MUST be discrete when the driver reports a discrete processor and integrated when the driver reports an integrated processor, and the listing MUST place every discrete Gpu before every integrated Gpu. *Check:* `cargo run -p backend-test -- --only physical_devices_prefer_discrete`
- **R5** — The listing MUST contain the Physical Gpu the caller opened a Gpu from, and MUST print the same name for it. *Check:* `cargo run -p backend-test -- --only physical_devices_found`
- **R6** — A Physical Gpu MUST print the name the driver reports for it, and that text MUST NOT be empty. *Check:* `cargo run -p backend-test -- --only physical_device_reports_info`
- **R7** — A Physical Gpu MUST report the highest anisotropy the driver supports for a sampled read, and that value MUST be at least 1.0. *Check:* `cargo run -p backend-test -- --only physical_device_reports_info`
- **R8** — A Physical Gpu MUST report, as its Limits, the values the driver reports for it when the Vulkan Instance enumerates it, and MUST NOT clamp or derive one. *Check:* `cargo run -p backend-test -- --only device_limits_match_physical`
- **R9** — Limits MUST report, in bytes, the alignment of a copy offset, of a copy row pitch, of a host write, of a uniform buffer offset, of a storage buffer offset, of a texel buffer offset, and, when the Gpu has ray tracing, of a scratch address; each of the six buffer and image alignments MUST be a power of two, and the scratch alignment MUST be a power of two when the Gpu has ray tracing and 0 when it does not. *Check:* `cargo run -p backend-test -- --only physical_device_reports_info`
- **R10** — Limits MUST report a largest Buffer size of more than 0 bytes, the largest range one uniform buffer Descriptor and one storage buffer Descriptor covers, every dimension of the largest dispatch grid as more than 0 workgroups, every dimension of the largest workgroup size as more than 0 invocations, the most invocations one workgroup holds, and the most color Attachments one Render Pass takes; and, for ray tracing, the most Geometry one Acceleration Structure holds, the most Instances one top-level Acceleration Structure holds, the most primitives one Geometry holds, the most rays one Trace starts, the deepest a Trace nests, the most bytes one Shader Binding Table record stride covers, the bytes and the alignment one Shader Group handle takes, the alignment a Shader Binding Table region starts on, and the most bytes one hit attribute holds, every one of which MUST be 0 on a Gpu without ray tracing. *Check:* `cargo run -p backend-test -- --only physical_device_reports_info`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | no Vulkan loader on the host | create a Vulkan Instance | error whose text begins `Vulkan loading failed:`, no panic |
| AC2 | R1 | a driver that provides Vulkan 1.2 only | create a Vulkan Instance | error with the text `Incompatible driver`, no panic |
| AC3 | R2 | a Gpu whose Gpu Queues are graphics-only, transfer-only and compute-only | enumerate | that Gpu is not listed |
| AC4 | R2 | a Gpu that reports the mesh shader feature without the task shader feature | enumerate | that Gpu is not listed |
| AC5 | R3 | a declaration without native handles | request a Swapchain on the Gpu opened from it | the no-surface error, and no Swapchain |
| AC6 | R4 | one discrete and one integrated Gpu | enumerate | the discrete Gpu listed before the integrated one |
| AC7 | R5 | the Physical Gpu a Gpu was opened from | enumerate | the listing holds that Gpu and prints the same name |
| AC8 | R6 | any listed Physical Gpu | print its info | non-empty text |
| AC9 | R7 | any listed Physical Gpu | ask the highest anisotropy | at least 1.0 |
| AC10 | R8 | a listed Physical Gpu | read its Limits and the Limits of a Gpu opened on it | equal in every field, so the Gpu reports the Physical Gpu's values and not its own |
| AC11 | R9 | any listed Physical Gpu | read the six buffer and image alignments and the scratch alignment | each of the six a power of two, and the scratch alignment a power of two on a Gpu with ray tracing and 0 on one without; the without-ray-tracing half has no test |
| AC12 | R10 | any listed Physical Gpu | read the largest Buffer size, the Descriptor ranges, the grid, the workgroup size and invocation count, the color Attachment count, and every ray tracing limit | more than 0 bytes and every grid and workgroup dimension more than 0; the Descriptor ranges, the invocation count, every ray tracing limit and its 0 report on a Gpu without ray tracing have no test |

## Open decisions

- `[NEEDS CLARIFICATION]` — The kind of a Physical Gpu has a third shape for a processor the backend does not open, and enumeration never lists it: the listing is discrete or integrated only (R4). The variant stays for now and is dead code; deleting it is a code change, not a spec change.
- `[NEEDS CLARIFICATION: unverified]` — No test covers these instance subjects: the loader and Vulkan 1.3 failures and their error texts (R1); the extension set creation enables — physical-device-properties 2, the surface extension, every window-system extension the display requires, and debug utils only under debug reporting; the validation layer being requested whether or not debug reporting is on, the `Vulkan layer VK_LAYER_KHRONOS_validation is not available` warning, and synchronization validation as its only feature; the one debug messenger, its severities, message types and the `VK:Validation:`, `VK:Performance` and `VK` log targets; the `********** FATAL VULKAN ERROR **********` panic text and that a warning, an info or a performance message does not panic; the panics on a missing native handle and on a display platform no window-system extension covers; an empty listing with no error when no Physical Gpu passes R2; a Vulkan error when the driver cannot enumerate; the printed name being exactly the name the driver reports; the highest anisotropy being read from the driver rather than derived; a Limits value being clamped or derived rather than taken as the driver reports it; the Descriptor ranges, the workgroup invocation count, and every ray tracing limit of R10, together with the 0 report of R9 and R10 on a Gpu without ray tracing; and the driver's own order among Physical Gpus of one kind. Owner: backend owner. Blocks: R1, R2 and the unexercised halves of R6, R7, R8.

## Verification

- `cargo run -p backend-test -- --group instance` — R4, R5, R6, R7, R8, R9, R10, AC6–AC12
- `cargo run -p backend-test -- --only physical_devices_found` — R5, AC7
- `cargo run -p backend-test -- --only physical_device_reports_info` — R6, R7, R9, R10, AC8, AC9, AC11, AC12
- `cargo run -p backend-test -- --only physical_devices_prefer_discrete` — R4, AC6
- `cargo run -p backend-test -- --only device_limits_match_physical` — R8, AC10
- `cargo run -p backend-test -- --only swapchain_requires_surface` — R3, AC5
- R1, R2 — reviewer reads `crates/backend/src/vulkan/instance.rs` and `crates/backend/src/error.rs` and records sign-off in the PR.
