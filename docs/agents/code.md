# Coding standards

## Rules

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
- No generic error variations like `Error(String)`, all values must be concrete.
- Features go to `feat/<slug>` branch.
- "Quick fixes" are strictly forbidden, always look for proper solution.

## Shaders

- Use `slang`, compile for Vulkan 1.2.
- Slot 0 is always used by bindless texture heap.
- Assume that `slangc` is installed.

## QA

### Rules

- Git history on `master` branch must stay linear, no merge commits.
- Tests for behavior at seam, not for implementation; behavior that isn't verified is wrong by definition unless allowed and commented in code explicitly.
- No test-specific code in implementation, no test-only seams.
- Tests can't be changed unless behavior on seam changed or with explicit instruction; changing test without a reason and explicit user approve is forbidden.

### Blocking issues

- Test coverage, which behavior has tests and which has not. No behavior should be untested.
- Which tests are checking actual behavior? Tests that don't check behavior aren't needed.
- Are test cover expected behavior or just cocnrete implementation? Test should not check concrete implementation.
- Are test changes justified? Test changes are acceptable when behavior was changed, refactor was done, bugs found and fixed.
- Are changes just move or hide something that need to be removed or changed? Never hide code that supposed to be removed or significantly changed behind a facade.

## Enforcement

`make check` runs every check. It must pass.

`ast-grep` reads the rules in `.ast-grep/rules`. The tests in `.ast-grep/rule-tests` prove that each rule matches what it must match.

### Machine-checked

Clippy checks these rules:

- `unsafe_op_in_unsafe_fn` and `undocumented_unsafe_blocks`: keep unsafe operations explicit and state the invariant of each unsafe block.
- `missing_debug_implementations`: every public type implements `Debug`.
- `allow_attributes_without_reason`: each `#[allow]` and each `#[expect]` states a reason.
- `dbg_macro`, and the bans in `clippy.toml`: no `dbg!`, no `std::process::exit`, no `std::mem::forget`. Escape hatches must not reach a committed file.
- `broken_intra_doc_links`: rustdoc links resolve.

ast-grep checks these rules:

- `box-slice` (error): `Box<[T]>` is banned.
- `no-emoji` (error): comments and string literals hold ASCII only.
- `concrete-error-payload`: an error variant does not carry a `String`.
- `test-seam`: `#[cfg(test)]` marks a module named `tests` or `test`, not a function.
- `unwrap-without-message`: `.unwrap()` becomes `.expect` with the reason it cannot fail.

Every ast-grep rule is `error` severity, so `ast-grep scan` exits non-zero on any hit.

### Review-only

A human reviews these rules. No tool checks them:

- Panic policy, allocation rules, type-driven state, and error payload design.
- "No escape hatches" and "no quick fixes".
- Test rules: behavior at the seam, justified test changes.
- Shader constraints: `slang`, Vulkan 1.2, and slot 0 holds the bindless texture heap.

### Dropped checks

Do not rebuild these checks:

- Trait objects. `Box<dyn>` and `Arc<dyn>` are allowed when deliberate. Intent is not checkable.
- Doc comments on non-public items. Reachability is not a syntactic property.
- Git and branch process rules. That work belongs to a git hook, not to a linter.
