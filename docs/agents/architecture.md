## Project structure

All crates are loated in `crates` dir.
- `assets` - asset interface, serialized asset strcutures.
- `asset-pipeline` - transformation from source data into assets.
- `async` - async runtime, execute tasks on thread pool. Every executor has it's own thread pool.
- `backend` - vulkan isolation layer.
- `backend-test` - integration tests for `backend` that need actual working vulkan device.
- `containers` - container types, based on generation handles.
- `packer` - tool to pack data for vfs.
- `vfs` - virtual file system.

## Architecture

### Render

- Vulkan is hidden behind `GraphicsDevice`, resources are hidden behind handles.
- All destruction is deferred: a handle goes invalid at the Frame's border, and the Vulkan resource is recycled once the Frame that could still use it has completed.
- Rendering is bindless. Geometry is pulled programmatically, so nothing binds vertex or index buffers.
- All operations are done with dynamically allocated command buffers.
- `SubmitHandle` is used by user to sync GPU work and to CPU work with GPU.
- It's on user to write correct shaders.
- Vulkan types are local to `backend` crate, can't be exposed outside.

### Serialization

- There are two kinds of data: work data that is iterated upon and finalized data that is for game usage and not for editing.
- Iteration data is serialized in text or DCC format, lossless.
- Final data is always serialized as binary optimized for fast read, and can be lossy.
- All formats must contain a format version.

### Asset pipeline

- Versioning and types are handled by asset system.
- Assume that all external tools engine is using exist in PATH.
- Content is imported into intermediate format, then processed into engine asset by processor.
- Content must implement `Content` trait, processor `ContentPorcessor` and importer `ContentImporter`.

### Handles

Use to reference resources, split into hot and cold part. Hot part goes into pool, any amount of cold parts goes into pool map. Usage of dense or sparse pool depends if we need to iterate over it in parallel or not. Dense variations is for iterating. Handle is some sort of weak reference.

- Operations that change internal state of the object or rely on object's existence to success must return errors if handle isn't valid.
- Removals and operations that doesn't change internal state can ignore invalid handle.
