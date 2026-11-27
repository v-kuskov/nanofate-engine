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