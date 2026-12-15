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
The category of what an importer reads from one source file: Source Model, Image Content, Font Content, Shader Content, or Audio Content. These are the kinds that the pipeline ships today, and the set is open, because a processor brings its own kind. A processor packs one Content value into one Member of one Bundle, with the Members that it requests, and the Processor Settings select what it writes, so one Content value gives one asset per set of settings.
_Avoid_: asset, payload

**Source Model**:
The neutral scene that the importer produces from one source file: a tree of nodes that reference one mesh table, plus the material table and the images those materials use, as bytes or as a URI. It carries no source-format vocabulary and no processing semantics, so one importer per format writes it and the processor reads it.
_Avoid_: intermediate representation, IR, scene graph, geometry content

**Image Content**:
The decoded pixels of one image, or of several images of one size and format as array layers, before a texel format is chosen. A standalone image file and an image inside a glTF file yield the same content, and a source that holds one image yields one layer.
_Avoid_: bitmap, image data

**Font Content**:
The parsed tables of one font file that a Font Asset needs: the metrics, the codepoint to glyph map, the advances, the outlines, and the kerning pairs. It carries no distance field and no atlas, so the processor reads the same content for every em and every Unicode zone.
_Avoid_: font file, font data, typeface

**Mesh**:
The geometry that one or more nodes draw, with its authored detail levels. A mesh is stored once and placed by every node that references it, a node references at most one, and a mesh lives inside a model. Processing never bakes a node transform, so a mesh keeps its geometry as authored.
_Avoid_: object, part, submesh, geometry

### Payload

**Model Asset**:
The packed payload that one Source Model value produces: one cooked Model, with its positions, its attributes, its indices, its materials and the images they read, its meshes, its Detail Levels and Meshlets, its Collision Groups, and its own Node tree. It holds everything that the Model needs to load alone, so it names no table above it and it holds no root list: node 0 is its root. The Model Processor is its only writer, and the cook requests the image of every material of it.
_Avoid_: geometry asset, model file, scene file, mesh file, model container asset

**Model Collection Asset**:
The packed payload that holds the Models of one Source Model value as Model Assets, one per Model, in source root order: a name and an Asset Ref to a Model Asset for each root of the source. It holds no geometry and reads no material. The collection processor is its only writer, and it is the one processor that names what it produces: every name of its payload is also the name of a Member of the bundle, so one Model of one source carries an address of its own. A root whose base name repeats the name of an earlier root is dropped with a warning, so one source defect does not stop the cook.
_Avoid_: model container, model container asset, geometry asset

**Model**:
One thing with render geometry, collision geometry, materials, and its node hierarchy: the meshes its nodes draw, the materials their primitives draw with, and the colliders its nodes carry. A Model Asset holds exactly one Model, so a reader reaches a Model through the Asset Ref that names it and not by an index.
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

**Image Asset Purpose**:
The use that the renderer makes of an Image Asset, which selects its Image Asset Format: color data read as sRGB, linear data read without a transfer function, or a tangent-space normal map read as two channels. A Root Declaration sets it, and a slot of a Material implies it.
_Avoid_: image type, color space, usage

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
The bytes of the Mip Levels of every layer of an Image Asset, in layer-major order and tightly packed: layer 0 with its whole mip chain, then layer 1 with its whole mip chain, so a level starts where the level above it ends and no byte lies between them.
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

### Font

**Font Asset**:
The packed payload that one Font Content value produces under one set of Processor Settings: the vertical metrics in em units, the space advance, the Distance Range as an em fraction, one Asset Ref to the Image Asset whose array layers are the atlas pages, the lookup index, the Glyphs, and the kerning pairs. It holds no em and no Zone, because the runtime scales by N pixels per em and the Zones select Glyphs only while the cook runs. A font that maps more than 5000 glyphs gives a Font Asset with no kerning pairs. The font processor is its only writer, and a reader reaches no font file at run time.
_Avoid_: font file, font texture, glyph atlas, typeface

**Zone**:
One named range of codepoints that the font processor holds Glyphs for, written as a name and a range in a Processor Setting. The name is a label only, the range selects the codepoints, and a codepoint that the font does not map, or that has no contour, gets no Glyph. A Zone exists only while the cook runs: the Font Asset holds no Zone.
_Avoid_: charset, Unicode block, codepage

**Glyph**:
One codepoint of a Font Asset: its codepoint, its advance and its plane bounds in em units, and the rectangle of its field on one Atlas Page. A codepoint with no contour gets no Glyph entry, so the Font Asset holds no rectangle and no advance for it: the space advance lives in the header instead.
_Avoid_: character, symbol, letter

**Distance Field**:
The per-glyph field that holds the distance from the outline edge, so one field draws the glyph at any size above its floor. Its width is the Distance Range in texels of the atlas, and the shader reads that range across the edge.
_Avoid_: signed distance field, MSDF, SDF, bitmap

