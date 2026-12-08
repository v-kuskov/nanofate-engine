# Overview

Dungeon-crawling game.

## Tech stack

Language: Rust
Graphics: Vulkan

## Code rules

Specs are source of truth for any given system or behavior. Specs, can be modified only if behavior is changing and need explicit user's approval. For any other change write plans directly.

- Follow rust API guidlines for everything public unless otherwise is ordered.
- Rustdoc according to rust api guidlines on public interface only; no other comments unless explicitly asked.
- Minimize and isolate state, use functional approach; make invalid state non-representable.
- Panic on programmer's errors or any error that has no meaningful recovery; do not check for errors that can be verified by validation layer unless check is trivial.
- No memory allocations on hot path, unless those are big amounts of memory allcated rarely; no frequent small allocatios. Frame loop is perforamnce-critical code.
- Correct path must be easy to follow, wrong path must create frictions that guide user to correct path.
- Encode rules and design requirements with types.
- Never trust external data, validate at edge.
- Emoji are strictly banned.
- Every error type or value should exist only if carried information makes any difference for client.
- No Box<dyn...> unless it serves purpose of keeping interface instance.
- No escape hatches, it's a sign of horrible design.
- No generic error values like `Error(String)`, all values must be concrete.

### QA

- Git history must stay linear, no merge commits.
- Tests for behavior at seam, not for implementation; behavior that isn't verified is wrong by definition unless allowed and commented in code explicitly.
- No test-specific code in implementation, no test-only seams.
- Tests can't be changed unless behavior on seam changed or with explicit instruction; changing test without a reason and explicit user approve is forbidden.

### Handles

Use to reference resources, split into hot and cold part. Hot part goes into pool, any amount of cold parts goes into pool map. Usage of dense or sparse pool depends if we need to iterate over it in parallel or not. Dense variations is for iterating. Handle is some sort of weak reference.

- Operations that change internal state of the object or rely on object's existence to success must return errors if handle isn't valid.
- Removals and operations that doesn't change internal state can ignore invalid handle.

### Shaders

- Use `slang`, compile for Vulkan 1.2.
- Slot 0 is always used by bindless texture heap.
- Assume that `slangc` is installed.

## Architecture

### Render

- Vulkan is hidden behind `GraphicsDevice`, resources are hidden behind handles.
- All destruction is deferred: a handle goes invalid at the Frame's border, and the Vulkan resource is recycled once the Frame that could still use it has completed.
- Rendering is bindless. Geometry is pulled programmatically, so nothing binds vertex or index buffers.
- All operations are done with dynamically allocated command buffers.
- `SubmitHandle` is used by user to sync GPU work and to CPU work with GPU.
- It's on user to write correct shaders.
- Vulkan types are local to `backend` crate, can't be exposed outside.

### Serialization

- There are two kinds of data: work data that is iterated upon and finalized data that is for game usage and not for editing.
- Iteration data is serialized in text or DCC format, lossless.
- Final data is always serialized as binary optimized for fast read, and can be lossy.
- All formats must contain a format version.

### Asset pipeline

- Versioning and types are handled by asset system.
- Assume that all external tools engine is using exist in PATH.
- Content is imported into intermediate format, then processed into engine asset by processor.
- Content must implement `Content` trait, processor `ContentPorcessor` and importer `ContentImporter`.

## Domain language

This is a multi-glossary project: `GLOSSARY-MAP.md` at the root lists every context and where its `GLOSSARY.md` lives. Read the map when naming things or reading code; use the context glossary for the crate you are editing. Keep terms consistent with it, and record newly resolved terms there immediately — see the `domain-modeling` skill. A glossary names domain concepts only. Keep code mechanics and generic programming words out of it. Code identifiers do not need to match glossary terms.

Current contexts:

- Async: `crates/async/GLOSSARY.md` — thread-pool executor.
- Backend: `crates/backend/GLOSSARY.md` — Vulkan rendering backend.
- Containers: `crates/containers/GLOSSARY.md` — generational-handle containers.

Communication and documentation must follow `ASD-STE100` standard.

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

## References

- [Vulkan spec](docs/vulkan/index.md)

## Agent skills

### Issue tracker

Tickets live in the `vkengine` tracker on todo.sr.ht, driven by the `hut` CLI. A ticket file is the subject on line 1, a blank line, then a markdown body — never email headers. See `docs/agents/issue-tracker.md`.

### Domain docs

Multi-context: `GLOSSARY-MAP.md` at the root points at one `GLOSSARY.md` per crate, and every ADR lives in `docs/adr/`. See `docs/agents/domain.md`.