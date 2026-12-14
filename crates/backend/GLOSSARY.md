# Backend

Vulkan rendering backend. Owns everything the game does on the GPU: Gpu discovery, memory, resources, pipelines, and presentation.

## Language

### Gpu

**Gpu**:
The renderer's access to one graphics processor. It owns the queues, memory, and resource lifetime.
_Avoid_: device, logical device, context

**Physical Gpu**:
A graphics processor in the machine. The renderer opens one Gpu from it.
_Avoid_: physical device, adapter

**Vulkan Instance**:
The root driver object. Enumerates Physical Gpus and owns debug reporting.
_Avoid_: instance, context, driver

**Gpu Queue**:
A queue the Gpu records Submissions to. The Gpu opens one for each role, and serves several roles from one queue when its queue family offers fewer, which serializes those roles but never deadlocks them: a Sync Point always names work that is already queued.
_Avoid_: queue family, queue handle, command queue

**Main Queue**:
The Gpu Queue graphics and presentation use.
_Avoid_: graphics queue, default queue, render queue

**Transfer Queue**:
The Gpu Queue transfers use, so uploads overlap rendering.
_Avoid_: copy queue, DMA queue, staging queue

**Compute Queue**:
The Gpu Queue Dispatches use, so compute overlaps rendering.
_Avoid_: async compute queue, compute-only queue

**Limits**:
The counts and alignments a Physical Gpu puts on the work the backend records: Buffer sizes, Descriptor offsets, copy alignments, the grid a Dispatch starts, and the scratch alignment and counts a Build and a Trace stay inside.
_Avoid_: caps, properties, device limits, hardware limits

### Lifetime

**Deferred Destruction**:
The lifetime rule of Gpu resources: a destroyed resource is freed only once the Gpu has finished the work that could use it. No in-flight work can touch freed memory.
_Avoid_: drop list, deletion queue, garbage collection

**Frame**:
One unit of in-flight Gpu work with its own command pool, Command Buffers, and Deferred Destruction queue. A Frame is the one way to record work: it opens on a Device Frame, records into one Command Buffer, submits that recording, and presents the Acquired Image. Every Frame presents, so a Swapchain is always needed, and a caller that wants no visible output builds one over a hidden Window. Frames rotate so one records while others execute.
_Avoid_: frame-in-flight, frame slot

**Device Frame**:
One of the two units of state a Gpu rotates through: a command pool, a Deferred Destruction queue, and a Vulkan fence that marks the work it submitted. A Frame opens on one and ends by rotating to the other, so one records while the other executes. The next Frame that opens on a Device Frame waits for its fence first.
_Avoid_: frame slot, slot, frame-in-flight

**Submission**:
The recorded work of one Command Buffer, handed to one Gpu Queue together with the Sync Points it waits on. A Frame submits the work it recorded, waits on the points its caller gives it, and signals no point that caller holds. A Submission outside a Frame names its Gpu Queue by role, presents nothing, and signals every point its caller names.
_Avoid_: submit call, queue submission, batch

**Sync**:
A timeline semaphore with the value and pipeline stage to wait on or signal. It marks where submitted work has got to.
_Avoid_: semaphore, timeline semaphore, fence

**Sync Point**:
A Sync at the value and pipeline stage that mark where one Submission has got to. Waiting on it holds later work back until that Submission reaches the stage. A Frame waits on the points its caller gives it and signals none of them, so a point above the first stays unreached, and a Submission outside a Frame signals every point its caller names. Its code name is a Submit Handle, which names one point of one Sync. The caller numbers the points of a Sync.
_Avoid_: fence, completion token, timestamp

### Buffers

Buffers differ by which side accesses the memory.

**Gpu Buffer**:
Buffer in device-local memory. Only the Gpu accesses it.
_Avoid_: device buffer, local buffer

**Host Buffer**:
Buffer in host-visible memory, in one direction: Upload for host writes, Download for host reads.
_Avoid_: staging buffer, readback buffer

**Shared Buffer**:
Buffer both host-mappable and shader-addressable.
_Avoid_: coherent buffer, unified buffer

**Device Address**:
The location of buffer data in shader address space.
_Avoid_: GPU pointer, buffer reference

### Images

**Image**:
GPU memory shaped as a 1D, 2D, or 3D grid with a format. Covers textures, Attachments, and storage images.
_Avoid_: texture, picture

**Sampler**:
How a sampled image read picks texels: texel filter, mip filter, address mode, and anisotropy. All useful samplers are pre-created on the Gpu.
_Avoid_: sampler state, filter state

**Sampler Declaration**:
The full sampling state that names one pre-created Sampler.
_Avoid_: sampler config, sampler key

