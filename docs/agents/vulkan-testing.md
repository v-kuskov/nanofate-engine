# Vulkan testing on this machine

Reference for writing `cargo test` Vulkan tests instead of the `engine-test` integration binary.
Measured 2026-12, driver set as noted. Numbers are for guidance, not contracts.

## Devices available

| Device | Type | `EXT_mesh_shader` | `KHR_push_descriptor` | Backend device creation |
|---|---|---|---|---|
| NVIDIA RTX 3060 Laptop (1.4.329) | DISCRETE | yes | yes | ok |
| Intel UHD Graphics (1.3.227) | INTEGRATED | **no** | yes | fails `ERROR_EXTENSION_NOT_PRESENT` |
| lavapipe / llvmpipe 26.3.1 (1.4.363) | **CPU** | yes | yes | ok |
| SwiftShader (Chrome/Edge/VS Code bundles, 1.3.0) | CPU | no | no | fails |

Consequence: `engine-test` currently runs on the NVIDIA device only. Intel is dropped by the filter in
`crates/backend/src/vulkan/instance.rs:256-282`; SwiftShader cannot create a device at all.

## lavapipe (CPU device)

Install is two files, no admin, no registry:

1. Download `mesa3d-<ver>-release-msvc.7z` from `github.com/pal1000/mesa-dist-win`.
   Use the **msvc** build — the mingw build needs `libLLVM-23.dll`, `libsystre-0.dll`,
   `libwinpthread-1.dll`, and its archive gets quarantined by Defender.
2. Extract `x64/vulkan_lvp.dll` and `x64/lvp_icd.x86_64.json` next to each other.

Select devices with `VK_ICD_FILENAMES` (semicolon separated, overrides the driver-store ICDs):

```powershell
$env:VK_ICD_FILENAMES="C:\WINDOWS\System32\DriverStore\FileRepository\nvmii.inf_amd64_*\nv-vk64.json;" +
  "C:\WINDOWS\System32\DriverStore\FileRepository\iigd_dch.inf_amd64_*\igvk64.json;" +
  "C:\tools\lavapipe\lvp_icd.x86_64.json"
```

All three devices then enumerate in one process; tests pick by `device_name` or `device_type`.
Unset the variable to get the hardware devices only.

## Selecting the CPU device without shell setup

Verified mechanisms (and dead ends):

| Mechanism | Works |
|---|---|
| `VK_ICD_FILENAMES` in the shell | yes |
| `.cargo/config.toml` `[env]` | yes — cargo injects it into the test binary |
| `std::env::set_var` in-process before the first Vulkan call | yes — the loader reads env at init |
| manifest next to the `.exe` | no — the loader does not scan the app dir for drivers |
| `HKCU\SOFTWARE\Khronos\Vulkan\Drivers` | no — the loader reads `HKLM` only |
| `HKLM\SOFTWARE\Khronos\Vulkan\Drivers` | yes, but needs admin and is a system change |

`[env]` in `.cargo/config.toml`, with `force = false` so a real shell variable still wins:

```toml
[env]
VK_ICD_FILENAMES = { value = "tools/lavapipe/lvp_icd.x86_64.json", force = false }
```

The value is machine specific, so it only belongs in the repo if the lavapipe binaries sit at a fixed,
gitignored path. To use hardware and CPU devices in one run, list all three manifests
(driver-store `nv-vk64.json`, `igvk64.json`, lavapipe).

In-process `set_var` must run before any `Entry::load`, is process-global (one binary = one driver
set), and is `unsafe` plus racy under parallel tests — it needs a single-threaded init point, and it
hides a global the tests depend on.

Loading an ICD directly, bypassing the loader, is not possible with stock `ash`: lavapipe exports
`vk_icdGetInstanceProcAddr`, not `vkGetInstanceProcAddr`, so `Entry::load_from` fails.

lavapipe capability notes: one queue family (`GRAPHICS|COMPUTE|TRANSFER` x2 queues),
`maxMeshOutputVertices=256`, `maxPushDescriptors=32`, timestamps valid.
It has a **single memory heap and type**, all `DEVICE_LOCAL|HOST_VISIBLE|HOST_COHERENT|HOST_CACHED` —
staging and memory-type-selection bugs will not surface there.

## Cost

| | lavapipe | RTX 3060 |
|---|---|---|
| instance + device setup | ~110 ms (~200 ms with validation layer) | ~180 ms |
| 1 GiB `vkCmdFillBuffer` | 90 ms | 94 ms |
| 1000 tiny submit + fence wait | 19 ms | 47 ms |
| 4 threads, own instance+device, 1 GiB each | 477 ms wall, ~2.7x throughput | 812 ms wall, no throughput gain |

Parallel tests are safe and worth it, but scaling is bounded by the device, not the harness.
GPU-bound work does not parallelize; overlapping CPU-side work (shader compile, validation,
setup) does. Start at `--test-threads=2..4`. `LP_NUM_THREADS` had no measurable effect.

## Blockers in the current code

1. `Instance::devices()` hard-codes the policy (discrete/integrated **and** mesh shaders) —
   `crates/backend/src/vulkan/instance.rs:256-282`. A CPU device never reaches a test.
2. `create_device` unconditionally enables `EXT_mesh_shader` and `KHR_push_descriptor` —
   `crates/backend/src/vulkan/device.rs:159-202`. Mesh capability must be a device requirement,
   not an assumption.
3. Validation ERROR panics inside the debug callback — `crates/backend/src/vulkan/instance.rs:317-344`.
   A panic cannot cross FFI, so the process aborts: one bad test kills the whole test binary and
   every parallel sibling. Tests need a recording sink instead of a panic.
4. `Instance`/`Device` are `!Send` (raw window handles, `#[allow(clippy::arc_with_non_send_sync)]`) —
   `crates/backend/src/vulkan/instance.rs:24-30`. One instance cannot be shared across test threads,
   so each test pays setup. Making them `Send`/`Sync` is a design decision worth taking.
5. No global backend state: everything lives in per-`Device` mutexes, command pools are keyed by
   `ThreadId` (`crates/backend/src/vulkan/command_buffer.rs:70-84`). Parallel device use is safe.

The serialization in `engine-test` (`crates/engine-test/src/graphics/mod.rs:26-45`: one shared
device, plus the `TEST_NAME` global) is harness design, not a Vulkan constraint.

## Unverified

Mesh-shader pipelines executing on lavapipe: feature/extension/queue/memory compatibility is
confirmed, but the tree did not build, so no real pipeline ran there. Image comparisons should use
tolerance and assume bit-exactness only within one driver build.
