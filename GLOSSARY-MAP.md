# Glossary Map

## Contexts

- [Async](./crates/async/GLOSSARY.md): thread-pool executor — each Executor owns an independent Thread Pool and the Tasks it runs.
- [Assets](./crates/assets/GLOSSARY.md): the Bundle, the Debug Bundle, and the access a reader has to it — the Root Assets and Members it holds, the Asset Id that names one of them inside it, the Asset Ref that a payload stores, the Member Tree that those refs form, and the Asset Type Id that every asset carries.
- [Assets Pipeline](./crates/assets-pipeline/GLOSSARY.md): the Cook Mode, model, image, shader, and audio import — the Model Asset one glTF becomes, with its Model, Meshes, Materials, Detail Levels, Meshlets, and Collision Groups, the Model Collection Asset that holds several Models of one source, the Image Assets one image produces, the Shader Assets one shader source produces, and the Audio Assets one sound produces.
- [Backend](./crates/backend/GLOSSARY.md): Vulkan rendering backend — Gpu discovery, memory, resources, pipelines, presentation.
- [Containers](./crates/containers/GLOSSARY.md): generational-handle container library — Pools that mint Handles and Maps keyed by caller-owned Handles.
- [VFS](./crates/vfs/GLOSSARY.md): virtual file system — Virtual Paths resolved through ordered Mounts to Sources.

## Relationships

- **Game → Backend**: the game renders only through the Backend context.
- **Game → Assets Pipeline**: the game loads the payloads the Assets Pipeline context writes.
- **Assets Pipeline → Assets**: the Cooker writes the Bundles that a reader opens.
- **Assets Pipeline → VFS**: the Assets Pipeline reads model, image, shader, and audio source through the VFS context.
- **Game → VFS**: the game loads and saves resources through the VFS context.