### Pipelines

**Shader**:
SPIR-V code for one pipeline stage: vertex, fragment, compute, task, mesh, or ray tracing.
_Avoid_: shader module, program, bytecode

**Pipeline**:
A compiled raster, compute, or ray tracing program and the state it runs with.
_Avoid_: shader program

**Pipeline Layout**:
The descriptor sets of one pipeline, merged from its shaders. Set 0 is bindless; later sets take push descriptors.
_Avoid_: descriptor layout

**Attachment Formats**:
The color formats and optional depth format a raster pipeline is compiled to render into.
_Avoid_: render target formats, attachment layout

**Blending**:
How a drawn fragment's color combines with the Attachment contents: source and destination factors and a combine operation, set separately for color and alpha.
_Avoid_: blend state, blend mode, alpha blending

**Bindless**:
The Set 0 convention: one unbounded, partially bound, update-after-bind binding, at the highest binding index.
_Avoid_: descriptor indexing

**Resource Table**:
The Set 0 bindless descriptor set. It holds all long-living game resources: images, buffers, samplers.
_Avoid_: resource heap, global descriptor table, bindless set

**Workgroup Size**:
The shader invocations in one workgroup, per dimension.
_Avoid_: local size, group size

**Dispatch**:
One compute run of a Compute Pipeline over a grid of shader invocations, rounded up to whole workgroups.
_Avoid_: compute pass, dispatch call

**Mesh Shader**:
A pipeline stage that emits primitives directly, replacing vertex fetch and vertex shading.
_Avoid_: meshlet shader

**Task Shader**:
The optional stage before a Mesh Shader that launches its mesh shader workgroups and culls work.
_Avoid_: amplification shader

**Mesh Pipeline**:
A raster Pipeline whose primitives come from a Mesh Shader, with an optional Task Shader, instead of from vertices.
_Avoid_: mesh shader pipeline, meshlet pipeline

**Shader Group**:
One group of shaders a trace runs: a ray generation, miss, hit, or callable group.
_Avoid_: shader binding, hit group

**Ray Tracing Pipeline**:
A Pipeline of Shader Groups that a trace starts from, with the recursion depth a trace may nest to.
_Avoid_: ray pipeline, rt pipeline

**Trace**:
One run of a Ray Tracing Pipeline over a grid of rays, one ray generation shader invocation per cell.
_Avoid_: ray dispatch, ray pass, trace call

**Shader Binding Table**:
The buffer a trace reads to find the Shader Group that runs for each ray. A Ray Tracing Pipeline builds its own, so the table is never declared.
_Avoid_: SBT, shader table, binding table, hit table

### Ray tracing geometry

**Acceleration Structure**:
The geometry a trace walks, held in Gpu memory a build writes: either triangles, boxes, or instances of other Acceleration Structures.
_Avoid_: BLAS, TLAS, accel structure, AS, bounding volume hierarchy

**Instance**:
One Acceleration Structure placed in the scene by a transform, with the index and Shader Binding Table record a hit on it reports. A top-level Acceleration Structure is a buffer of them.
_Avoid_: instance record, geometry instance, mesh instance

**Geometry**:
One triangle range, one box range, or one instance range an Acceleration Structure is built from. A bottom-level structure holds one Geometry per material, and a hit reports which one it struck.
_Avoid_: mesh part, submesh, segment, geometry entry

**Box**:
One axis-aligned box a procedural Geometry is built from, held as a minimum corner and a maximum corner. An intersection shader runs for each box of a Geometry.
_Avoid_: AABB, bounds, volume

**Geometry Flags**:
What the Gpu may assume about one Geometry during a trace: that it is opaque, so no any-hit shader runs for it, and that an any-hit shader runs at most once for each of its primitives.
_Avoid_: geometry type, hit flags, material flags

**Build**:
The Gpu work that fills an Acceleration Structure from the declaration it names. A build reads the geometry buffers and writes the structure from scratch; an update refits the structure in place, so only geometry of the same shape fits.
_Avoid_: bake

**Build Batch**:
The Builds one call records, which the Gpu runs in any order. A top-level structure cannot read a bottom-level structure the same batch builds.
_Avoid_: build list, build pass, batch build

**Compaction**:
The Gpu work that copies a finished Acceleration Structure into a smaller one, so the structure keeps only the bytes a trace reads. The source stays live until the caller destroys it.
_Avoid_: compression, packing, defragmentation

**Scratch**:
The working memory one Build reads and writes, which the caller allocates and slices per Build. Its size comes from the declaration and its alignment from the Gpu's Limits.
_Avoid_: temporary buffer, build memory, scratch space

