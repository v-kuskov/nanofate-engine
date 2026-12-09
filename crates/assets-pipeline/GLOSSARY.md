# Assets Pipeline

Imports source content and processes it into runtime assets. Owns the content that the importer writes, and the payloads that the processor writes: the models, meshes, detail levels, meshlets, and colliders one source file becomes, the steps that pack them, the shader modules one shader source becomes, the Image Asset one Image Content value becomes, and the audio assets one sound produces.

## Language

### Content

**Scene**:
The node forest of one source file as the source describes it: its roots and their children, before any model is formed. The importer reads the source's default scene.
_Avoid_: model, hierarchy, prefab

**Content**:
The category of what an importer reads from one source file and a processor packs into one asset: Geometry Content, Image Content, Shader Content, or Audio Content.
_Avoid_: asset, payload

**Geometry Content**:
The neutral scene that the importer produces from one source file: a tree of nodes that reference one geometry table, plus the material table and the images those materials use, as bytes or as a URI. It carries no source-format vocabulary and no processing semantics, so one importer per format writes it and the processor reads it.
_Avoid_: intermediate representation, IR, scene graph

**Image Content**:
The decoded pixels of one image before a texel format is chosen, so a standalone image file and an image inside a glTF file yield the same content.
_Avoid_: bitmap, image data

**Geometry**:
The primitives of one source object, stored once and placed by every node that references it. A node references at most one.
_Avoid_: mesh, model part, shape

### Payload

**Geometry Asset**:
The packed payload that one Geometry Content value produces. It holds every model, mesh, material, and collider of the source, and the processor is its only writer.
_Avoid_: mesh file, model file, scene file

**Model**:
One root of the scene with its node forest and the meshes its nodes draw. Model names are unique in the payload.
_Avoid_: scene, hierarchy, prefab

**Node**:
One named point of a model forest with a local transform and links to its first child and its next sibling. A node draws no mesh or one mesh.
_Avoid_: bone, joint, transform, object

**Mesh**:
The geometry that one or more nodes draw, with its authored detail levels. A mesh keeps its geometry as authored, so processing never bakes a node transform.
_Avoid_: object, part, submesh

**Detail Level**:
One authored stage of a mesh, drawn while the mesh covers the screen height of its threshold. A level carries either meshlets or no geometry at all.
_Avoid_: LOD, level of detail, mip

**Threshold**:
The screen height at which a detail level starts to draw, as a percentage from 0 through 100. Thresholds descend strictly inside one mesh, so the last level sits at 0.
_Avoid_: screen size, switch distance, bias

**Primitive**:
One triangle list of a node's geometry. In content it carries the source attributes and an optional material; in the payload it names one material, and a meshlet never spans two primitives.
_Avoid_: draw call, batch, submesh

**Material**:
The surface values one or more primitives draw with. Materials are asset-global and a meshlet names one by index. Every source material produces one material, and equal materials stay separate.
_Avoid_: shader, texture set

**Default Material**:
The material that a primitive with no source material draws with. The processor adds it once per payload.
_Avoid_: fallback material, missing material

**Image Asset**:
The packed payload that one Image Content value produces: the texel format, the extents, the Mip Levels, and the Texel Data. The processor is its only writer, and a stored Image Asset is always one the renderer can upload.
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
A small group of triangles that a detail level draws as one unit, with one vertex window, one strip, one material, one bounds sphere, and one cull cone. A meshlet holds at most 256 vertices and 256 primitives.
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
The collision of one node, as its collision group: one collision hull per primitive of the mesh that node carries, so a compound source stays compound. A collider keeps the space of the first node that carries it, so two nodes that carry one collision object share one group.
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
The SPIR-V module that one Shader Content value produces, with the stage it runs in.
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
One sound, as the Opus variant of encoded packets or as the PCM variant of interleaved 16-bit frames. Each variant carries every fact the runtime needs to play it, because the payload has no container to carry them. The Opus variant stores no Sample Rate, so its pre-skip and its frame count are counts of frames at 48000 Hz, the rate that a decoder writes by default.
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
The `assets.toml` file that declares which processor makes a source file into an asset, and the settings that processor uses. The config at the root of the content tree is required, a config below it is optional, and a config overrides the one above it.
_Avoid_: manifest, import settings file, asset database

**Processor Settings**:
The typed values that a Content Config gives to one processor, which select how it works: the mip levels of an image, the bitrate of a sound, the defines of a shader. Each field has a default, or no default when it is required, and a shader stage is required because the source does not carry it.
_Avoid_: import options, metadata, parameters

**Processor Registry**:
The closed set of processors that a cook can select, one entry per processor. An entry names the processor, the Asset Type Id of its asset, the defaults of its Processor Settings, the field of each setting, and the way to build it. The caller builds the registry; no global holds it.
_Avoid_: processor factory, plugin list, service locator

**Cooker**:
The program that reads the content tree, imports every source file, and writes the Asset Files that the configs declare. It allocates the index of every Subasset that a processor requests.
_Avoid_: builder, asset builder, compiler

**Cooking**:
The process that turns the content tree into the Output Tree.
_Avoid_: build, asset build

**Cooked Asset**:
An Asset that a Cooker wrote into an Asset File, as opposed to the Content it came from.
_Avoid_: built asset, output asset

**Output Tree**:
The tree of Asset Files that a cook writes, at the mirror of the content tree. When a cook succeeds, every file in the tree is the Asset File of a source that cook cooked, and no other file is there: a source that the content tree no longer holds, and a source that a rule stops cooking, lose their Asset Files. A source that fails to cook keeps the Asset File that the last cook wrote for it, and the cook reports the failure. A cook leaves nothing else in it.
_Avoid_: output directory, build directory, dist folder

**Kept Asset File**:
The Asset File of a source that failed to cook, as the last cook that wrote it left it. It stays where it is until a later cook writes its source, or its source leaves the content tree.
_Avoid_: stale asset, leftover file, cached asset

**Extension Table**:
The table that maps the extension of a source file to the processor that cooks it. It lives in code and is the base layer of resolution, so a source that no rule names still cooks.
_Avoid_: format table, importer map, file kinds

**Dependency Context**:
The value that the Asset Cooker gives a processor, so the processor asks for an asset that it does not cook itself. A request returns the Asset Ref at once: the cooker allocates the Subasset index when the processor asks, resolves the settings of a referenced source from the Content Config that covers it, and gives one Subasset to two requests with equal settings. A request is identified by the path of the source that it reads, or, for a blob that a processor decoded, by the hash of its bytes. Two images of one source file stay two requests when their bytes differ, even when they carry one name, and two images with equal bytes give one Subasset.
_Avoid_: dependency manager, resolver, asset cache
