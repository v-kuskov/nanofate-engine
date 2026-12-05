# backend-test

Integration suite for the `backend` crate. It opens the real Vulkan device and exercises the
public surface: discovery, frames, buffers, images, sync, command buffers, copies, barriers,
compute, raster, mesh and ray tracing.

The suite is headless. The Vulkan Instance is created without native handles, so `surface()` is
`None` and there is no window and no present path. The swapchain contract the suite covers is the
headless one: `create_swapchain` must report `BackendError::NoSurface`. One test,
`swapchain::swapchain_window_survives_resize`, is the exception: it opens a hidden winit window,
creates its own windowed Instance and Graphics Device, presents frames, and resizes the window to
force the Swapchain to regenerate.

The Instance enables the Vulkan validation layer and its synchronization validation feature. It
does not enable the separate `VK_LAYER_KHRONOS_synchronization2` layer: that layer is a Vulkan 1.2
compatibility layer and faults when the Instance enables a platform surface extension.

## Running

```powershell
cargo run -p backend-test
```

No arguments runs the parent: it opens the Instance with validation enabled, enumerates the
suitable physical Gpus, prints a `***** <device> *****` banner per device, and runs every test on
every device in its own child process. The run ends with

```
***** summary *****
<total> tests on <devices> device(s): <ok> ok, <fail> failed, <aborted> aborted
```

| Flag | Effect |
|---|---|
| `--list` | print `group::name` for every test and exit |
| `--filter <substring>` | keep only the tests whose name or group contains the substring |
| `--group <group>` | keep only the tests of one group, e.g. `--group render` |
| `--only <name>` | run exactly one test in this process, as the child does |
| `--device <index>` | pick the physical Gpu by index, default `0` |
| `--no-isolate` | run the whole suite in this process instead of one child per test |

Exit codes: `0` every test passed, `1` a test failed, a test aborted, or no suitable device was
found, `2` a test failed in child mode.

## Isolation

The backend installs a Vulkan debug messenger that panics on a validation error. A panic cannot
unwind across the C boundary of the messenger callback, so the process aborts. That is why
isolation is the default: one child per test, and a crash costs one test.

The parent classifies each child by exit code. `0` is `ok`, `2` is `fail` (the child caught a
panic), anything else is `aborted`. A child's stdout and stderr are inherited, so the validation
layer's message for an aborted test is visible in the run's output, directly under the
`***** <device> *****` banner.

`--no-isolate` runs the suite in one process. It is faster and keeps working state across tests,
but the first validation error kills the run. The windowed swapchain test needs the default
isolation: winit allows one Event Loop per process, and `--no-isolate` would open one per Gpu.

## Gold images

The gold images live at `data/gold/<test>.png`, RGBA8, and are the single source of truth for the
expected pixels. Each area's ImageMagick commands live in `crates/backend-test/gold/<area>.ps1`;
regenerate from the project root with

```powershell
pwsh crates/backend-test/gold/render.ps1
```

A gold comparison reads `data/gold/<test>.png`, compares per channel against the rendered bytes
within the test's tolerance, and on a mismatch writes the rendered bytes to
`.scratch/backend-test/<test>.actual.png` and panics with the number of differing pixels, the
largest channel difference and the first three differing pixels.

Render targets for gold tests are `Format::R8G8B8A8Unorm`, whose byte order matches PNG. Patterns
are pixel-aligned so the fill rule cannot matter: no MSAA, no antialiasing, no dithered blends.

## Layout

| Path | Contents |
|---|---|
| `src/main.rs` | CLI, device loop, isolation, reporting |
| `src/framework.rs` | `Test`, the registry accessor, panic capture, selection |
| `src/context.rs` | `Ctx`: the Gpu a test runs on and its upload/download/submit helpers |
| `src/gold.rs` | PNG decode, gold comparison, actual-image dump |
| `src/shaders/` | the shaderc helper and the GLSL sources of every area |
| `src/tests/` | the registry and one module per area |

Each area owns its `src/tests/<area>.rs`, its shaders in `src/shaders/<area>.rs` and its gold
script. The registry in `src/tests/mod.rs` is written once and names every test.
