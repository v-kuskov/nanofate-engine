# Ray Tracing

This document collects the design space of hardware ray tracing at the backend level.
It records what other engines expose, which parts of that surface the backend wants, and which
parts belong to the layer above the backend.
The document gives no final decision for every item.
Section 9 lists the items that need a decision.

The terms follow `crates/backend/GLOSSARY.md`.

## 1. Scope

The backend gives one abstraction over Vulkan.
The caller writes engine code against it.
The caller owns resource lifetime.
The backend does not protect the caller from a missing barrier or a stale handle.

This document keeps the same rules.
An item is a backend concern when the Gpu needs the value to accept a command.
An item is a game concern when the game owns the policy.

## 2. Terms

**Acceleration Structure**
The geometry a trace walks, held in Gpu memory a Build writes.

**Bottom-level Acceleration Structure**
An Acceleration Structure of triangles.

**Top-level Acceleration Structure**
An Acceleration Structure of Instances.

**Instance**
One Acceleration Structure placed in the scene by a transform.

**Build**
The Gpu work that fills an Acceleration Structure.

**Trace**
One run of a Ray Tracing Pipeline over a grid of rays.

**Shader Group**
One group of shaders a Trace runs: ray generation, miss, hit, or callable.

**Shader Binding Table**
The buffer a Trace reads to find the Shader Group that runs for each ray.

**Ray Query**
A ray traversal that a shader starts and reads itself, with no Shader Binding Table.

## 3. Build of Acceleration Structures

One Build takes four inputs:

- the Acceleration Structure to write,
- the geometry the structure was declared with,
- scratch memory for the Build,
- the Build flags.

The geometry and the Build flags live in the declaration, which the caller keeps.
The Acceleration Structure holds only the Gpu resource, so a Build entry names the structure, its scratch, and the declaration.

### 3.1 Batched Builds

Vulkan accepts an array of Builds in one command.
`vkCmdBuildAccelerationStructuresKHR` takes `geometryCount` infos and one range array for each info.

A batch gives three results:

- one command instead of one command per structure,
- one scratch buffer for the whole batch,
- one barrier pair for the whole batch.

A batch costs one rule.
The Gpu can run the Builds of one batch in any order.
A Top-level Structure in a batch cannot read a Bottom-level Structure that the same batch writes.
The caller must use two batches for that case.

A single Build is a batch of one.

### 3.2 Alignment Rules

The Gpu rejects a Build when an address is not aligned.
The table lists every alignment rule for a Build.

| Value | Alignment | Where it comes from |
| --- | --- | --- |
| Scratch address | `minAccelerationStructureScratchOffsetAlignment` | Gpu property, a power of two |
| Vertex data address | Component size of the vertex format: 4 bytes for `f32` positions, 2 bytes for `f16` and `snorm16` positions | Spec VUID 03711 |
| Index data address | 4 bytes for `u32` indices | Spec VUID 03712 |
| Instance data address | 16 bytes | Spec VUID 03715 |
| Transform data address | 16 bytes | Spec VUID 03810 |
| Offset of the structure in its storage Buffer | 256 bytes | Spec VUID 03734 |

Two consequences follow.

First, the backend must read `minAccelerationStructureScratchOffsetAlignment` from the Gpu.
No query exists for it today.
A caller that carves scratch slices from one Buffer cannot find the value alone.

Second, a Buffer Slice with an arbitrary offset can break the vertex, index, and instance rules.
The backend must check the resolved address, not the size.

The storage offset rule does not apply today, because the backend gives each structure its own Buffer at offset zero.
The rule becomes active if the backend packs many structures into one Buffer.

### 3.3 Build Flags

The flags change the Build result, and the Gpu records them at creation.
A structure cannot change its flags later.

| Flag | Effect |
| --- | --- |
| `PREFER_FAST_TRACE` | The Build is slower. Traversal is faster. Use for static geometry. |
| `PREFER_FAST_BUILD` | The Build is faster. Traversal is slower. Use for geometry that changes each frame. |
| `ALLOW_UPDATE` | The structure accepts an update Build later. See section 3.4. |
| `ALLOW_COMPACTION` | The structure accepts a compaction copy later. See section 3.5. |
| `LOW_MEMORY` | The Gpu trades speed for memory. |

The size query must use the same flags as the Build.
A structure built with flags outside the size query has no correct size.

### 3.4 Update and Rebuild

The caller has three ways to change a structure.

**Rebuild.**
The caller records a normal Build into the same structure.
This works for any change.
The structure keeps its handle.
The size stays valid, because the geometry counts do not change.

