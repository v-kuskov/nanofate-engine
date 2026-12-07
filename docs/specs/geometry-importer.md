# Geometry importer — spec

How one source file from a DCC tool becomes the geometry content the processor reads, and not how that content is processed or stored.

## Intent

The importer is the only place that knows a source format. Everything downstream reads one neutral scene, so a new format costs one new reader and moves nothing else. That holds only while the content mirrors how a DCC tool represents a scene: a tree of nodes with local transforms, and one geometry table that those nodes reference, so a geometry is stored once and placed by every node that draws it. The importer interprets nothing beyond that — no detail levels, no collision, no generated geometry.

## Non-goals

- It does not define an FBX reader or a USD reader; glTF is the only source format it covers.
- It does not define detail levels, thresholds, or detail grouping.
- It does not define collision objects, collision groups, or collision hulls.
- It does not define welding, normal generation, tangent generation, or stripification.
- It does not define the payload, its version, or its loader.
- It does not define image decoding, resizing, or format conversion.
- It does not define material merging or material normalization.
- It does not define how the processor resolves a shared geometry into a stored mesh.
- It does not define skinning, morph targets, or animation; the importer ignores all three until they are supported.

## Requirements

- **R1** — The importer MUST turn one source file into one content value, MUST read only the default scene of that file, and MUST fail when the file has no scene. *Check:* `importer::imports_the_default_scene`
- **R2** — The content MUST be the only value the importer and the processor share, and the module that defines it MUST NOT name a source format. *Check:* `rg -n "use (gltf|fbx|usd)" crates/assets-pipeline/src/content/geometry/mod.rs crates/assets-pipeline/src/content/names.rs crates/assets-pipeline/src/content/frame.rs` prints nothing.
- **R3** — Every name in the content MUST be non-empty, and the importer MUST generate a name from the file name and an index for an object that the source leaves unnamed. *Check:* `importer::unnamed_objects_get_generated_names`
- **R4** — A node MUST carry its local transform relative to its parent as translation, rotation, and scale; a source transform given as a matrix MUST be decomposed, and a source pivot MUST be folded into the transform or the positions. *Check:* `importer::transform_is_local_trs`
- **R5** — The importer MUST convert node transforms, positions, and normals from +Y up to right-handed +Z up and +Y forward in metres by `(x, y, z) -> (x, -z, y)`, and MUST preserve triangle winding. *Check:* `importer::converts_to_z_up`
- **R6** — The content MUST hold the scene as a forest of nodes with explicit roots, and every node MUST be reachable from exactly one root. *Check:* `importer::node_forest_is_explicit`
- **R7** — Geometry MUST be one table in source order with one record per source geometry, and a node MUST reference at most one geometry by index. *Check:* `importer::geometry_is_a_table`
- **R8** — Two nodes that reference one source geometry MUST reference one record. *Check:* `importer::one_geometry_two_nodes`
- **R9** — A primitive MUST carry one position per vertex, an optional normal per vertex, and a triangle index list; a normal that is present MUST have one value per position, and every index MUST be less than the position count. A primitive without indices MUST be carried in sequential order. *Check:* `importer::primitive_attribute_counts`
- **R10** — A primitive MUST be a triangle list; the importer MUST fail on a source primitive that is not triangles and MUST NOT convert a strip or a fan. *Check:* `importer::non_triangle_primitive_fails`
- **R11** — The importer MUST NOT generate geometry: a primitive without normals MUST keep no normals, and the importer MUST NOT weld vertices, generate tangents, or add a detail level. *Check:* `importer::missing_normals_stay_missing`
- **R12** — A primitive MUST carry every UV set of the source, in ascending set-number order, each with the set number the source gives it and one pair per position. A primitive with no UVs MUST carry no set. *Check:* `importer::uv_sets_are_carried`
- **R13** — The content MUST NOT carry a tangent attribute, and the importer MUST drop a source tangent. *Check:* `importer::tangents_are_dropped`
- **R14** — Materials MUST be one table in source order with one record per source material, a primitive MUST reference a material by index, and a primitive whose source names no material MUST carry no material index. *Check:* `importer::materials_are_the_source_table`
- **R15** — A material MUST carry a name, base color, emissive color, metallic, roughness, and emissive power, plus an optional base-color, metallic-roughness, normal, occlusion, and emissive image reference; it MUST NOT carry alpha mode, double-sided state, sampler state, UV set, normal scale, or occlusion strength. *Check:* `importer::material_fields_round_trip`
- **R16** — An image MUST be carried as its bytes when the source embeds it and as its URI when the source references it, and a material MUST reference an image by index. *Check:* `importer::images_are_carried`
- **R17** — The importer MUST ignore a skin, a morph target, and an animation: a skinned or morphed mesh MUST be carried at its authored base geometry, and the content MUST NOT carry skin, morph, or animation data. *Check:* `importer::skins_and_animations_are_ignored`
- **R18** — A failed import MUST return an import error and MUST NOT produce content; the importer's error type MUST NOT be the processor's. *Check:* `importer::failure_produces_no_content`
- **R19** — An unreadable geometry buffer MUST fail with an import error that names the buffer. *Check:* `importer::missing_buffer_fails`
- **R20** — One source file MUST produce equal content on every import. *Check:* `importer::import_is_deterministic`
- **R21** — The content MUST be assembled through one seam that rejects a duplicate node name, a reference outside its table, a child listed before its parent, a root that is also a child, a node whose children are not in ascending order, and a node that is not reachable from exactly one root. *Check:* `importer::invalid_content_is_rejected`

