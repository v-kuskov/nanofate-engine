# Assets Pipeline

Imports source content and processes it into runtime assets. Owns the content that the importer writes, and the payloads that the processor writes: the Model Asset one glTF becomes, with its Model, meshes, detail levels, meshlets, colliders, and images, the Model Collection Asset that holds several Models of one source, the steps that pack them, the Shader Assets one Shader Content value produces, the Image Assets one Image Content value produces, and the Audio Assets one sound produces.

## Language

### Content

**Scene**:
The node tree of one source file as the source describes it: its one Scene Root and the nodes below it, before any model is formed. The importer reads the source's default scene.
_Avoid_: model, hierarchy, prefab

**Scene Root**:
The one node that every other node of a scene hangs from, named `__ROOT__`. It carries an identity transform and no geometry, and no source node may carry its name, so a scene has exactly one root.
_Avoid_: world node, scene graph root, pivot

**Content**:
The category of what an importer reads from one source file: Source Model, Image Content, Shader Content, or Audio Content. These are the kinds that the pipeline ships today, and the set is open, because a processor brings its own kind. A processor packs one Content value into the Main Asset of one Asset File, with the Subassets that it requests, and the Processor Settings select what it writes, so one Content value gives one asset per set of settings.
_Avoid_: asset, payload

**Source Model**:
The neutral scene that the importer produces from one source file: a tree of nodes that reference one mesh table, plus the material table and the images those materials use, as bytes or as a URI. It carries no source-format vocabulary and no processing semantics, so one importer per format writes it and the processor reads it.
_Avoid_: intermediate representation, IR, scene graph, geometry content

**Image Content**:
The decoded pixels of one image before a texel format is chosen, so a standalone image file and an image inside a glTF file yield the same content.
_Avoid_: bitmap, image data

**Mesh**:
The geometry that one or more nodes draw, with its authored detail levels. A mesh is stored once and placed by every node that references it, a node references at most one, and a mesh lives inside a model. Processing never bakes a node transform, so a mesh keeps its geometry as authored.
_Avoid_: object, part, submesh, geometry

### Payload

**Model Asset**:
The packed payload that one Source Model value produces: one cooked Model, with its positions, its attributes, its indices, its materials and the images they read, its meshes, its Detail Levels and Meshlets, its Collision Groups, and its own Node tree. It holds everything that the Model needs to load alone, so it names no table above it and it holds no root list: node 0 is its root. The Model Processor is its only writer, and the cook requests the image of every material of it.
_Avoid_: geometry asset, model file, scene file, mesh file, model container asset

**Model Collection Asset**:
The packed payload that holds the Models of one Source Model value as Model Assets, one per Model, in source root order: a name and an Asset Ref to a Model Asset for each root of the source. It holds no geometry and reads no material. A cook writes it when one source must stay one file, and the collection processor is its only writer. A root whose base name repeats the name of an earlier root is dropped with a warning, so one source defect does not stop the cook.
_Avoid_: model container, model container asset, geometry asset

**Model**:
One thing with render geometry, collision geometry, materials, and its node hierarchy: the meshes its nodes draw, the materials their primitives draw with, and the colliders its nodes carry. A Model Asset holds exactly one Model, so a reader reaches a Model by the Asset File that holds it and not by an index.
_Avoid_: scene, hierarchy, prefab

**Node**:
One named point of a Model tree with a local transform and links to its first child and its next sibling. A node draws no mesh or one mesh. Node 0 is the root: it carries an identity transform, it has no next sibling, and every other node of the tree is reachable from it.
_Avoid_: bone, joint, transform, object

**Detail Level**:
One authored stage of a mesh, drawn while the mesh covers the screen height of its threshold. A level carries either meshlets or no geometry at all.
_Avoid_: LOD, level of detail, mip

**Threshold**:
The screen height at which a detail level starts to draw, as a percentage from 0 through 100. Thresholds descend strictly inside one mesh, so the last level sits at 0. The source carries a threshold as the digits after the last `-` of a node name, and the nodes that share the name before that suffix and the transform of one mesh form the levels of it; a node name with no such suffix is the only level, at 0.
_Avoid_: screen size, switch distance, bias

**Primitive**:
One triangle list of a mesh. It exists in content only: it carries the source attributes and an optional material, and processing turns it into meshlets, so a meshlet never spans two primitives.
_Avoid_: draw call, batch, submesh

**Material**:
The surface values one or more primitives draw with. The payload stores one list for the whole Model Asset, and a Model, a primitive, and a meshlet name one by index. Every source material produces one material, equal materials stay separate, and names repeat.
_Avoid_: shader, texture set

**Default Material**:
The material that a primitive with no source material draws with. The processor adds it once per payload.
_Avoid_: fallback material, missing material

**Image Asset**:
The packed payload that one Image Content value produces under one set of Processor Settings: the texel format, the extents, the Mip Levels, and the Texel Data. The processor is its only writer, and a stored Image Asset is always one the renderer can upload.
_Avoid_: texture, texture asset, image file

