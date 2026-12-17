# Coding standards

## Coding

- Rustdoc according to rust api guidlines on public interface only; no other comments unless explicitly asked.
- Panic on programmer's errors or any error that has no meaningful recovery; do not check for errors that can be verified by validation layer unless check is trivial.
- No memory allocations on hot path, unless those are big amounts of memory allcated rarely; no frequent small allocatios. Frame loop is perforamnce-critical code.
- No `Box<dyn...>` unless it serves purpose of keeping interface instance.
- No `Box<[]>`, use `Vec` instead.
- Follow rust API guidlines for everything public unless otherwise is ordered.
- Pass `Arc<T>` by value as function argument, by refernce as `self`.
- Constructor can't modify it's arguments.
- Line deleted worth more than line added; always look for ways to reduce amount of code without sacrificing functionality or readability.

## Design

- Minimize and isolate state, use functional approach; make invalid state non-representable.
- Correct path must be easy to follow, wrong path must create frictions that guide user to correct path.
- Encode rules and design requirements with types.
- Never trust external data, validate at edge.
- Every error type or value should exist only if carried information makes any difference for client.
- No escape hatches, it's a sign of horrible design.

## Workflow

- Features go to `feat/<slug>` branch.
- "Quick fixes" are strictly forbidden, always look for proper solution.

## Limitations

- No emojis.
- Use `parking_lot` instead of standard synchronization primititves.
- Error types similar to `Error::Fail(String)` is banned to prevent lazy error handling like `Error::Fail(err.to_string())`. Error values must have meaning encoded in types.
- Do not change enviroment: no changing current directory, no changes in enviroment variables or similar.
- All error types must derive `thiserror::Error`.
- All work with file system go with `vfs` crate.
- Single unit test can't run for more than 1 seconds. Generate optional integration test or split into different tests.

## QA

- Tests for behavior at seam, not for implementation; behavior that isn't verified is wrong by definition unless allowed and commented in code explicitly.
- Tests can't be changed unless behavior on seam changed or with explicit instruction; changing test without a reason and explicit user approve is forbidden.
- All observable behavior must be tested. Implementation-aware tests or tests without behavior are not allowed.
- All test changes must be justified. Changes that make tests to pass by changing them for concrete implementation, changes that turn tests off or delete them without deleting behavior are not allowed.
- Changes that just move or hide complexity or undesired features are not allowed. If some part of the code need to be removed then it must be removed and/or replaced with better code. Hiding old code behind new facade is not allowed.
- Non-functional or test only seams are not allowed.

## Shaders

- Use `slang`, compile for Vulkan 1.2.
- Slot 0 is always used by bindless texture heap.
- Assume that `slangc` is installed.