**Update.**
The caller records a Build with mode `UPDATE` and names the same structure as source and destination.
The Gpu keeps the tree shape and recomputes the bounds.
This is cheaper than a rebuild.
It needs `ALLOW_UPDATE` at creation.
It has limits:
- Each primitive count must have the value it had at the last Build.
- Each index value must be the same as at the last Build.
- Only the vertex positions may change.
- The update result can have a worse tree shape after a large position change.

The Gpu cannot make an inactive primitive active in an update.
A geometry that becomes visible needs a rebuild.

An update suits skinned and morphed meshes.
A Top-level Structure can take an update when only the transforms change.
Many implementations still rebuild the Top-level Structure each frame, because the tree degrades.

**Compact.**
See section 3.5.

The caller does not create a new structure for a rebuild or an update.

### 3.5 Compaction

A Build sizes the structure for the worst case.
Compaction copies the structure into a smaller storage buffer.

The sequence is:

1. Create the structure with `ALLOW_COMPACTION`.
2. Build the structure.
3. Record a query for the compacted size into a query pool.
4. Read the query result after the Gpu finishes the frame.
5. Create a second structure with the compacted size.
6. Record a copy from the first structure to the second, with mode `COMPACT`.
7. Replace the handle.
8. Destroy the first structure.

The backend has no query pool today.
Compaction needs one, or a download Buffer and a fence.
Compaction also spans two frames, so the caller must keep the first structure alive across the wait.

Compaction saves memory and traversal bandwidth.
A small dungeon with a few thousand meshes gains less than a large world.
The flag costs nothing when it is absent.

## 4. Geometry

### 4.1 Geometry Flags

A geometry flag changes how the Gpu traverses one geometry.

| Flag | Effect |
| --- | --- |
| `OPAQUE` | The geometry never runs an any-hit shader. The Gpu can stop at the first hit. |
| `NO_DUPLICATE_ANY_HIT_INVOCATION` | The Gpu runs an any-hit shader at most one time for each primitive. |

`OPAQUE` is the important flag.
Most dungeon geometry is opaque.
Without the flag, the Gpu can run an any-hit shader for each hit, and traversal is slower.

`NO_DUPLICATE_ANY_HIT_INVOCATION` protects an any-hit shader that changes state.
The Gpu can report the same primitive two times without the flag.

### 4.2 Instance Flags

An Instance flag overrides a geometry flag for the Instances of one Top-level Structure.

| Flag | Effect |
| --- | --- |
| `TRIANGLE_FACING_CULL_DISABLE` | The Gpu does not cull a triangle by its facing. |
| `TRIANGLE_FLIP_FACING` | The Gpu inverts the facing test. |
| `FORCE_OPAQUE` | All geometry of this Instance acts as `OPAQUE`. |
| `FORCE_NO_OPAQUE` | All geometry of this Instance ignores `OPAQUE`. |

`FORCE_OPAQUE` and `FORCE_NO_OPAQUE` cannot be set together.

An opacity micromap adds more Instance flags.
This backend does not support opacity micromaps.

### 4.3 Multi-geometry Bottom-level Structure

A Bottom-level Structure can hold more than one geometry.
Vulkan takes an array of geometries for one Build.
Each geometry has its own vertex Buffer, index Buffer, vertex format, and flags.
A geometry can also hold axis-aligned boxes instead of triangles.

A shader reads the index of the geometry that a ray hits.
The index is the position in the array.
The shader also reads the index of the primitive inside that geometry.

Multi-geometry suits a mesh with more than one material.
The caller makes one geometry for each material range.
The hit shader reads the geometry index and selects the material data.
The caller then needs one Bottom-level Structure for each mesh, not one for each material.

Two limits apply.
The Gpu has a limit on the geometry count.
The size query needs one primitive count for each geometry.

Multi-geometry does not change Shader Group selection.
The Instance selects the Shader Group, not the geometry.

## 5. Shader Binding Table

The Shader Binding Table holds one record for each Shader Group.
A record holds the shader handle and the local data of that group.
Vulkan groups the records into four regions: ray generation, miss, hit, and callable.
The Trace names four regions, with a start address and a stride for each region.

### 5.1 Pipeline-owned Table

The backend builds the table inside Ray Tracing Pipeline creation and keeps it with the pipeline.
The Trace names the pipeline only.

This design is small and has no extra handle.
It has one limit.
The caller cannot change the table between two Traces of one pipeline.