## Acceptance criteria

| id | req | given | when | then |
|----|-----|-------|------|------|
| AC1 | R1 | one file with a default scene and a second scene, and one file with no scene | import each | the content holds the default scene's roots only, and the second file fails |
| AC2 | R2 | the module that defines the content | search it for a source-format import | nothing is found |
| AC3 | R3 | one node and one material with no name | import | every name is non-empty and the generated names differ |
| AC4 | R4 | one node whose transform is a matrix with a rotation and a scale, one node with a pivot offset, and one child node translated by 2 on X | import | every node carries translation, rotation, and scale, the pivot is folded into the transform or the positions, and the child transform is not the parent transform |
| AC5 | R5 | one vertex at (0, 1, 0), one normal at (0, 1, 0), one node translated by (0, 2, 0), and one triangle | import | the vertex is (0, 0, 1), the normal is (0, 0, 1), the node translation is (0, 0, 2), and the winding is unchanged |
| AC6 | R6 | one group node, one leaf node that references a geometry, and one empty node | import | every root, child, and link is present and every node is reached once |
| AC7 | R7 | one source mesh with two primitives drawn by one node | import | one geometry record holds both primitives, and the node references it |
| AC8 | R8 | one source mesh drawn by two nodes, the second translated by 10 on X | import | one geometry record, two nodes that reference it, and positions unchanged |
| AC9 | R9 | one primitive whose normal count is one less than its position count | import | the import fails with an attribute-count error |
| AC10 | R10 | one triangle-strip primitive and one triangle-fan primitive | import each | each fails and names its primitive mode |
| AC11 | R11 | one primitive with no normals | import | the geometry the node references holds no normal for that primitive and the import succeeds |
| AC12 | R12 | one primitive with two UV sets, the second one numbered 1 | import | the content carries both sets in ascending set-number order, each with its set number and one pair per position |
| AC13 | R13 | one primitive that carries a tangent | import | the content carries no tangent |
| AC14 | R14 | two source materials and one primitive with no material | import | two material records in source order, and the primitive carries no material index |
| AC15 | R15 | one material with every listed field and one image reference | import | every listed field equals its source value, and no alpha, sampler, UV-set, normal-scale, or occlusion field exists |
| AC16 | R16 | one file with an embedded image, and one whose image is a URI | import each | the first carries the image bytes, and the second carries the URI |
| AC17 | R17 | one file with a skinned mesh, one with a morph target, and one with an animation | import each | each succeeds, the geometry is the authored base geometry, and the content holds no skin, morph, or animation data |
| AC18 | R18 | one file whose primitive is a triangle strip | import | an import error, and no content is produced |
| AC19 | R19 | one file whose external geometry buffer is missing | import | an import error that names the buffer |
| AC20 | R20 | one file | import twice | both content values are equal |
| AC21 | R21 | one content with a duplicate node name, a child before its parent, a root that is also a child, a child index outside the node table, a geometry index outside its table, a material index outside its table, an image index outside its table, children out of order, a node no root reaches, a node that two parents name, and a duplicated root entry | assemble each | each fails with its own content error, and a valid content assembles |
| AC22 | R21 | one source whose generated name collides with an authored one | import | both names are kept and differ |

## Open decisions

None.

## Verification

- `cargo test -p assets-pipeline --test importer` — R1, R3–R21, AC1, AC3–AC22
- `rg -n "use (gltf|fbx|usd)" crates/assets-pipeline/src/content/geometry/mod.rs crates/assets-pipeline/src/content/names.rs crates/assets-pipeline/src/content/frame.rs` — R2, AC2
- `cargo clippy --workspace --all-targets -- -D warnings` — workspace build hygiene
