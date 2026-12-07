# Geometry asset — spec

This spec defines the binary payload of one geometry source file and the processing that produces it; it does not define how a source file is read, and it does not define how the payload is loaded, culled, drawn, or traced at runtime.

## Intent

A source file must become one deterministic payload that holds models, node hierarchies, meshes with authored detail levels, meshlets, colliders, materials, and names. The payload must store meshlet geometry as one-byte triangle strips and restore positions and UVs from a power-of-two normalization. The processor is the only writer; the loader trusts it. The importer carries the source data without giving it meaning; the processor gives it meaning.

## Non-goals

- It does not define how a source file is read; the geometry importer spec owns that.
- It does not define runtime residency, buffer upload, resource slots, or streaming.
- It does not define detail-level selection, frustum culling, cone culling, Hi-Z culling, or mesh and task dispatch.
- It does not define acceleration structures, ray tracing pipelines, traces, or the shader binding table; the payload keeps strips and positions from which a trace structure is derivable later.
- It does not define the 8-bit storage device feature; the payload stores one-byte local indices, and the runtime feature that reads them is separate.
- It does not define skins, morph targets, animation, inverse bind matrices, or animation triggers.
- It does not generate detail levels; every level is authored.
- It does not define image import, image decoding, texture compression, or the pack format; texture identifiers are produced by a separate system.
- It does not define alpha blending, double-sided rendering, sampler state, UV set selection, normal-map scale, or occlusion strength.
- It does not define physics solving, hull merging, contact generation, or collision queries.
- It does not validate or repair a payload at load.
- It does not define a text format, an editor, or partial reads; one payload is read whole.

## Requirements