The alternative is a separate table object, built from a pipeline.
The caller then passes the table to the Trace.
This costs one handle and one more object.

### 5.2 Hit Group Addressing

An Instance selects its hit record.
The Instance record holds an offset, and the Gpu adds the offset to the hit region start.

The offset is a record index, not a Shader Group index.
The hit region holds the hit groups only, in declaration order.
A caller that declares groups `[raygen, miss, hit_a, hit_b]` must pass `1` for `hit_b`.

The backend must give the caller this index.
Otherwise the caller counts hit groups by hand and breaks after a declaration change.

Two addressing schemes exist for the offset:

**Per geometry.**
The offset comes from the geometry index of the Bottom-level Structure.

**Per instance.**
The offset comes from the Instance, and each Instance can name a different hit group.

A third scheme uses the callable region, where the shader selects the record by index.

### 5.3 Declarative Binding Table

A declarative binding table is a host-side description of the table.
The caller states which shader handles which ray type for which geometry.
The library lays out the records.

The description has three axes:

- the ray type: a primary ray, a shadow ray, a reflection ray,
- the geometry or the Instance,
- the shader.

The caller writes, in effect: "for a shadow ray on the stone geometry, use the stone shadow shader".

The library then does four jobs:

- it numbers the records,
- it writes each record into the table,
- it computes the region offsets and strides,
- it computes the offset that each Instance needs.

The gains are:

- the caller never computes a record index,
- a change of the shader list cannot break the caller,
- the table is data, so a tool can print it,
- the table is per Trace, so one pipeline can serve many tables.

The costs are:

- one more object with its own lifetime,
- one more place to cache, because a table rebuild is not free,
- the library owns layout, so the caller cannot hand-write a record.

### 5.4 Index Addressing

Index addressing is the alternative.
The caller gets the four regions and writes the offsets itself.
The backend exposes the region addresses, the strides, and the hit record index of each Shader Group.
The caller computes the offset for each Instance and passes the offsets to the Trace.

The gains are:

- no new object,
- the caller has full control,
- the cost is zero when the scene uses one hit group.

The costs are:

- the caller repeats the arithmetic at every call site,
- a wrong offset gives a wrong shader with no error,
- the caller must know the declaration order of the groups.

### 5.5 Comparison

| | Declarative table | Index addressing |
| --- | --- | --- |
| Backend surface | one table type, one build call | four regions, one index query |
| Caller work | describe the table once | compute offsets at each call |
| Error mode | a missing entry is a build error | a wrong offset is silent |
| Per-Trace variation | natural | needs a manual rebuild |
| Cost for one hit group | an object with no use | nothing |

The two schemes are not exclusive.
A backend can expose index addressing and let the game build a declarative table on top.

## 6. Trace Dispatch

A Trace names the pipeline, the Descriptors, and the grid of rays.

### 6.1 Ray Generation Selection

A Trace starts at one ray generation record.
The region start selects it.
A pipeline with one ray generation group has no choice.
A pipeline with more than one ray generation group needs a record index at the Trace.

The backend rejects more than one ray generation group today.
A second ray generation group becomes reachable when the Trace names a record index.

### 6.2 Dispatch Limits

The Gpu has a limit on the ray count of one Trace: `maxRayDispatchInvocationCount`.
An oversized Trace has no defined result.
The backend can check the product of the grid dimensions against the limit.
A validation layer also reports the error.

## 7. Ray Query

### 7.1 Definition

A Ray Query is a ray traversal inside a shader.
The shader starts the traversal, steps it, and reads the result.
The shader stage can be compute, fragment, or vertex.

A Ray Query needs the Acceleration Structure and the ray query extension.
It needs no Ray Tracing Pipeline, no Shader Binding Table, and no Shader Group.
The shader reads the hit itself: distance, primitive index, geometry index, Instance index, and the object-to-world transform.

The shader steps the traversal in a loop.
A loop can stop at the first hit or collect many hits.
The shader decides.

### 7.2 Comparison with the Pipeline Model

| | Ray Tracing Pipeline | Ray Query |
| --- | --- | --- |
| Entry point | a ray generation shader | the shader that starts the query |
| Table | a Shader Binding Table | none |
| Hit code | a hit shader, selected by the Instance | inline in the same shader |
| Recursion | the Gpu calls the next shader | a loop in the shader |
| Payload | a shader variable, passed between shaders | a local variable |
| Pipeline object | a Ray Tracing Pipeline | a compute or graphics pipeline |
| Shader model | separate shader stages | one shader |

