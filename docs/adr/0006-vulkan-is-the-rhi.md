# Vulkan is the RHI, and a Vulkan type may leave `backend`

The backend used to mirror Vulkan behind types of its own. A recording layer held a Bind, a Descriptor, a Barrier batch, and a Pipeline Stage, and no Vulkan type crossed the crate surface. Every mirror type repeated the Vulkan state it stood for, so the layer described the same work twice: a feature arrived once in Vulkan and once in the mirror, and a caller could record only what the mirror named. We deleted the mirror. The backend is now a lifetime and declaration layer over Vulkan, and a caller records raw Vulkan: `GraphicsDevice::frame` hands it a `vk::CommandBuffer` and a `Resolver`, and the `Resolver` turns a backend handle into the Vulkan object it names for the duration of one recording.

## Consequences

- A Vulkan type is part of the backend surface, and it appears outside the crate. A caller writes `vkCmd*` calls itself, and it passes a `vk::CommandBuffer`, a `vk::Pipeline`, or a `vk::Image` between its own modules.
- The backend keeps three things: generational handles that cannot dangle, chained declarations that describe a resource before it exists, and value types that forbid an invalid state (`ImageSize`, `Anisotropy`, `BufferSlice`, `ImageViewDecl`, `PresentOutcome`).
- The backend owns the Gpu Queues, the memory, and the lifetime of every resource, and it no longer owns the shape of the work. A caller that records a barrier, a copy, or a Build wrong gets a validation error and no compile error.
- Every recording presents, because `GraphicsDevice::frame` is the only recording entry and it presents the Acquired Image. A Swapchain is therefore always needed, and headless submission is gone: a caller that wants no visible output builds a Swapchain over a hidden Window and ignores what it presents.
- A Vulkan type never enters a serialized structure. An asset keeps its own closed enum, such as the `ImageAssetFormat` of an Image Asset, and converts at the accessor, so a cooked Bundle carries no Vulkan enumeration and a driver change never rewrites a file.
- The backend no longer checks that a Build repeats the shape of the Acceleration Structure it writes. The recording layer held `StructureShape::difference`, which compared a Build against the shape the structure was created with, and that check went with the layer. The backend still records the shape when it creates a structure, because a compaction copies it, and it checks nothing else. A caller that builds a structure from another declaration gets a validation error or a corrupt structure, so that check is the caller's.

## Considered options

- The wrapper layer. A Bind borrowed the recording exclusively, a Descriptor named one push-descriptor slot, and a Barrier batch dropped the pairs that were already synchronized. We rejected it because it hid nothing a caller did not already need, and because it described the work a second time: a caller could record only the Vulkan calls the mirror named, so the mirror was the limit of what the engine could draw. A feature the mirror lacked needed a new wrapper type before any caller could use it.
