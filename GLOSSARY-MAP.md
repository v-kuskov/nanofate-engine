# Glossary Map

## Contexts

- [Async](./crates/async/GLOSSARY.md): thread-pool executor — each Executor owns an independent Thread Pool and the Tasks it runs.
- [Backend](./crates/backend/GLOSSARY.md): Vulkan rendering backend — Gpu discovery, memory, resources, pipelines, presentation.
- [Containers](./crates/containers/GLOSSARY.md): generational-handle container library — Pools that mint Handles and Maps keyed by caller-owned Handles.
- [VFS](./crates/vfs/GLOSSARY.md): virtual file system — Virtual Paths resolved through ordered Mounts to Sources and Packs.

## Relationships

- **Game → Backend**: the game renders only through the Backend context.
- **Game → VFS**: the game loads and saves resources through the VFS context.
- **VFS → Async**: the VFS runs blocking reads and writes on an Executor.
