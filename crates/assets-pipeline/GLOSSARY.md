# Assets Pipeline

Imports source content and processes it into runtime assets. Owns the geometry payload: the models, meshes, detail levels, meshlets, and colliders one source file becomes, and the steps that pack them.

## Language

### Payload

**Geometry Asset**:
The packed payload that one source file and one import settings value produce. It holds every model, mesh, material, and collider of the source, and the importer is its only writer.
_Avoid_: mesh file, model file, scene file

**Model**:
One root of the source scene with its node forest and the meshes its nodes draw. Model names are unique in the payload.
_Avoid_: scene, hierarchy, prefab

**Node**:
One named point of a model forest with a local transform and links to its first child and its next sibling. A node draws no mesh, one mesh, or several meshes.
_Avoid_: bone, joint, transform, object

**Mesh**:
The geometry that one or more nodes draw, with its authored detail levels. A mesh keeps its geometry in node space, so an import never bakes a node transform.
_Avoid_: object, part, submesh

**Detail Level**:
One authored stage of a mesh, drawn while the mesh covers the screen height of its threshold. A level carries either meshlets or no geometry at all.
_Avoid_: LOD, level of detail, mip

**Threshold**:
The screen height at which a detail level starts to draw, as a percentage from 0 through 100. Thresholds descend strictly inside one mesh, so the last level sits at 0.
_Avoid_: screen size, switch distance, bias

**Primitive**:
One triangle list of a detail level that names one material. A meshlet never spans two primitives.
_Avoid_: draw call, batch, submesh

**Material**:
The surface values one or more primitives draw with. Materials are asset-global and a meshlet names one by index. Every source material produces one material, and equal materials stay separate.
_Avoid_: shader, texture set

**Meshlet**:
A small group of triangles that a detail level draws as one unit, with one vertex window, one strip, one material, one bounds sphere, and one cull cone. A meshlet holds at most 256 vertices and 256 primitives.
_Avoid_: cluster, batch, chunk

**Strip**:
The one triangle strip that a meshlet stores, as one-byte indices local to its vertex window. Its index count is its primitive count plus two.
_Avoid_: index list, fan, triangle list

**Vertex Window**:
The run of positions that one meshlet reads, from its first vertex up to the largest index of its strip plus one. Windows do not overlap, so a vertex that two meshlets share is stored twice.
_Avoid_: vertex range, vertex list, offset

**Position Scale**:
The power of two at or above the largest absolute position component of one detail level, and never below 1.0. A stored position divided by 32767 and multiplied by the scale restores the source position.
_Avoid_: normalization factor, quantization range, unit scale

**UV Scale**:
The power of two at or above the largest absolute UV component of one detail level, and never below 1.0. It is stored beside the position scale and restores a UV the same way.
_Avoid_: texture scale, uv factor

**Bounds Sphere**:
The sphere that encloses every vertex of what it covers: one meshlet, or one whole mesh across all of its detail levels.
_Avoid_: bounding sphere, bounding volume, AABB

**Cull Cone**:
The normal cone of one meshlet: its apex, its unit axis, and the cosine of its half-angle. A cutoff of 1.0 marks a cone that culls nothing.
_Avoid_: backface cone, cone culling data, cone

### Collision

**Collision Group**:
The contiguous run of collision hulls that one node carries, referenced from that node by index. A node carries at most one collision group.
_Avoid_: collision set, collider list

**Collider**:
The collision of one node, as its collision group: one collision hull per primitive of the mesh that node carries, so a compound source stays compound. A collider keeps the space of its own node, so two nodes that collide the same way share nothing.
_Avoid_: collision shape, physics body, collider set

**Collision Hull**:
One convex, outward-wound triangle hull of a collision group, with float positions in node space and 16-bit local indices. A concave collision source becomes its collision hull at import.
_Avoid_: convex hull, hitbox, collision mesh

### Import

**Weld**:
The import step that merges vertices with equal position, normal, and UV, so every duplicate that the source stores becomes one vertex.
_Avoid_: merge, deduplicate, optimize vertices

**Tangent Space**:
The frame the import generates for one vertex: a unit tangent, orthogonal to the vertex normal, stored as an octahedral pair beside a bitangent handedness sign.
_Avoid_: bitangent, TBN, tangent basis
