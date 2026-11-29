# Glossary Map

## Contexts

- [Backend](./crates/backend/GLOSSARY.md): Vulkan rendering backend — Gpu discovery, memory, resources, pipelines, presentation.
- [Engine Test](./crates/engine-test/GLOSSARY.md): graphics integration-test suite that runs against live GPUs.

## Relationships

- **Engine Test → Backend**: the Graphics Runner enumerates Physical Gpus through the backend, opens one Gpu per device, and runs its test set against each.
- **Game → Backend**: the dungeon-crawl game does not exist yet; it will render only through the Backend context.
