# Overview

Dungeon-crawling game.

## Tech stack

Language: Rust
Graphics: Vulkan

## Code style

- Make invalid state non-representable.
- Minimize and isolate state, use functional approach.
- Tests for behavior, not for implementation.
- Do not increase complexity unless asked or necessary.
- Argument order is haskell-like.
- Panic on any error that has no meaningful recovery.
- No comments unless directly asked.

## Domain language

This is a multi-glossary project: `GLOSSARY-MAP.md` at the root lists every context and where its `GLOSSARY.md` lives. Read the map when naming things or reading code; use the context glossary for the crate you are editing. Keep terms consistent with it, and record newly resolved terms there immediately — see the `domain-modeling` skill. A glossary names domain concepts only. Keep code mechanics and generic programming words out of it. Code identifiers do not need to match glossary terms.

Current contexts:

- Backend: `crates/backend/GLOSSARY.md` — Vulkan rendering backend.
- Engine Test: `crates/engine-test/GLOSSARY.md` — graphics integration tests.

## Commands

### Build and test

```bash
cargo build --all
cargo test --all
cargo fmt -all
cargo clippy --workspace --all-targets -- -D warnings
```

### Integration testing

```bash
cargo run -p engine-test
```