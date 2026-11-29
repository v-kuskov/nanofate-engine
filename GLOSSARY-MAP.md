# Glossary Map

## Contexts

- [Backend](./crates/backend/GLOSSARY.md): Vulkan rendering backend — devices, memory, buffers, images, pipelines, presentation.
- [Engine Test](./crates/engine-test/GLOSSARY.md): graphics integration-test suite that runs against live GPUs.

## Relationships

- **Engine Test → Backend**: the graphics runner enumerates physical devices through the backend, creates one `Device` per GPU, and runs its test set against each.
- **Game → Backend**: the dungeon-crawl game does not exist yet; it will render only through the Backend context.
