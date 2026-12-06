# Resource Table — spec

This spec defines the Resource Table: the bindless set 0 array of sampled Images that shaders read by slot index, and what a read through a Sampler Declaration yields. It does not define Descriptors, the sets above set 0, or the recording that binds the table.

## Intent

A game samples thousands of Images through hundreds of Pipelines. Rebuilding a descriptor set per Pipeline per Image would cost more than the drawing. One array at set 0, addressed by slot index, makes an Image usable from any Pipeline and any recording without a rebind. The set of sampling states is small and fixed, so a read names one by value.

## Non-goals

- It does not define instance opening, Physical Gpu discovery, or the Gpu and its queues.
- It does not define Frames, Deferred Destruction, or when memory is recycled; a slot is only subject to both, as the Frame spec states them.
- It does not define the Sampler Declarations the Gpu pre-creates, or how many of them exist; the device spec does.
- It does not define buffers or Images, their declarations, their layouts, or their destruction.
- It does not define Sync, Sync Points, Submissions, or Command Buffers.
- It does not define how a recording binds the table to a Pipeline, or which call binds it; the command-buffer spec does.
- It does not define copies, barriers, compute, raster, mesh work, acceleration structures, ray traces, the Swapchain, or the Profiler.
- It does not define Descriptors or the bindings a caller writes into the sets above set 0, beyond filling a set the shader skips with an empty layout, and it does not restate their binding rules.
- It does not define how an Image or an Image view is created; a slot serves the color aspect view of its Image.

## Requirements

