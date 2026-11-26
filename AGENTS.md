# Dungeon crawling game

Use Rust programming language, Vulkan for rendering.

## Rules

- Make invalid state non-representable.
- Minimize and isolate state, use functional approach.
- Tests for behavior, not for implementation.
- Argument order is haskell-like.

## Build

```bash
cargo build --all
cargo test --all
cargo fmt -all
cargo clippy --workspace --all-targets -- -D warnings
```

### Integration testing

When engine code is changed:
```bash
cargo run -p engine-test
```