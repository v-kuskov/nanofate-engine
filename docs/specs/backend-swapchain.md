# Swapchain — spec

This spec defines what a Swapchain is built from, what locking an image for a frame yields, what presenting that image reports, and how a Swapchain is rebuilt. It does not define the recording that fills the image, the copies and Barriers it records, the Gpu, or the Vulkan Instance that carries the surface.

## Intent

A window's surface is the only part of the machine that decides how many presentable images exist, what pixels they accept, and how large they are. The game must take one image per frame, fill it, and hand it back, and it must notice the moment the window changes size or the presentation engine falls behind. Leaving that to the game would mean guessing sizes, leaking presentable images, and hanging the presentation engine on a signal nothing sent.

## Non-goals

- It does not define the Vulkan Instance, its declaration, or the native handles a surface comes from.
- It does not define the Gpu or its queues; it only requires that the Main Queue can present to the surface.
- It does not define Frames or Deferred Destruction.
- It does not define buffers, images, formats, or the declarations they are built from.
- It does not define the Resource Table.
- It does not define Syncs or Sync Points.
- It does not define Command Buffers, how a recording opens, ends, or is submitted.
- It does not define copies, their regions, or the layouts they use.
- It does not define compute, raster, or mesh work.
- It does not define Acceleration Structures or ray traces.
- It does not define the Profiler.

## Requirements

- **R1** — A Swapchain request MUST name only the Gpu, so the surface alone decides the size, the format, and the image count, and the built Swapchain MUST report that format and that size. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R2** — A request on a Gpu whose Vulkan Instance carries no native handles MUST fail with the error `No surface present in headless mode` and MUST NOT panic. *Check:* `cargo run -p backend-test -- --only swapchain_requires_surface`
- **R3** — The size MUST be the surface's current extent when the surface reports one and the surface's minimum extent otherwise, MUST be at least the surface's minimum extent in each dimension, and MUST be reported as a one-layer 2D extent of that width and height. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R4** — An extent that is still zero in either dimension after it was raised to the surface's minimum extent MUST fail the request with the error `Surface has zero extent; window is minimized or hidden` and MUST NOT panic. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R5** — The format MUST be a Format the renderer supports that the surface offers, and the built Swapchain MUST report that format. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R6** — Each presentable image MUST be an Image of the Gpu carrying transfer-destination usage, so the caller fills it by copying into it. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R7** — The Swapchain MUST own its presentable images and the Syncs that sequence them: the caller MUST NOT destroy them, and destroying the Swapchain MUST be the only thing that releases them. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R8** — Acquiring MUST lock exactly one presentable image per call and MUST wait for the presentation engine with no timeout, so it does not return early while the surface is valid; it MAY still fail with an error. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R9** — Acquiring MUST report exactly two cases: the locked image, or that the surface no longer matches the Swapchain. The second case MUST NOT be an error, MUST leave no image locked, and MUST lead the caller to a Swapchain Rebuild and a retried frame. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R10** — An Acquired Image MUST expose the Image it locked and MUST be consumed by presenting, so the lock it took ends when the image is presented. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R11** — A Swapchain MUST NOT hand out a second Acquired Image while one is alive, and MUST NOT be destroyed while one is alive, so one presentable image is locked per Swapchain at a time. *Check:* the borrow of the Swapchain makes both fail to compile; reviewer reads `crates/backend/src/vulkan/swapchain.rs` and records sign-off in the PR.
- **R12** — Presenting MUST report one of three outcomes or an error: shown when the image was presented and the Swapchain still matches the surface, suboptimal when the image was presented but the surface no longer matches, and out of date when the image was not presented because the surface no longer matches; every present MUST go to the Main Queue whatever role recorded the work, because the Swapchain was built against that queue family. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R13** — A presentable image that was presented once MUST be acquirable again, and MUST still be in the layout presenting left it, so the caller MUST record the Barrier from present access before it writes the image. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R14** — A surface that no longer exists MUST fail acquiring and presenting with the error `Surface lost`, MUST NOT panic, and MUST NOT be reported as an acquire case or as a present outcome. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R15** — A Swapchain Rebuild MUST be the caller's act: the caller MUST destroy the old Swapchain before asking for a new one, the old Swapchain MUST NOT be given as a predecessor, and a Swapchain MUST NOT resize itself. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R16** — A rebuilt Swapchain over the same surface MUST report the new surface size and MUST report the format the previous one reported. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`
- **R17** — Destroying a Swapchain MUST wait for the Gpu to finish all work in flight before it releases the presentable images and the Swapchain itself, so a Swapchain that was presented into MUST be destructible right after its frame is submitted. *Check:* `cargo run -p backend-test -- --only swapchain_window_survives_resize`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R2 | a headless Gpu | request a Swapchain | error `No surface present in headless mode`, no panic |
| AC2 | R1, R3 | a hidden window of 320×240 | build a Swapchain over it | the reported size is 320×240 with one layer |
| AC3 | R1, R5 | the Swapchain of AC2 | ask for its format | a Format the renderer supports that the surface offers, and the same one the Swapchain built after the first resize of AC8 reports |
| AC4 | R4 | a surface whose minimum extent is 0 in a dimension | request a Swapchain | error `Surface has zero extent; window is minimized or hidden`, no panic |
| AC5 | R6 | the Swapchain and upload Buffer of AC6 | copy the Buffer into an acquired image | the copy is accepted, because the image carries transfer-destination usage |
| AC6 | R12 | the Swapchain of AC2 and an upload Buffer holding a full-screen byte pattern | present four frames, each acquiring an image, copying the Buffer into it, moving it into present access, and presenting | each of the four presents reports shown |
| AC7 | R7, R17 | a Swapchain whose last frame was just presented, with its presentable images never destroyed by the caller | destroy it, then end a Frame | no validation rejection, and the surface accepts a newly built Swapchain |
| AC8 | R9, R12 | the Swapchain of AC2 after four shown frames | resize the window to 640×480, then keep presenting on the old Swapchain | within 8 presents one reports suboptimal or out of date, or one acquire reports that the surface no longer matches |
| AC9 | R10 | the four frames of AC6 | hand each Acquired Image to the present step, then acquire the next one | presenting consumes the image, and the Swapchain is acquirable again for the next frame and destructible after the last |
| AC10 | R11 | a Swapchain with one Acquired Image alive | acquire a second image, or destroy the Swapchain | neither compiles |
| AC11 | R13 | an image the first frame of AC6 presented | a later acquire hands that image out again | the Barrier from present access to transfer write is accepted and the present reports shown |
| AC12 | R14 | a surface that was destroyed under a live Swapchain | acquire, then present | error `Surface lost` in both cases, no panic |
| AC13 | R15, R16 | the Swapchain of AC8, which no longer matches the surface | destroy it and build a new one | the new Swapchain reports 640×480 and the format of AC3 |
| AC14 | R8, R12 | the rebuilt Swapchain of AC13 | present four frames, then resize to 400×300 and repeat AC8 and AC13 | each present reports shown; the second rebuild reports 400×300 and the same format |

