## Code rules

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
- Features go to `feat/<slug>` branch.

### QA

- Git history must stay linear, no merge commits.
- Tests for behavior at seam, not for implementation; behavior that isn't verified is wrong by definition unless allowed and commented in code explicitly.
- No test-specific code in implementation, no test-only seams.
- Tests can't be changed unless behavior on seam changed or with explicit instruction; changing test without a reason and explicit user approve is forbidden.

### Shaders

- Use `slang`, compile for Vulkan 1.2.
- Slot 0 is always used by bindless texture heap.
- Assume that `slangc` is installed.