**Build Flags**:
What a Build may spend to make an Acceleration Structure faster to walk: one speed choice, and whether a later Build may update the structure or a later copy may compact it.
_Avoid_: build mode, build hints, acceleration structure flags

### Rendering

**Command Buffer**:
The raw Vulkan recording that a Frame hands to its caller, who writes copies, barriers, dispatches, and render passes into it. It is stateless: it remembers no binding between calls. The Frame ends it and submits it once, so a recording ends exactly once.
_Avoid_: command list, recorder, api

**Resolver**:
The one thing that turns a handle into the Vulkan object that the handle names, for the duration of one recording. It also carries what a recording needs of its own: the Resource Table, the Shader Binding Table, a compaction query, the geometry and the scratch of a Build, and the Profiler and graphics debugger scopes.
_Avoid_: accessor, lookup table, registry

**Attachment**:
One image a render pass writes: color or depth, kept or cleared on entry and kept or discarded on exit.
_Avoid_: render target, backbuffer, target image

**Render Pass**:
The instruction that the Gpu is rendering into a fixed set of Attachments, and the scope of the Draw Calls that follow it. One Command Buffer records as many Render Passes as the Frame needs.
_Avoid_: render scope, dynamic rendering, render pass object

**Viewport**:
The region of the render area a raster pass maps to. A Render Pass opens on the full render area, and records its own whenever the Draw Calls need a different one.
_Avoid_: viewport rect, screen region, clip space

**Scissor**:
The region of the render area a raster pass keeps fragments inside. A Render Pass opens on the full render area, and records its own whenever the Draw Calls need a different one.
_Avoid_: scissor rect, clip rect, clip region

**Draw Call**:
One render request with the bound pipeline: a range of vertices and instances, a grid of mesh tasks, or commands read from a Gpu Buffer, either a count fixed when they were recorded or a count the Gpu writes.
_Avoid_: draw, draw command, draw parameters

### Profiling

**Profiler**:
Measures the Gpu time of Zones over a window of Samples. It names one Zone table of its Gpu, so it is a plain index: the timestamp queries belong to the Gpu, a Profiler lives as long as its Gpu, and nothing destroys it. Reading a report never waits on the Gpu and can return an empty or partial report while the Gpu has not caught up. When the backend is built with the `tracy` feature and the client is started, the Gpu also reports every Zone to Tracy.
_Avoid_: GPU timer, benchmarker, profiler object

**Session**:
One query pool of 64 timestamps, and the Zone openings the recording that holds it wrote. A recording takes a Session when it measures its first Zone and another when the Session fills, so one recording measures more than one Session holds. It hands the chain of Sessions to the Gpu when the recording is submitted, and a Frame border reads the Sessions the Gpu finished.
_Avoid_: pool, slot, measurement

**Session Pool**:
Every Session of one Gpu, the free list a recording takes one from, and the Sessions a Submission handed to the Gpu. It holds sixteen Sessions. A recording that finds no free Session panics, because the Frame Budget is spent.
_Avoid_: query pool, allocator

**Frame Budget**:
The 256 Zone instances one Frame may measure, which is 512 timestamps. It belongs to the Gpu, not to a Profiler, so the number of measurements a Frame makes does not depend on how many Profilers or recordings are open. Two Device Frames can be in flight, so the Gpu keeps twice the budget in its Session Pool.

**Zone**:
A named span of recorded Gpu work that a Profiler measures. One recording gives one Sample, and a Zone opened several times in one recording sums its durations into that Sample.
_Avoid_: region, scope, timer, marker

**Sample**:
The Gpu time of one Zone in one recording.
_Avoid_: measurement, reading, tick

**Sample Window**:
The latest Samples a Zone keeps, so a report describes the recent behaviour rather than all history.
_Avoid_: history, ring buffer, frame count

**Label**:
A named span a graphics debugger groups recorded Gpu work under. A Label does nothing unless the Vulkan Instance was opened with debug reporting.
_Avoid_: marker, debug name, annotation

**Frame Mark**:
The Tracy frame boundary the Gpu reports when a Frame ends, so Tracy groups the Gpu work of one Frame.
_Avoid_: frame boundary event, frame marker

### Presentation

**Swapchain**:
The presentable images with their format, size, and sequencing semaphores.
_Avoid_: swap chain, backbuffer

**Acquired Image**:
The presentable image locked for one frame, with its semaphores. Present consumes it.
_Avoid_: frame image, frame token

**Swapchain Rebuild**:
The response to a resize or an out-of-date present: build a new Swapchain and retry the frame.
_Avoid_: resize event