## Open decisions

- `[NEEDS CLARIFICATION]` — These behaviors are unverified: the panics a surface that offers no Format the renderer supports, a surface without opaque composite alpha, and a Main Queue that cannot present produce; the image count requested and the present mode chosen, which the Swapchain never reports; the preference order of the format, 8-bit BGRA UNORM in a nonlinear sRGB color space first and then 8-bit RGBA UNORM, which no test reads; a present recorded on another role, which the Main Queue runs; the zero-extent path of R4; and the lost-surface path of R14. Owner: backend maintainer. Blocks: R4, R14, AC4, AC12.

## Verification

- `cargo run -p backend-test -- --group swapchain` — R1, R2, R3, R5, R6, R7, R8, R9, R10, R12, R13, R15, R16, R17, AC1–AC3, AC5–AC9, AC11, AC13, AC14
- `cargo run -p backend-test -- --only swapchain_requires_surface` — R2, AC1
- `cargo run -p backend-test -- --only swapchain_window_survives_resize` — R1, R3, R5, R6, R7, R8, R9, R10, R12, R13, R15, R16, R17, AC2, AC3, AC5–AC9, AC11, AC13, AC14
- R4, R11, R14 and AC4, AC10, AC12 — reviewer reads `crates/backend/src/vulkan/swapchain.rs` and `crates/backend/src/error.rs` and records sign-off in the PR.