**Distance Range**:
The width in texels of an Atlas Page of one Distance Field, laid on every side of the glyph box. The Font Asset stores it as an em fraction, so the runtime scales it by the pixels per em.
_Avoid_: pxrange, spread, field range

**Atlas Page**:
One array layer of the Image Asset that a Font Asset holds an Asset Ref to: a rectangle of texels that holds the rectangles of many Glyphs. A Font Asset whose Glyphs do not fit one page holds several pages, one layer each.
_Avoid_: font texture, glyph sheet, texture page

### Cook

**Asset Script**:
The Lua file that a cook executes to obtain the Mounts and the Bundles of a project: `assets.lua` at the project root by default, or another build script that the cook program's parameter names. It runs once in a fresh Lua state, before any other work of the cook, and it declares each Bundle through a `build` call.
_Avoid_: bundle config, content config, manifest, config file

**Build Script**:
A Lua module under the `build-scripts` directory that returns a function which builds a Root Declaration, or a part of one. It is where a default value or a derivation lives, and the Asset Script reaches it through `require`.
_Avoid_: helper script, preset, template, generator

**Build Map**:
The table that one `build` call gives for one Bundle: a key for each Root Asset that the Bundle declares and a Root Declaration as each value. Each key is the name of a Root Asset.
_Avoid_: build config, root list, declaration table

**Root Declaration**:
The table that states one Root Asset of one Bundle: its `source`, a Virtual Path, its `cook`, a processor of the Processor Registry, and its Processor Settings, flat and all stated. `source` and `cook` are reserved keys, so no Processor Settings field carries either name. The Asset Type Id follows from the processor, and the extension of the source selects nothing.
_Avoid_: root entry, asset info, import declaration, config block

**Bundle Name**:
The name that the Asset Script gives to a Bundle in a `build` call; it is an asset bundle name, not a path. One Bundle Name reaches one Bundle in every command of the Cooker, and a name that no `build` call declares names no Bundle, so a mistyped name fails before any work starts.
_Avoid_: bundle id, bundle key, bundle path, asset name

**Processor Settings**:
The typed values that a Root Declaration gives to one Root Asset, which select how its processor works: the mip levels of an image, the bitrate of a sound, the defines of a shader. The `cook` field of the Root Declaration names the processor, so the author states no second fact. Every setting is stated: no setting has a default in the cook, and the defaults that an author wants live in Build Scripts. A missing field and an unknown field both fail when the Root Declaration is read. One settings type belongs to exactly one processor, and the Asset Id depends on that rule: the id leaves the processor name out, so two processors that shared one settings type would give two assets one id.
_Avoid_: import options, metadata, parameters

**Processor Registry**:
The closed set of processors that a cook can select, one entry per processor. An entry names the processor, the Asset Type Id of its asset, the label that a report gives the asset, the field of each setting, and the way to build it. The crate builds the registry, and no global holds it. The registry holds one entry per settings type, so a settings type that two processors claim cannot exist.
_Avoid_: processor factory, plugin list, service locator

**Cooker**:
The tool that works with the Bundles of a project: it cooks them, prints what one holds, reports the Bundle Defects of one, and watches the project for a change. As it cooks, it executes the Asset Script, collects every Mount that the script declares and every Root Declaration of every Build Map, and writes one Bundle per Bundle Name. It gives every Member that a processor requests the Asset Id of its request. It collects before it builds, so a script error and a name that repeats across the project stop it before it writes any file, and it reports every Bundle that fails to cook.
_Avoid_: builder, asset builder, compiler

**Cooking**:
The process that turns the sources that the Root Declarations name into the Output Tree. It is the cook step alone: a Cooker that inspects, validates or watches does not cook.
_Avoid_: build, asset build

**Task**:
One asset to cook: what it says about that asset, and how it packs it. A Task names the Asset Id that it answers, the source and the subject that a failure names, the processor, the name that the payload it cooks carries, and the Read Set that it fills, and it holds the Content that it packs. The sequence that a bake runs is the cook's and not the Task's, so no Task can restate it.
_Avoid_: job, work item, unit of work

**Wave**:
The set of Tasks that cook at one time, keyed by Asset Id. The Root Assets are the first wave, and what a wave asks for becomes the next one, so a wave settles before the next one starts and one Asset Id enters one wave at most.
_Avoid_: batch, round, phase

**Cook Mode**:
The property of one cook that selects the form that it writes: Debug or Release. It is not the set of Bundles that a cook builds: that is the Cook Selection. A Debug cook writes a Debug Bundle per Bundle Name and sets the `DEBUG` global of the Asset Script to true; a Release cook writes a Bundle and sets it to false. The mode reaches no processor and no Asset Id itself: the Asset Id follows from the Processor Settings that the script derives from `DEBUG`.
_Avoid_: debug flag, dev mode, profile, build type

