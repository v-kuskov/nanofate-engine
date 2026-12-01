# Backend

Vulkan rendering backend. Owns everything the game does on the GPU: Gpu discovery, memory, resources, pipelines, and presentation.

## Language

### Gpu

**Gpu**:
The renderer's access to one graphics processor. It owns the queue, memory, and resource lifetime.
_Avoid_: device, logical device, context

**Physical Gpu**:
A graphics processor in the machine. The renderer opens one Gpu from it.
_Avoid_: physical device, adapter

**Vulkan Instance**:
The root driver object. Enumerates Physical Gpus and owns debug reporting.
_Avoid_: instance, context, driver

**Gpu Queue**:
The single queue for graphics, transfer, and compute work.
_Avoid_: queue, main queue, graphics queue

### Lifetime

**Deferred Destruction**:
The lifetime rule of Gpu resources: destruction waits until the GPU is idle. No in-flight work can touch freed memory.
_Avoid_: drop list, deletion queue, garbage collection

**Frame**:
One unit of in-flight Gpu work with its own command buffers and Deferred Destruction queue. Completion is tracked by a timeline value. Frames rotate so one records while others execute.
_Avoid_: frame-in-flight, frame slot, DeviceFrame

**Sync**:
A timeline semaphore handle and the value to wait on or signal. It marks where submitted work has got to.
_Avoid_: semaphore, timeline semaphore, fence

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
The location of buffer data in shader address space, as a u64.
_Avoid_: GPU pointer

### Images

**Image**:
GPU memory shaped as a 1D, 2D, or 3D grid with a format. Covers textures, render targets, and storage images.
_Avoid_: texture, picture

**Sampler**:
The sampling state of an image read: texel filter, mip filter, address mode, and anisotropy. All useful samplers are pre-created with the device.
_Avoid_: sampler state, filter state

**Sampler Declaration**:
The identity of a Sampler by its sampling state.
_Avoid_: sampler config, sampler key

### Pipelines

**Pipeline**:
A compiled raster or compute program and the state it runs with.
_Avoid_: shader program

**Pipeline Layout**:
The descriptor sets of one pipeline, merged from its shaders. Set 0 is bindless; later sets take push descriptors.
_Avoid_: descriptor layout

**Bindless**:
The Set 0 convention: one unbounded, partially bound, update-after-bind binding, at the highest binding index.
_Avoid_: descriptor indexing

**Resource Table**:
The Set 0 bindless descriptor set. It holds all long-living game resources: images, buffers, samplers.
_Avoid_: resource heap, global descriptor table, bindless set

**Descriptor**:
One resource slot of a push-descriptor set. An image, a buffer, a sampler, an image with its sampler, or a gap.
_Avoid_: descriptor write, binding

**Workgroup Size**:
The shader invocations in one workgroup, per dimension.
_Avoid_: local size, group size

**Dispatch**:
One compute run of a Compute Pipeline over a grid of workgroups.
_Avoid_: compute pass, dispatch call

**Mesh Shader**:
A pipeline stage that emits primitives directly, replacing vertex fetch and vertex shading.
_Avoid_: meshlet shader

**Task Shader**:
The optional stage before a Mesh Shader that launches its mesh shader workgroups and culls work.
_Avoid_: amplification shader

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