- **R1** — Set 0 of every Pipeline Layout MUST be the Resource Table, so a shader's own set-0 declaration MUST NOT reach the Pipeline Layout, and a gap between the shader's sets MUST be filled with an empty set layout rather than shift the sets above it. *Check:* `cargo test -p backend --lib vulkan::shaders::tests::set_layouts_fill_missing_sets_with_empty_layouts`, `cargo run -p backend-test -- --only texture_resource_table_returns_the_image_it_names`
- **R2** — A shader MUST declare at most one unbounded binding in set 0 and it MUST be the highest binding index of that set; a second unbounded binding MUST panic with `Set 0 must have at most one unbounded binding` and an unbounded binding below another MUST panic with `Unbounded binding must be the highest binding in set 0`. *Check:* `cargo test -p backend --lib vulkan::shaders::tests::set_layouts_refuse_multiple_unbounded_bindings`, `cargo test -p backend --lib vulkan::shaders::tests::set_layouts_refuse_unbounded_before_other_bindings`
- **R3** — An unbounded binding in a set above 0 MUST panic with `Unbounded bindings are only allowed in set 0, found at set <index>`. *Check:* `cargo test -p backend --lib vulkan::shaders::tests::set_layouts_refuse_unbounded_push_set`
- **R4** — A set-0 binding MUST be flagged partially bound, MUST also be flagged update after bind when it is a sampled image, a combined image sampler, or a storage image, and MUST also be flagged variable descriptor count when it is unbounded; a binding in a set above 0 MUST carry no flag. *Check:* `cargo test -p backend --lib vulkan::shaders::tests::set_layouts_give_set_zero_bindings_bindless_flags`, `cargo test -p backend --lib vulkan::shaders::tests::set_layouts_leave_push_set_bindings_unflagged`
- **R5** — Minting a slot MUST take the lowest free index of the table, so the first slot minted on a fresh Gpu MUST be index 0 and a mint MUST NOT take the index of a live slot. *Check:* `cargo run -p backend-test -- --only texture_resource_table_returns_the_image_it_names`
- **R6** — A slot MUST serve a sampled Image through the color aspect view of that Image: every texel of it, in the shader-read layout, with no filtering and no change to the texels; an update MUST refuse an Image whose format has no color aspect or whose usage does not permit a shader read, with a panic that names the slot and the Image. *Check:* `cargo run -p backend-test -- --only texture_resource_table_returns_the_image_it_names`, `cargo run -p backend-test -- --only texture_slot_refuses_a_wrong_kind_image`
- **R7** — Replacing the Image of a live slot MUST keep the slot's index and MUST serve the replacement Image's texels from the next recording on. *Check:* `cargo run -p backend-test -- --only texture_resource_table_returns_the_image_it_names`
- **R8** — A table change MUST land when the next recording opens, not when the slot is minted or replaced, so earlier Submissions may still be reading the Image a slot held while the table is written, and only destroying a slot MUST wait for the Frame spec's Deferred Destruction. A slot minted or replaced before a recording opens MUST be served to the work that recording holds, with no other call between them. *Check:* `cargo run -p backend-test -- --only texture_resource_table_returns_the_image_it_names`
- **R9** — A slot whose Image is not live MUST make the next recording fail with an invalid-image-handle error carrying that Image's handle, and MUST NOT panic. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]
- **R10** — A Sampler Declaration MUST be a value that names exactly one Sampler the Gpu pre-created, so two identical declarations MUST name the same Sampler, and a read MUST yield what the declaration states: nearest picks the nearest texel and the nearest mip, linear the linearly filtered texel and the nearest mip, trilinear the linearly filtered texel and the linearly blended mip, and anisotropic trilinear with the stated sample count. Repeat MUST be the address mode until another is chosen, and the three address modes MUST be repeat, clamp to edge, and clamp to border. *Check:* `cargo run -p backend-test -- --only compute_sampled_image_read`
- **R11** — A read MUST follow the declaration's address mode and texel filter: repeat MUST wrap a coordinate outside the Image to the opposite edge, clamp to edge MUST hold the nearest edge texel, clamp to border MUST return the border color, and a linear texel filter MUST return the average of the texels the coordinate lies between, within 1 of each channel value. *Check:* `cargo run -p backend-test -- --only compute_sampled_image_read`
- **R12** — Anisotropy MUST be clamped to the maximum the Physical Gpu reports, so a declaration that asks for more samples MUST sample at that maximum, with the filter that declaration names, and MUST NOT fail. *Check:* `no test` — [NEEDS CLARIFICATION: unverified]

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | a shader that declares one sampled image in set 0 and one uniform buffer in set 2 | build the set layouts | three of them: set 1 is empty and set 2 holds the uniform buffer at binding 1 |
| AC2 | R1 | a shader that reads the Resource Table at set 0 | build the Pipeline Layout | its set 0 is the Resource Table, not the declaration the shader makes |
| AC3 | R2 | a shader that declares two unbounded bindings in set 0 | build the set layouts | panic `Set 0 must have at most one unbounded binding` |
| AC4 | R2 | a shader that declares an unbounded binding at set 0 binding 0 and a fixed binding at binding 1 | build the set layouts | panic `Unbounded binding must be the highest binding in set 0` |
| AC5 | R3 | a shader that declares an unbounded binding in set 1 | build the set layouts | panic `Unbounded bindings are only allowed in set 0, found at set 1` |
| AC6 | R4 | a shader that declares a sampled image with 4 elements at set 0 | build the set layouts | element count 4, flagged partially bound and update after bind |
| AC7 | R4 | a shader that declares a sampled image with 2 elements at set 1 | build the set layouts | element count 2, no flag |
| AC8 | R5 | a Gpu just opened, and an Image whose 16 texels are known | mint the first slot, then read array element 0 from a shader | the 16 texels of that Image |
| AC9 | R6 | a live slot naming a 4-channel 8-bit unsigned integer color Image holding 16 known texels | dispatch a shader that fetches all 16 texels through the slot | all 4 channels of all 16 texels equal the uploaded values, unfiltered |
| AC10 | R7 | a live slot and a second Image with different texels | replace the slot's Image, then dispatch a shader that reads array element 0 | the second Image's 16 texels |
| AC11 | R8 | a slot minted after the previous recording was submitted | open the next recording and dispatch | the new Image's texels, with no call between the mint and the dispatch |
| AC12 | R9 | a live slot whose Image was destroyed a Frame ago | open a recording | it fails with an invalid-image-handle error carrying that Image's handle, with no panic; no test exists |
| AC13 | R10 | a declaration of nearest sampling at a texel centre | sample | that texel, each channel exactly |
| AC14 | R10 | a declaration of nearest sampling with repeat, and a coordinate below the left edge of the Image | sample | the texel of the last column |
| AC15 | R10 | a declaration of nearest sampling with repeat, and a coordinate above the right edge | sample | the texel of the first column |
| AC16 | R11 | the same coordinate below the left edge, with a declaration set to clamp to edge, to clamp to border, and to repeat | sample each | the edge texel; `[0, 0, 0, 0]`; the last column |
| AC17 | R11 | a declaration of linear sampling and a coordinate halfway between two texels | sample | the average of the two texels, each channel within 1 |
| AC18 | R12 | a declaration asking for more anisotropy samples than the Physical Gpu reports | sample | the maximum the Gpu reports, with that declaration's filter, and no failure; no test exists |
| AC19 | R6 | a depth-format Image, then a color Image without sampled usage | create a texture over each | each panics naming the Image and the rule it breaks, and the Resource Table keeps the slot it had |

## Open decisions

- `[NEEDS CLARIFICATION]` — Unverified: no test places an Image that was then destroyed in a live slot (R9), asks for more anisotropy than the Physical Gpu reports (R12), or exercises the trilinear and anisotropic declarations at all, so `compute_sampled_image_read` covers only the nearest and linear declarations with repeat, clamp to edge, and clamp to border. Owner: backend. Blocks: R9, R10, R12, AC12, AC18.

## Verification

- `cargo run -p backend-test -- --only texture_resource_table_returns_the_image_it_names` — R1, R5, R6, R7, R8, AC2, AC8–AC11
- `cargo run -p backend-test -- --only texture_slot_refuses_a_wrong_kind_image` — R6, AC19
- `cargo run -p backend-test -- --only compute_sampled_image_read` — R10, R11, AC13–AC17
- `cargo test -p backend --lib vulkan::shaders::tests::set_layouts` — R1, R2, R3, R4, AC1, AC3–AC7
- R9, R12 — reviewer reads the Resource Table and Sampler sources and records sign-off in the PR.
