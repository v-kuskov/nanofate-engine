# Glossary Map

## Contexts

- [Backend](./crates/backend/GLOSSARY.md): Vulkan rendering backend — Gpu discovery, memory, resources, pipelines, presentation.
- [Containers](./crates/containers/GLOSSARY.md): generational-handle container library — Pools that mint Handles and Maps keyed by caller-owned Handles.
- [Async](./crates/async/GLOSSARY.md): thread-pool executor — each Executor owns an independent Thread Pool and the Tasks it runs.

## Relationships

- **Game → Backend**: the game renders only through the Backend context.