- **R1** — The processor MUST write one payload per content value and import settings, and the same content and settings MUST produce byte-identical payloads. *Check:* `geometry::import_is_deterministic`
- **R2** — The asset system MUST write a format version into every payload, and MUST reject a payload whose version differs from the version the reader requires. The gate belongs to the asset system, so a concrete asset type MUST NOT carry a version requirement of its own. *Check:* `assets::payload_of_another_version_is_rejected`
- **R3** — Every range in the payload MUST have exactly one owner: detail levels one mesh, meshes one model, meshlets one detail level, hulls one collision group, collision groups one model; a range MUST NOT be referenced by two owners. *Check:* `geometry::ranges_have_one_owner`
- **R4** — A model MUST be one root of the scene, model names MUST be unique in the payload, and two roots with the same name MUST fail processing. *Check:* `geometry::model_names_are_unique`
- **R5** — A node MUST carry a name and a local transform; sibling and child links MUST form a forest with explicit roots; every node MUST be reachable from a root exactly once; a node MAY draw no mesh or one mesh, and a node MAY carry one collision group without drawing a mesh. *Check:* `geometry::node_links_form_a_forest`
- **R6** — Mesh geometry and bounds MUST be stored as authored, in the space of that geometry; the processor MUST NOT bake a node transform; two nodes that reference one geometry MUST share one stored mesh. *Check:* `geometry::one_mesh_two_nodes`
- **R7** — A detail level MUST have a threshold in 0..=100 as percent of screen height, and the processor MUST be what guarantees that range; thresholds MUST be strictly descending and unique inside one mesh; a level with no geometry MUST be allowed only as the last level; a source name with no threshold suffix MUST mean 0. The percentage MUST be measured as the projected diameter of the mesh's bounds sphere. *Check:* `geometry::detail_thresholds_are_descending`
- **R8** — Each detail level's geometry MUST be normalized by one power-of-two scale computed from the largest absolute position component of that geometry; the scale MUST be at least 1.0 and MUST be shared by every meshlet of that level. *Check:* `geometry::scale_is_per_detail_geometry`
- **R9** — Positions MUST be stored as signed 16-bit values that map to [-1, 1] after division by the level's scale; restore MUST multiply by scale/32767; no centre or offset is stored; the round-trip error MUST be at most scale/32767 per component. *Check:* `geometry::position_round_trip`
- **R10** — UVs MUST use the same normalization with their own power-of-two scale per detail level, and the round-trip error MUST be at most scale/32767 per axis. *Check:* `geometry::uv_round_trip`
- **R11** — Normals and tangents MUST be unit vectors stored as octahedral 16-bit pairs, the bitangent sign MUST be stored as one signed byte, and a restored vector MUST be within 2/32767 of its source per component. *Check:* `geometry::normal_tangent_round_trip`
- **R12** — A detail level MUST be a contiguous range of meshlets, and each meshlet MUST carry one vertex window, one strip, one material index, and one bounds entry. *Check:* `geometry::meshlet_ranges_are_contiguous`
- **R13** — A meshlet MUST store exactly one triangle strip; its index byte count MUST be its primitive count plus two; every index MUST be one byte and local to the meshlet's vertex window; the window MUST be the largest local index plus one, and the stored vertex count MUST equal the window size. *Check:* `geometry::strip_layout`
- **R14** — A meshlet MUST NOT exceed 256 vertices or 256 primitives; the processor MUST target 64 vertices and 126 triangles; a cluster that exceeds 256 primitives after stripification MUST be split and stripified again. *Check:* `geometry::meshlet_limits`
- **R15** — Vertices MUST be duplicated per meshlet, vertex windows MUST NOT overlap, and no per-meshlet vertex list is stored. *Check:* `geometry::vertex_windows_are_disjoint`
- **R16** — Each meshlet MUST store a bounds sphere that encloses every vertex of its vertex window, and a cull cone with apex, unit axis, and cutoff cosine computed from its non-degenerate triangles; a cutoff of 1.0 MUST mean the cone is unused. Both MUST be stored relative to the bounds sphere of the owning mesh, and the stored sphere MUST still enclose every window vertex. *Check:* `geometry::meshlet_bounds`
- **R17** — A node MUST carry at most one collision group; a collision group MUST hold a contiguous range of one or more convex hulls, and each hull MUST belong to exactly one group; two nodes that carry one collision object MUST share one group. *Check:* `geometry::colliders_are_node_owned`
- **R18** — Each hull MUST be convex, wound outward, and stored with 32-bit float vertices in the space of the first node that carries the group and 16-bit local triangle indices; the hull's vertex window MUST be its largest index plus one; no vertex count is stored. *Check:* `geometry::hull_layout`
- **R19** — A convex hull MUST replace each primitive of the collision source during processing, and a primitive with fewer than four non-coplanar vertices MUST fail processing. *Check:* `geometry::concave_collision_becomes_convex`
- **R20** — A collision object MUST be named with the `COL-` prefix, MUST NOT be a scene root, and MUST NOT have children. It MUST carry a mesh with at least one triangle, it MUST become one collision group of its model, and each of its primitives MUST become one hull of that group. A collision object MUST NOT be resolved to a mesh by name. *Check:* `geometry::collision_names`
- **R21** — Materials MUST be asset-global and referenced by one index per meshlet; a meshlet MUST NOT span two materials; every source material MUST produce one material, and equal materials MUST NOT be merged. *Check:* `geometry::materials_are_global`
- **R22** — A material MUST carry a name, base color, emissive color, metallic, roughness, and emissive power, plus optional base-color, metallic-roughness, normal, occlusion, and emissive image identifiers; its name MUST be stored at the material's own index; it MUST NOT carry alpha mode, double-sided state, sampler state, UV set, normal scale, or occlusion strength. *Check:* `geometry::material_fields_round_trip`
- **R23** — The processor MUST weld vertices with equal position, normal, and UV, MUST generate tangents, and MUST write strips that reconstruct every non-degenerate source triangle. *Check:* `geometry::welded_vertices_are_merged`
- **R24** — The processor MUST NOT generate a detail level; every detail level MUST come from a named source object. *Check:* `geometry::authored_levels_only`
- **R25** — A primitive that names no material MUST receive a default material. *Check:* `geometry::missing_material_gets_a_default`
- **R26** — Every content node MUST become one node of its model. A node that draws a mesh and is not a collision object MUST take the name of the source object without its threshold suffix; a folded detail member MUST become no node, and its threshold MUST join the mesh of the node that carries it. A stored node's parent MUST be the stored node of its content parent, its children MUST keep source order, and its transform MUST stay the local transform of the content node relative to that parent. *Check:* `geometry::node_hierarchy_mirrors_content`
- **R27** — The payload MUST keep, for every detail level, the strip indices and positions needed to reconstruct every non-degenerate triangle of that level, and it MUST NOT store a separate ray-tracing geometry. *Check:* `geometry::strips_reconstruct_source_triangles`
- **R28** — Each mesh MUST store one bounds sphere in node space that encloses every vertex of every detail level of that mesh. *Check:* `geometry::mesh_bounds_cover_all_details`
- **R29** — The processor MUST store one image identifier per material image and MUST NOT read image bytes, and an unavailable image MUST NOT fail processing. *Check:* `geometry::a_missing_image_keeps_the_identifier`
- **R30** — The processor MUST compute a normal for every vertex of a primitive whose source carries no normals, from the triangles that touch that vertex, and the computed normal MUST be a unit vector. *Check:* `geometry::missing_normals_are_computed`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | one content value and one settings value | process twice | both payloads are byte-identical |
| AC2 | R2 | a payload written with version N | load it with a reader that requires version N+1 | version-mismatch error, and no payload is returned |
| AC3 | R3 | a source with two meshes, each with two detail levels | import | every detail range belongs to exactly one mesh, and no range overlaps another |
| AC4 | R4 | two scene roots both named `A` | import | duplicate-model-name error, and no payload is written |
| AC5 | R5 | a model with a group node, a mesh node, an empty node, and a collision object | import | both roots and every link are present, every node is reached once, and the empty node owns no mesh and no collision group |
| AC6 | R6 | one glTF mesh referenced by two nodes, one node translated by 10 on X | import | one mesh record, two node-mesh pairs, positions unchanged, and the translation carried by the node transform |
| AC7 | R7 | objects named `a` and `a-50` under one node | import | the detail thresholds are 50 and 0 in descending order |
| AC8 | R8 | one glTF mesh with two primitives | import | both primitives report the same power-of-two scale, and the scale is at least 1.0 |
| AC9 | R9 | positions spanning -3 to 5 on one axis, largest absolute value 5 | import, then restore | the scale is the smallest power of two at or above 5, and every component is within scale/32767 of its source |
| AC10 | R10 | UVs spanning 0 to 7 on one axis | import, then restore | the UV scale is the smallest power of two at or above 7, and every axis is within scale/32767 of its source |
| AC11 | R11 | one normal and one tangent with a known sign | import, then restore | both vectors are within 2/32767 of the source per component, and the stored sign equals the source sign |
| AC12 | R12 | one detail level with two materials | import | its meshlets form one contiguous range, and each meshlet names one material |
| AC13 | R13 | a meshlet with two triangles | import | its strip is four index bytes, every index is local, the window is the largest index plus one, and the stored vertex count equals the window |
| AC14 | R14 | a cluster of 130 triangles | import | every produced meshlet has at most 256 vertices and at most 256 primitives, and every oversized cluster was split |
| AC15 | R15 | two meshlets that share one source vertex | import | the vertex is stored twice, and the two windows do not overlap |
| AC16 | R16 | one meshlet with a known vertex set | import | the stored bounds sphere encloses every window vertex, and its cone cutoff is at or below the cosine of the cone half-angle and within 4/32767 of it |
| AC17 | R17 | one collision object whose mesh holds three primitives | import | one node references one collision group of three contiguous hulls |
| AC18 | R18 | one convex hull | import | every index is inside the hull window, the triangle count matches, and the signed volume is positive |
| AC19 | R19 | one concave primitive and one triangle of three coplanar points | import | the concave primitive becomes its convex hull, and the coplanar primitive fails with a convexity error |
| AC20 | R20 | a collision object named `COL-wall`, then two named `COL-wall-01` and `COL-wall-02`, then one named `COL-blocker` with no drawn mesh | import each | one group of one hull, two groups of one hull each, and one group that names no mesh |
| AC21 | R21 | two source materials with equal values | import | two materials are written, and a meshlet that spans two source materials is split |
| AC22 | R22 | one material with name, base color, emissive color, metallic, roughness, emissive power, and one image identifier | import, then read | every listed field equals its source value, and no alpha, sampler, UV set, normal scale, or occlusion field exists |
| AC23 | R23 | one source mesh that stores one vertex twice | import | the stored vertex appears once, and expanding the non-degenerate strips still reproduces every source triangle |
| AC24 | R24 | one source object with no threshold suffix | import | exactly one detail level exists, and no extra level is generated |
| AC25 | R25 | one primitive whose source names no material | import | the primitive's meshlets name the default material |
| AC27 | R27 | one detail level | expand its non-degenerate strips | the result equals the source triangle set, and no separate trace geometry exists |
| AC28 | R28 | one mesh with two detail levels | import | its bounds sphere encloses every vertex of both levels |
| AC29 | R5, R6, R17 | one collision object referenced by two nodes | import | one collision group, two node-collider pairs, and hulls stored in the space of the first node that carries the group |
| AC30 | R29 | one material whose image is missing | import | the material keeps the image identifier and processing succeeds |
| AC31 | R30 | one primitive with no normals | import | every stored normal is a unit vector and matches the geometry, not a fixed axis |
| AC32 | R26 | one group node with a child that has a child, one folded `a`/`a-50` pair under one parent, one lone `wall-50`, and one collision object | import | every content node appears once under the same parent, the pair is one node named `a` with thresholds 50 and 0, `wall-50` is one node named `wall` with threshold 50, the collision object is a node under its content parent, and every stored transform equals the content transform |

## Open decisions

None.

## Verification

- `cargo test -p assets-pipeline --test geometry` — R1, R3–R26, R27–R30, AC1, AC3–AC25, AC27–AC32
- `cargo test -p assets` — R2, AC2: the version gate belongs to the asset system, so its tests live there
- `cargo clippy --workspace --all-targets -- -D warnings` — workspace build hygiene
