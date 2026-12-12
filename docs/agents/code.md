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
- Every error type or value should exist only if carried information makes any difference for client.
- No Box<dyn...> unless it serves purpose of keeping interface instance.
- No escape hatches, it's a sign of horrible design.
- Features go to `feat/<slug>` branch.
- "Quick fixes" are strictly forbidden, always look for proper solution.
- Let harness to decide where worktree must be located.
- All error types must derive thiserror::Error.
- No emojis.
- All work with file system go with `vfs` crate.
- Use `parking_lot` instead of standard synchronization primititves.
- Error types similar to `Error::Fail(String)` is banned to prevent lazy error handling like `Error::Fail(err.to_string())`. Error values must have meaning encoded in types.
- No platform-specific types outside of their isolation layers.

## Shaders

- Use `slang`, compile for Vulkan 1.2.
- Slot 0 is always used by bindless texture heap.
- Assume that `slangc` is installed.

## QA

Check those on every code review.

### Rules

- Tests for behavior at seam, not for implementation; behavior that isn't verified is wrong by definition unless allowed and commented in code explicitly.
- No test-specific code in implementation, no test-only seams.
- Tests can't be changed unless behavior on seam changed or with explicit instruction; changing test without a reason and explicit user approve is forbidden.

### Blocking issues

- Test coverage, which behavior has tests and which has not. No behavior should be untested.
- Which tests are checking actual behavior? Tests that don't check behavior aren't needed.
- Are test cover expected behavior or just cocnrete implementation? Test should not check concrete implementation.
- Are test changes justified? Test changes are acceptable when behavior was changed, refactor was done, bugs found and fixed.
- Are changes just move or hide something that need to be removed or changed? Never hide code that supposed to be removed or significantly changed behind a facade.
