# Architecture

## Render

- Vulkan is used as RHI. A Vulkan type is part of the `backend` surface and appears outside it, and a caller records raw Vulkan. See ADR-0006.
- `GraphicsDevice` owns every Vulkan resource: it creates it, destroys it, and recycles it. The Gpu Queues, the memory, and the lifetime stay behind the Gpu.
- All destruction is deferred: a handle goes invalid at the Frame's border, and the Vulkan resource is recycled once the Frame that could still use it has completed.
- A recording has two entries. `GraphicsDevice::frame` hands the callback the Acquired Image, the `vk::CommandBuffer`, and the `Resolver`. `GraphicsDevice::submit` hands it the `vk::CommandBuffer` and the `Resolver` alone. The `Resolver` turns a handle into the Vulkan object that the handle names.
- Every Frame presents, so a Swapchain is always needed. A caller that wants no visible output builds a Swapchain over a hidden Window. `submit` presents nothing, so it needs no Swapchain.
- Rendering is bindless. Geometry is pulled programmatically, so nothing binds vertex or index buffers. Set 0 is the Resource Table.
- All operations are done with dynamically allocated command buffers.
- `SubmitHandle` is used by user to sync GPU work and to CPU work with GPU. A Frame waits on the points it is given and signals none of them. `submit` waits on the points it is given and signals the points it is told to.
- It's on user to write correct shaders.

## Serialization

- There are two kinds of data: work data that is iterated upon and finalized data that is for game usage and not for editing.
- Iteration data is serialized in text or DCC format, lossless.
- Final data is always serialized as binary optimized for fast read, and can be lossy.
- All formats must contain a format version.

## Asset pipeline

- Versioning and types are handled by asset system.
- Assume that all external tools engine is using exist in PATH.
- Content is imported into intermediate format, then processed into engine asset by processor.
- Content must implement `Content` trait, processor `ContentPorcessor` and importer `ContentImporter`.
- `AssetRef` is typed.

## Handles

Use to reference resources, split into hot and cold part. Hot part goes into pool, any amount of cold parts goes into pool map. Usage of dense or sparse pool depends if we need to iterate over it in parallel or not. Dense variations is for iterating. Handle is some sort of weak reference.

- Operations that change internal state of the object or rely on object's existence to success must return errors if handle isn't valid.
- Removals and operations that doesn't change internal state can ignore invalid handle.
