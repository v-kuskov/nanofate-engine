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
