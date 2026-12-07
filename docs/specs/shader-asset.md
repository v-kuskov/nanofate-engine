# Shader asset — spec

This spec defines how one shader source file becomes one stored SPIR-V module, and how that module is read back; it does not define how a shader is authored, how a pipeline is created, or how the module is drawn.

## Intent

The goal is to turn shader source into SPIR-V that Vulkan can consume. The compiler is Slang (`slangc`), assumed on `PATH`, trusted software: with the right arguments it produces a correct module, so this spec does not test the module's contents. The general asset loader checks the asset header; the module bytes are trusted. It covers the identity that selects one module, the arguments the compiler receives, the plumbing that reads the module back, and the payload that the renderer loads. A shader name, a stage, and a set of defines select exactly one module.

## Non-goals

- It does not define shader authoring style, naming, file layout, or the shader language subset an author may use.
- It does not define pipeline creation, descriptor reflection, binding rules, or draw state.
- It does not define the virtual file system, the asset cache, or build orchestration.
- It does not define cache invalidation when a source, an include, or the compiler changes.
- It does not define specialization constants.
- It does not define shader hot reload, a watch mode, or incremental rebuild.
- It does not define includes; the compiler resolves them.
- It does not test the module the compiler produces; the compiler is trusted.
- It does not define the caller's descriptor list or how it stays in sync with the module.
- It does not define the migration of the renderer test shaders to Slang.
- It does not define compression, packing, or streaming of the stored module.

## Requirements

- **R1** — A shader asset MUST be identified by its source name, its shader stage, and its set of defines; two assets that differ in any of the three MUST have different identities. *Check:* `shader::identity_covers_name_stage_and_defines`
- **R2** — The source name in an identity MUST be a valid virtual path whose leading `/` marks the source root, and it MUST NOT contain a drive, a host separator, a parent component, a current-directory component, or an empty component. *Check:* `shader::source_name_rejects_host_paths`
- **R3** — A source name MUST resolve inside the configured source root, and a name that resolves outside it MUST fail. *Check:* `shader::resolution_stays_inside_root`
- **R4** — A missing source file, or a name that is not a regular file, MUST fail with an error that names the source and MUST produce no source. *Check:* `shader::missing_source_fails`
- **R5** — The compiler MUST receive the resolved source path, the stage, the entry point `main`, every define, the Vulkan 1.2 target, optimization level 2, and warnings as errors. *Check:* `slang::compiler_arguments`
- **R6** — The processor MUST read the module from the compiler's standard output. *Check:* `shader::module_comes_from_stdout`
- **R7** — A non-zero compiler exit MUST fail processing, MUST include the compiler's diagnostics in the error, and MUST produce no asset. *Check:* `shader::compile_error_reports_diagnostics`
- **R8** — The stored asset MUST carry the shader stage and the module bytes, and reading MUST return them. *Check:* `assets::shader::round_trip_preserves_stage_and_bytes`
- **R9** — The shader asset type MUST declare the extension `shader`, the type identifier `0f4c026f-e30b-420a-a0de-eec1cf64e698`, and layout version 1. *Check:* `assets::shader::type_identifier_and_version`
- **R10** — The asset MUST support vertex, fragment, task, mesh, compute, ray generation, any hit, closest hit, miss, intersection, and callable stages. *Check:* `assets::shader::every_stage_round_trips`
- **R11** — The stage in the identity and the stage in the stored asset MUST be equal. *Check:* `shader::stored_stage_matches_identity`
- **R12** — The order of the defines MUST NOT change the identity. *Check:* `shader::define_order_does_not_matter`
- **R13** — A define with an empty name MUST be rejected at processing. *Check:* `shader::empty_define_is_rejected`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | one source compiled for two stages, with and without one define | build each identity | four distinct identities, and four distinct stored files |
| AC2 | R2 | five source names, one with each of a drive, a host separator, a parent component, a current-directory component, and an empty component | build the source path | each name is rejected |
| AC3 | R3 | a source name that resolves above the configured root | import | the import fails and names the source |
| AC4 | R4 | a missing file and a directory | import each | each fails and names the source, and no source is produced |
| AC5 | R5 | one identity with two defines | build the compiler arguments | the list holds the source path, the stage, `main`, both defines, the Vulkan 1.2 target, level 2, and warnings as errors |
| AC6 | R6 | one valid source | process | the result is non-empty, and no output file is created next to the source |
| AC7 | R7 | a source with a syntax error | process | processing fails, the error carries the compiler diagnostic, and no asset exists |
| AC8 | R8 | one stage and one module | store, then read | the stage and the bytes equal the input |
| AC9 | R9 | the shader asset type | inspect its declared extension, type identifier, and version | `shader`, `0f4c026f-e30b-420a-a0de-eec1cf64e698`, 1 |
| AC10 | R10 | one asset per stage, eleven stages | store, then read each | eleven assets, each with the matching stage |
| AC11 | R11 | one identity and its asset | store, then read | the stored stage equals the identity stage |
| AC12 | R12 | one define set in two orders | build the identity | both identities are equal |
| AC13 | R13 | one identity with an empty define name | process | processing fails and the error says the define name is empty |

## Open decisions

None.

## Verification

- `cargo test -p assets-pipeline` — R1–R7, R11–R13, AC1–AC7, AC11–AC13; R5 is a unit test of the `slang` module, the rest are integration tests of `tests/shader.rs`
- `cargo test -p assets --test shader` — R8–R10, AC8–AC10
- `cargo test --all` — no other behaviour changed
- `cargo clippy --workspace --all-targets -- -D warnings` — the new code passes the lints
