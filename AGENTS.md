# Overview

Dungeon-crawling game.

## Tech stack

Language: Rust
Graphics: Vulkan

## Domain language

This is a multi-glossary project: `GLOSSARY-MAP.md` at the root lists every context and where its `GLOSSARY.md` lives. Read the map when naming things or reading code; use the context glossary for the crate you are editing. Keep terms consistent with it, and record newly resolved terms there immediately — see the `domain-modeling` skill. A glossary names domain concepts only. Keep code mechanics and generic programming words out of it. Code identifiers do not need to match glossary terms.

Current contexts:

- Async: `crates/async/GLOSSARY.md` — thread-pool executor.
- Backend: `crates/backend/GLOSSARY.md` — Vulkan rendering backend.
- Containers: `crates/containers/GLOSSARY.md` — generational-handle containers.

Communication and documentation must follow `ASD-STE100` standard.

## Project structure

All crates are located in `crates` dir.
- `assets` - asset interface, serialized asset strcutures.
- `asset-pipeline` - transformation from source data into assets.
- `async` - async runtime, execute tasks on thread pool. Every executor has it's own thread pool.
- `backend` - vulkan isolation layer.
- `backend-test` - integration tests for `backend` that need actual working vulkan device.
- `containers` - container types, based on generation handles.
- `packer` - tool to pack data for vfs.
- `vfs` - virtual file system.

## Commands

### Build and test

```bash
cargo build --all
cargo test --all
cargo fmt -all
cargo clippy --workspace --all-targets -- -D warnings
```

### Integration testing

Gpu work is verified by a program, not by `cargo test`:

```bash
cargo run -p backend-test
```

Run it when a change can affect rendering: `backend`, shaders, pipeline and layout declarations, resource usage, barriers, copies, formats. Other changes need only `cargo test --all`.

Every test prints `ok`, `fail` or `aborted`, followed by a summary per device. No suitable device is a failure, not a skip.

- `ok` — the test passed.
- `fail` — an expectation was not met; the message says which.
- `aborted` — the validation layer rejected the work. Always a defect.
- A gold mismatch means the rendering changed. When the change is intended, regenerate the gold images with the scripts in `crates/backend-test/gold`.

`--list`, `--group`, `--filter` and `--only` narrow the run.

## Agent skills

### Issue tracker

Tickets live in the `vkengine` tracker on todo.sr.ht, driven by the `hut` CLI. A ticket file is the subject on line 1, a blank line, then a markdown body — never email headers. See `docs/agents/issue-tracker.md`.

### Triage labels

The five state roles and the two category roles use the same string as the label
name. See `docs/agents/triage-labels.md`.

### Domain docs

Multi-context: `GLOSSARY-MAP.md` at the root points at one `GLOSSARY.md` per crate, and every ADR lives in `docs/adr/`. See `docs/agents/domain.md`.

## References

- [Vulkan spec](docs/vulkan/index.md)
- [Code rules](docs/agents/code.md)
- [Architecture](docs/agents/architecture.md)
