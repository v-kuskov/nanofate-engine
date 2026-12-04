# Overview

Dungeon-crawling game.

## Tech stack

Language: Rust
Graphics: Vulkan

## Code style

- Follow rust API guidlines for everything public unless otherwise is ordered.
- Rustdoc according to rust api guidlines on public interface only.
- Make invalid state non-representable.
- Minimize and isolate state, use functional approach.
- Tests for behavior, not for implementation.
- Do not increase complexity unless asked or necessary.
- Panic on programmer's errors or any error that has no meaningful recovery.
- No comments in the code unless directly asked.
- Do not check for errors that can be found by validation layer, unless it's trivial.
- No memory allocations on hot path, unless those are big amounts of memory allcated rarely; no frequent small allocatios.
- Correct path must be easy to follow, user must feel resistance if doing something wrong.
- Encode rules and design requirements with types when it's possible.
- No test-specific code in implementation, test always check actual behavior, not affect it.

### Handles

Use to reference resources, split into hot and cold part. Hot part goes into pool, any amount of cold parts goes into pool map. Usage of dense or sparse pool depends if we need to iterate over it in parallel or not. Dense variations is for iterating. Handle is some sort of weak reference.

- Operations that change internal state of the object or rely on object's existence to success must return errors if handle isn't valid.
- Remove operations or operations that doesn't change internal state can ignore invalid handle.

## Architecture

### Render

- Vulkan is hidden behind `GraphicsDevice`, resources are hidden behind handles.
- All destruction is deferred: a handle goes invalid at the Frame's border, and the Vulkan resource is recycled once the Frame that could still use it has completed.
- Rendering is bindless. Geometry is pulled programmatically, so nothing binds vertex or index buffers.
- All operations are done with dynamically allocated command buffers.
- `SubmitHandle` is used by user to sync GPU work and to CPU work with GPU.

## Domain language

This is a multi-glossary project: `GLOSSARY-MAP.md` at the root lists every context and where its `GLOSSARY.md` lives. Read the map when naming things or reading code; use the context glossary for the crate you are editing. Keep terms consistent with it, and record newly resolved terms there immediately — see the `domain-modeling` skill. A glossary names domain concepts only. Keep code mechanics and generic programming words out of it. Code identifiers do not need to match glossary terms.

Current contexts:

- Backend: `crates/backend/GLOSSARY.md` — Vulkan rendering backend.
- Containers: `crates/containers/GLOSSARY.md` — generational-handle containers.

## Commands

### Build and test

```bash
cargo build --all
cargo test --all
cargo fmt -all
cargo clippy --workspace --all-targets -- -D warnings
```

## References

[Vulkan spec](docs/vulkan/index.md)