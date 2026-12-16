# Overview

Vulkan-based game engine.

## Tech stack

- Main language: Rust
- Script language: Lua 5.5
- Graphics: Vulkan

## Domain language

This is a multi-glossary project: `GLOSSARY-MAP.md` at the root lists every context and where its `GLOSSARY.md` lives. Read the map when naming things or reading code; use the context glossary for the crate you are editing. Keep terms consistent with it, and record newly resolved terms there immediately — see the `domain-modeling` skill. A glossary names domain concepts only. Keep code mechanics and generic programming words out of it. Code identifiers do not need to match glossary terms.

Current contexts:

- Assets: `crates/assets/GLOSSARY.md` — the Bundle, the Debug Bundle, and the access a reader has to it.
- Assets Pipeline: `crates/assets-pipeline/GLOSSARY.md` — the Cooker, Cook Mode, and the content import and processing.
- Async: `crates/async/GLOSSARY.md` — thread-pool executor.
- Backend: `crates/backend/GLOSSARY.md` — Vulkan rendering backend.
- Containers: `crates/containers/GLOSSARY.md` — generational-handle containers.
- VFS: `crates/vfs/GLOSSARY.md` — virtual file system.

Communication and documentation must follow `ASD-STE100` standard.

## Project structure

All crates are located in `crates` dir.
- `assets` - asset interface, serialized asset structures.
- `assets-pipeline` - transformation from source data into assets.
- `async` - async runtime, execute tasks on thread pool. Every executor has it's own thread pool.
- `backend` - vulkan managment layer.
- `backend-test` - integration tests for `backend` that need actual working vulkan device.
- `containers` - container types, based on generation handles.
- `cook` - the cook tool: a library and a command line program that cooks a project, prints what its Bundles hold, reports their Bundle Defects, and watches the project.
- `vfs` - virtual file system.

### Rules

- No merge commits are allowed, history must be linear.
- Linter and formatter written for `lua 5.4` works with `lua 5.5` and we have `global` banned.

### TLA

Keep TLA+ proofs under `docs/tla/<crate>/<behavior>/`. Use it as an extra stage when you verify the code. Do not create new proofs, user will request it directly. Keep unapproved proofs under `.scratch`.

## Commands

### Build and test

The `Makefile` holds every command. Run the targets, not the tools.

```bash
make lint               # fast loop: ast-grep rules, about a second
make check              # the gate: format check, clippy, ast-grep, tests that need no device
make check-all          # the gate, then the ignored tests of the suites
make build              # the gate, then build every crate
make test               # unit tests and doctests
make test-cargo         # each file under crates/*/tests/, one binary at a time
make test-optional      # the #[ignore] tests of those suites; slow by design
make test-backend       # the GPU suite; needs a Vulkan device
make integration-tests  # every integration suite: test-cargo, test-optional, then test-backend
make format             # rewrite formatting
```

`make lint` reports ast-grep `warning` findings without failing. `make check` fails on any rust warning, any ast-grep `error` finding, and any failing test.

`integration-tests` is where a new suite goes: one more dependency on that target. `make check` depends on `test-cargo` only, so the gate never needs a device. CI runs `make check-all`.

### Adding a crate

Cargo warns when a new `Cargo.toml` lacks `[lints] workspace = true`. Add it, or the crate skips the lint policy. A library also needs `#![warn(missing_docs)]` at its crate root. Tests under `crates/<crate>/tests/` need no Makefile edit.

### Licence

The project is under `GPL-3.0-or-later`. Every manifest declares it in `license`, and every `.rs` file opens with `// SPDX-License-Identifier: GPL-3.0-or-later`. The `spdx-header` rule fails the gate when a source file lacks that line.

### Hooks

`make hooks` points git at `.githooks`. Run it once per clone. `pre-commit` runs the format check and every ast-grep rule. `--no-verify` skips it.

### Backend test output

Gpu work is verified by a program, not by `cargo test`. Run it when a change can affect rendering: `backend`, shaders, pipeline and layout declarations, resource usage, barriers, copies, formats. Other changes need only `make test`.

Each test prints its name when it starts, then `ok`, `fail`, `aborted` or `timeout`, then a summary per device. No suitable device is a failure, not a skip.

- `ok` — the test passed.
- `fail` — an expectation was not met; the message says which.
- `aborted` — the validation layer rejected the work. Always a defect.
- `timeout` — the test ran longer than ten seconds. A thread that waits inside Vulkan cannot be stopped, so its process ends and the test names itself.
- A gold mismatch means the rendering changed. When the change is intended, regenerate the gold images with the scripts in `crates/backend-test/gold`.

`--list`, `--group`, `--filter` and `--only` narrow the run.

## Agent skills

### Issue tracker

Tickets are GitHub issues on `v-kuskov/nanofate-engine`, driven by the `gh` CLI.
The repository is private, so only the owner files and reads them. See
`docs/agents/issue-tracker.md`.

### Triage labels

The five state roles and the two category roles use the same string as the label
name. Every label exists on the repository already. See
`docs/agents/triage-labels.md`.

### Domain docs

Multi-context: `GLOSSARY-MAP.md` at the root points at one `GLOSSARY.md` per crate, and every ADR lives in `docs/adr/`. See `docs/agents/domain.md`.

## References

- [Vulkan spec](docs/vulkan/index.md)
- [Architecture](docs/agents/architecture.md)
- [Rust coding standards](docs/agents/code.md)
- [Clippy policy](docs/agents/clippy.md)
- [Lua coding standards](docs/agents/lua.md)