**Cook Selection**:
The set of Bundles that one cook builds. A cook runs the Asset Script for the whole project whatever the selection holds, and the sweep keeps the Bundle of every Bundle Name that the plan holds, so a Cook Selection decides what a cook writes and never what the sweep keeps.
_Avoid_: bundle filter, cook target, cook set, subset

**Cooked Asset**:
An Asset that a Cooker wrote into a Bundle, as opposed to the Content it came from.
_Avoid_: built asset, output asset

**Read Set**:
The files that one import read: the source file that its Root Declaration names, and every include, buffer, or image that it read beside that file. A cook keys a Member by its Read Set, so a changed include or a changed buffer packs the Member again. A file that two Members read is hashed once per cook.
_Avoid_: dependency list, watched files, source list

**Source Hash**:
The hash of the bytes of one file, which a cook records for every file that a Member was packed from. A cook packs a Member again when the hash of a file that it was packed from differs from its Bundle Record, and it leaves a Member whose files all match as they stand.
_Avoid_: checksum, fingerprint, content hash, mtime

**Output Tree**:
The tree of Bundles and Debug Bundles that a cook writes. A cook writes the form that its Cook Mode selects for every Bundle that it cooks, and it leaves the other form of that Bundle in place, so a Bundle and a Debug Bundle of one Bundle Name lie side by side. When a cook succeeds, every Bundle and every Debug Bundle in the tree is the one of a Bundle Name that the Asset Script declares: a name that the script no longer declares loses both forms. A Bundle that fails to cook keeps the form that the last cook of its mode wrote for it, and the cook reports the failure. A cook leaves nothing else in it, and a sweep that removes a file leaves the directory that held it in place.
_Avoid_: output directory, build directory, dist folder

**Kept Bundle**:
The Bundle, or the Debug Bundle, of a Bundle Name that a cook of its Cook Mode failed to cook, as the last cook of that mode left it. It stays where it is until a later cook of that mode writes it, or the Asset Script no longer declares its Bundle Name.
_Avoid_: stale asset, leftover file, cached asset

**Current**:
The state of a Member of a Debug Bundle whose Bundle Record still describes it: its row exists, its Debug Mode Asset exists, and every file that it was packed from hashes as the record says. A Debug cook writes no bytes for a current Member, and it keeps the file and the row that the last cook wrote for it.
_Avoid_: kept member, cached member, unchanged member, up to date

**Dependency Context**:
The value that the Cooker gives a processor, so the processor asks for an asset that it does not cook itself. A processor asks by naming the source file, the processor and the settings, and the context records the request as given and returns the Asset Ref at once, reading no bytes. The context resolves no processor and no settings, so no Root Declaration decides the identity of an asset on the processor's behalf. The context holds the Members that its processor asked for, in the order that it asked for them, and nothing is shared between contexts, so a Task reaches no other Task's list. Every request belongs to the Bundle under construction, so a reference never leaves the Bundle that holds it. The Cooker queues what a Task asked for in the next wave, and an Asset Id that it has queued already asks for nothing, so two Members that ask for each other build. Two requests that name one source give two Members when their settings differ and one Member when they do not.
_Avoid_: dependency manager, resolver, asset cache, request set

**Cook Report**:
The value that the Cooker reports to as it works: that a cook started, that one Bundle started, that one Member settled with its Asset Id, its source, whether it packed or was current and how long it took, that one Member failed with its Asset Id, its source, its Bundle and its reason, that one Bundle finished with its counts, its Member count and how long it took, and that the cook finished with how long it took. Every event carries the moment it happened as an offset from the start of the cook. A cook that names no report reports nothing, no event reaches a byte of a Bundle, and the report does not judge the cook, so a report can change nothing that the cook writes.
_Avoid_: cook log, progress bar, event bus, observer

**Cook Outcome**:
The answer that a cook gives: the Bundles that it wrote, with the counts of their Members, and the Members that failed with their Asset Id, their source, their Bundle and the reason. A Debug cook answers a Member that fails with its Bundle, because the Bundle still commits. A Release cook answers such a failure as a failed Bundle, because one failed Member fails the whole Bundle.
_Avoid_: cook result, report, summary

**Bundle Defect**:
A reason that a Bundle is not sound: the Bundle does not open, an Asset Ref reaches no Member of the Bundle or reaches a Member of another Asset Type Id, a Root Asset that the Bundle declares is absent from the Bundle, or no Root Asset reaches a Member. A validation reports every Bundle Defect of a Bundle, and a source that changed after the cook is no Bundle Defect.
_Avoid_: validation error, warning, failure, problem

**Watch**:
A run of the Cooker that waits for a change of the content, of the Asset Script or of a Build Script and cooks the whole project again in Debug Cook Mode, so a change of a source never rewrites the Bundle file that a game loads. It ignores every change below the Output Tree, which the tool writes itself. A Watch decides when a cook starts and nothing else: the Bundle Record of every Debug Bundle still decides what that cook packs.
_Avoid_: watcher, hot reload, live reload, auto cook
