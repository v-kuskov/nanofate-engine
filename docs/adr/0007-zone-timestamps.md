# A Zone timestamp sits at `ALL_COMMANDS`, and the timestamp budget belongs to the Gpu

`vkCmdWriteTimestamp2` takes a pipeline stage. A Zone opens before the work it measures and closes after it, so both calls pass `vk::PipelineStageFlags2::ALL_COMMANDS`. The backend records a Zone into a Command Buffer that a caller fills with raw Vulkan, and it never learns which stage that work uses, so it cannot pass a narrower stage without guessing.

## Consequences

- The write happens once every command recorded before it completed, which is the point a Zone must close at. A narrower stage lets the driver move the write earlier, so a Zone could end before its work and the next Zone begin after it, and two adjacent Zones would overlap.
- One stage bit keeps the call valid on every Queue. A narrower stage needs a feature the Gpu may lack, and a Profiler measures Zones on the main Queue, the compute Queue and the transfer Queue, so a fixed narrower stage would be invalid on some of them.
- The Gpu timestamp budget is 256 Zone instances per Frame, which is 512 timestamps. Two Device Frames can be in flight, so the Gpu keeps 1024 timestamps in sixteen Sessions of 64. The budget belongs to the Gpu, not to a Profiler, so the number of measurements a Frame makes does not depend on how many Profilers or recordings are open.
- A Session is a query pool of 64 timestamps. A recording takes one when it measures its first Zone and another when it fills, so one recording measures more than 32 Zone instances.
- A Frame border reads the Sessions the Gpu finished and returns them to the Session Pool. A Session the Gpu still writes stays with the Gpu, so the border never waits.
- A Zone entry names its Profiler and its Zone in one 64-bit word. A recording therefore measures Zones of several Profilers in one Session, and one recording needs one chain of Sessions rather than one chain per Profiler.

## Considered options

- `TOP_OF_PIPE` to open and `BOTTOM_OF_PIPE` to close, which Nebula uses. It reads well, but the driver may hoist the opening write to the start of the Command Buffer, so the Zone would measure work that a previous Zone already measured.
- A narrower stage per Zone, declared by the caller. It costs a feature check on every Gpu, and the caller that records the work would state the stage twice: once for the command, and once for the Zone that wraps it.
- A query pool per Profiler, which the backend used before. The pool then belongs to a shared object, so a recording must borrow one, and the borrow needs a free list, a session, and a lock on the per-Zone path.
- A blocking read of the query results. A Frame would wait for a Submission it did not need to wait for, and the report would hold data the caller is not yet ready to read.