The pipeline model suits a large shader library, where a hit shader is shared by many passes.
The query model suits one effect, where the traversal is short and the hit code is small.

Most engines that ship ray traced shadows, ambient occlusion, and reflections use the query model.
The traversal is short, the hit code is a few lines, and the pass is a compute pass.
The pipeline model pays off for path tracing, where shaders call each other and a payload carries state across bounces.

The backend enables the acceleration structure and ray tracing pipeline extensions today.
It does not enable the ray query extension.
The ray query extension adds one extension name and one feature bit.
It adds no new type to the backend.

## 8. Layer Above the Backend

The backend gives structures, builds, and traces.
It does not track a scene.
Every implementation of this layer puts the scene logic in the renderer, not in the graphics API.

### 8.1 Structure Ownership

The usual split is:

- one Bottom-level Structure for each mesh,
- one Top-level Structure for the scene,
- one Buffer of Instances for the Top-level Structure.

A mesh with more than one material can hold one Bottom-level Structure with many geometries, or one structure for each material range.
The first choice keeps one structure for each mesh.

The renderer must handle two cases:

- the mesh data changes,
- the mesh is destroyed.

The first case needs a rebuild or an update.
The second case needs a barrier and a deferred destroy.

### 8.2 Rebuild Policy

A Top-level Structure rebuild costs time.
The renderer must decide when to rebuild it.

The inputs to the decision are:

- an Instance was added or removed,
- an Instance transform changed,
- a Bottom-level Structure was built or updated,
- the material data changed.

A simple policy rebuilds the structure each frame.
A cheaper policy rebuilds when one input changes, and also while any Instance moved in a recent time window.
The time window covers a slow-moving object.

An update is possible when only the transforms changed.
Most implementations rebuild instead, because the tree degrades after many updates.

The geometry case is different.
A static mesh needs one Build.
A skinned mesh needs an update each frame.
A destroyed mesh needs no Build.

### 8.3 Instance Payload

The Instance record holds 24 bits of caller data.
The shader reads the value back after a hit.
The usual value is an index into a table of material or geometry data.

The renderer must keep that table in step with the Instance list.
The two lists are written together, and the table index is the same value in both.

The Instance record also holds an 8-bit mask.
A Trace passes a mask, and the Gpu skips an Instance whose mask has no common bit.
The usual use is a layer mask, so a shadow Trace skips Instances that cast no shadow.

## 9. Decision List

The list below gives the state of each decision.
"Done" means the backend has it.

1. **Batched Builds.** Done: `CommandBuffer::build_acceleration_structures` takes `AccelerationStructureBuild` entries.
2. **Scratch alignment.** Done: `GraphicsLimits::scratch_alignment`, checked when the Build is recorded.
3. **Address checks.** Done: the vertex, index, and instance addresses are checked when a size is queried.
4. **Build flags.** Done: `BuildFlags` on the declaration, which every Build names, so the size query and the Build agree.
5. **Update mode.** Open. It needs item 4. Cost: one enum and one field in the size query.
6. **Geometry flags.** Done: `GeometryFlags` on `TrianglesGeometry`.
7. **Multi-geometry.** Done: the declaration takes a slice of `TrianglesGeometry`.
8. **Hit record index.** Open. A caller cannot compute the record a Shader Group occupies, so `shader_binding_table_record` is hard to use. Cost: one query function.
9. **Ray generation index.** Open. The pipeline refuses more than one ray generation group, so a Trace names none. Cost: one parameter.
10. **Dispatch limit.** Done: the ray count of a Trace is checked against `GraphicsLimits::max_ray_count`.
11. **Ray query.** Done: the extension and the feature are enabled, and ray tracing needs both.
12. **Compaction.** Open. It needs query pools first. Cost: a new resource type.
13. **Separate table object.** Open. The table stays inside the Ray Tracing Pipeline. Cost: one handle.
14. **Scene layer.** Open. It belongs in the game crate. Cost: a new module.

## 10. References

- `docs/vulkan/chapters/accelstructures.md` — Build commands, geometry, instances, flags.
- `docs/vulkan/chapters/raytracing.md` — Ray Tracing Pipeline, Shader Binding Table, Trace.
- `docs/vulkan/chapters/raytraversal.md` — Traversal, hit reporting, facing.
- `docs/vulkan/chapters/limits.md` — `minAccelerationStructureScratchOffsetAlignment`.
- `docs/vulkan/chapters/resources.md` — Structure creation, geometry flags.
- `crates/backend/GLOSSARY.md` — Backend terms.