**Image Asset Format**:
The texel format an Image Asset stores, from the closed set the processor writes. Every one maps to a Format of the Backend context.
_Avoid_: pixel format, texture format, DXGI format

**Mip Level**:
One level of the chain an Image Asset stores, from the base level down to one texel. A level halves each extent of the level above it.
_Avoid_: LOD, mipmap, level of detail

**Texel Block**:
The group of texels that one Image Asset Format stores as a unit: one texel for an uncompressed format, and four by four texels for a block-compressed format.
_Avoid_: pixel block, compression block

**Texel Data**:
The bytes of the Mip Levels of an Image Asset, in mip-major order and tightly packed, so a level starts where the level above it ends and no byte lies between them.
_Avoid_: blob, buffer, image data, pixel data

**UV Set**:
One texture coordinate pair per vertex. Content carries every set the source has with the set number the source gives it, in ascending set-number order; a stored vertex keeps exactly one.
_Avoid_: texcoord, UV channel

**Meshlet**:
A small group of triangles that a detail level draws as one unit, with one vertex window, one strip, one material, one bounds sphere, and one cull cone. A meshlet holds at most 256 vertices and 256 triangles.
_Avoid_: cluster, batch, chunk

**Strip**:
The one triangle strip that a meshlet stores, as indices local to its vertex window.
_Avoid_: index list, fan, triangle list

**Vertex Window**:
The run of positions that one meshlet reads, from its first vertex up to the largest index of its strip plus one. Windows do not overlap, so a vertex that two meshlets share is stored twice.
_Avoid_: vertex range, vertex list, offset

**Position Scale**:
The power of two at or above the largest absolute position component of one detail level, and never below 1.0.
_Avoid_: normalization factor, quantization range, unit scale

**UV Scale**:
The power of two at or above the largest absolute UV component of one detail level, and never below 1.0. It is stored beside the position scale.
_Avoid_: texture scale, uv factor

**Bounds Sphere**:
The sphere that encloses every vertex of what it covers: one meshlet, or one whole mesh across all of its detail levels.
_Avoid_: bounding sphere, bounding volume, AABB

**Cull Cone**:
The normal cone of one meshlet: its apex, its unit axis, and the cosine of its half-angle. A cutoff of 1.0 marks a cone that culls nothing.
_Avoid_: backface cone, cone culling data, cone

### Collision

**Collision Object**:
A node whose name starts with `COL-`. It becomes one collision group, it carries a mesh with at least one triangle, it is not a root, and it has no children.
_Avoid_: collider node, collision mesh, hull source

**Collision Group**:
The contiguous run of collision hulls that one node carries, referenced from that node by index. A node carries at most one collision group, and two nodes that carry one collision object share one group.
_Avoid_: collision set, collider list

**Collider**:
The collision of one node, as its collision group: one collision hull per primitive of the mesh that node carries, so a compound source stays compound. A collider keeps the space of the first node that carries it.
_Avoid_: collision shape, physics body, collider set

**Collision Hull**:
One convex, outward-wound triangle hull of a collision group, with float positions in node space and 16-bit local indices. A concave collision source becomes its collision hull during processing.
_Avoid_: convex hull, hitbox, collision mesh

### Processing

**Weld**:
The processing step that merges vertices with equal position, normal, and UV, so every duplicate that the source stores becomes one vertex.
_Avoid_: merge, deduplicate, optimize vertices

**Tangent Space**:
The frame the processor generates for one vertex: a unit tangent, orthogonal to the vertex normal, stored as an octahedral pair beside a bitangent handedness sign.
_Avoid_: bitangent, TBN, tangent basis

### Shader

**Shader Source**:
The text an author writes for a shader, read through the VFS. A virtual path names it.
_Avoid_: shader file, shader code, shader path

**Shader Content**:
The whole shader as one text, with every include expanded and every piece opened by an anchor.
_Avoid_: preprocessed source, expanded source

**Anchor**:
The line directive that names the authored file and the first line of its piece, so a compiler diagnostic names the file the author wrote.
_Avoid_: line marker, source map

**Shader Asset**:
The SPIR-V module that one Shader Content value produces under one set of Processor Settings, with the stage it runs in.
_Avoid_: shader binary, shader blob, compiled shader

**Stage**:
The pipeline stage that a shader asset runs in: vertex, fragment, task, mesh, compute, ray generation, any hit, closest hit, miss, intersection, or callable.
_Avoid_: shader type, shader kind

**Defines**:
The named values that select one variant of a shader. Defines are a processor setting: the processor passes them to the compiler and does not validate them.
_Avoid_: macros, flags, constants

### Audio

**Audio Content**:
The audio of one source file as a Sample Rate, a Channel Count and interleaved 16-bit frames. The importer decodes the source and performs no conversion, so a WAV and a FLAC that carry the same audio produce equal content.
_Avoid_: sound data, audio data, PCM buffer

**Audio Asset**:
One sound, as the Opus variant of encoded packets or as the PCM variant of interleaved 16-bit frames, under one set of Processor Settings. Each variant carries every fact the runtime needs to play it, because the payload has no container to carry them. The Opus variant stores no Sample Rate, so its pre-skip and its frame count are counts of frames at 48000 Hz, the rate that a decoder writes by default.
_Avoid_: sound asset, audio clip, sound file

**Sample Rate**:
The number of frames per channel that one second of Audio Content holds.
_Avoid_: frequency, sampling frequency, rate

**Channel Count**:
The number of sample runs that one frame of Audio Content holds, one per channel: one for mono, two for stereo.
_Avoid_: number of channels, channel number

**Bitrate**:
The bits per second that the Opus processor aims for. It is the setting that sets the size of the output: a higher Bitrate spends more bytes on the same sound.
_Avoid_: quality, compression level, bit rate

**Audio Quality**:
The effort that the Opus processor spends on the bytes it writes, as a level from 0 through 10. At one Bitrate, a higher Audio Quality trades cook time against fidelity.
_Avoid_: compression level, preset, complexity, effort

### Cook

**Content Config**:
The `assets.toml` file that declares the Processor Settings of a source file and whether that source cooks an Asset File of its own. The extension of a source selects the processor, and a rule of a config overrides that selection. The config at the root of the content tree is required, a config below it is optional, and a config overrides the one above it.
_Avoid_: manifest, import settings file, asset database

**Processor Settings**:
The typed values that a Content Config gives to one processor, which select how it works: the mip levels of an image, the bitrate of a sound, the defines of a shader. Each field has a default, or no default when it is required, and a shader stage is required because the source does not carry it.
_Avoid_: import options, metadata, parameters

**Processor Registry**:
The closed set of processors that a cook can select, one entry per processor. An entry names the processor, the Asset Type Id of its asset, the defaults of its Processor Settings, the field of each setting, and the way to build it. The crate builds the registry, and no global holds it.
_Avoid_: processor factory, plugin list, service locator

**Cooker**:
The program that reads the content tree, imports every source file that its Content Configs resolve, and writes the Asset Files that the configs declare. It gives every Subasset that a processor requests the Request Identity of its request.
_Avoid_: builder, asset builder, compiler

**Cooking**:
The process that turns the content tree into the Output Tree.
_Avoid_: build, asset build

**Cooked Asset**:
An Asset that a Cooker wrote into an Asset File, as opposed to the Content it came from.
_Avoid_: built asset, output asset

**Named Asset**:
The asset that a cook generates from a source file that its Content Configs resolve. It is the Main Asset of the Asset File that mirrors the path of its source, so the path of that file is its identity and no payload stores a name.
_Avoid_: separate asset, own asset, named file

**Embedded Asset**:
An asset that has no Asset File of its own, because a cook packs its content into the Asset File of another source. An image, a mesh, a shader, or a sound can be embedded, and the set of kinds is open. An embedded asset is a Subasset of the file that holds it.
_Avoid_: internal asset, inline asset, unnamed asset

**Output Tree**:
The tree of Asset Files that a cook writes, at the mirror of the content tree. When a cook succeeds, every file in the tree is the Asset File of a source that cook cooked, and no other file is there: a source that the content tree no longer holds, and a source that a rule stops cooking, lose their Asset Files. A source that fails to cook keeps the Asset File that the last cook wrote for it, and the cook reports the failure. A cook leaves nothing else in it. Two sources that mirror to one Asset File stop the cook before it writes any file, because the extension of a source does not survive the mirror.
_Avoid_: output directory, build directory, dist folder

**Kept Asset File**:
The Asset File of a source that failed to cook, as the last cook that wrote it left it. It stays where it is until a later cook writes its source, or its source leaves the content tree.
_Avoid_: stale asset, leftover file, cached asset

**Dependency Context**:
The value that the Asset Cooker gives a processor, so the processor asks for an asset that it does not cook itself. A request returns the Asset Ref at once: the context computes the Request Identity of the Subasset when the processor asks, resolves the settings of a referenced source from the Content Config that covers it, and gives one Subasset to two requests of equal identity. The identity of a request is the path of the source that it reads, or, for a blob that a processor decoded, the hash of its bytes, together with the canonical text of the Processor Settings. The requests belong to one Asset File, so two files that read equal bytes store one copy each. Two images of one Asset File stay two requests when their bytes differ, even when they carry one name, and two images with equal bytes give one Subasset. Every context of one Asset File borrows that file's one map, including the context of a Subasset, so a request made at any depth lands in the file that holds it, and the Cooker drains the map until no request remains. Subassets pack in parallel, and the layout stays deterministic because an entry is named by its request.
_Avoid_: dependency manager, resolver, asset cache
