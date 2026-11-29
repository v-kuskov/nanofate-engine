# Ray Traversal

The ray traversal process identifies and handles intersections between a ray and geometries in an acceleration structure.

Ray traversal cannot be started by a Vulkan API command directly - a shader **must** execute `OpRayQueryProceedKHR` or a [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instruction . When the [`rayTracingPipeline`](features.md#features-rayTracingPipeline) feature is enabled, `OpTraceRayKHR` **can** be used for [ray tracing](raytracing.md#ray-tracing) in a [ray tracing pipeline](pipelines.md#pipelines-ray-tracing). When the [`rayQuery`](features.md#features-rayQuery) feature is enabled, `OpRayQueryProceedKHR` **can** be used in any shader stage.

![ray tracing execution detail](https://docs.vulkan.org/spec/latest/_images/ray_tracing_execution_detail.svg) Figure 1. Ray tracing traversal

## Ray Intersection Candidate Determination

Once tracing begins, rays are first tested against instances in a top-level acceleration structure. A ray that intersects an instance will be transformed into the space of the instance to continue traversal within that instance; therefore the transform matrix stored in the instance **must** be invertible.

In case multiple instances are intersected by a ray, the ray transformation into the space of the instance is invariant under the order in which these instances are encountered in the top-level acceleration structure.

  -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Applying multiple forward and reverse transforms to a ray to transition from one instance to another could result in accumulated errors. Thus an implementation should behave as if the ray is transformed from the origin for each instance independently.
  -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

Next, rays are tested against geometries in a bottom-level acceleration structure to determine if a hit occurred between them, initially based only on their geometric properties (i.e. their vertices). The implementation performs similar operations to that of rasterization, but with the effective viewport determined by the parameters of the ray, and the geometry transformed into a space determined by that viewport.

The vertices of each primitive are transformed from acceleration structure space [~as~]{.mark} to ray space [~r~]{.mark} according to the ray origin and direction as follows:

`\left( \begin{array}{c} x_{r} \\ y_{r}\\ z_{r} \end{array} \right) = \left( \begin{matrix} a_x^2(1-c) + c & a_xa_y(1-c) - sa_z & a_xa_z(1-c) + sa_y \\ a_xa_y(1-c) + sa_z & a_y^2(1-c) + c & a_ya_z(1-c) - sa_x \\ a_xa_z(1-c) - sa_y & a_ya_z(1-c) + sa_x & a_z^2(1-c) + c \end{matrix} \right) \left( \begin{array}{c} x_{as} - o_x \\ y_{as} - o_y \\ z_{as} - o_z \end{array} \right)`

`\mathbf{a}` is the axis of rotation from the unnormalized ray direction vector `\mathbf{d}` to the axis vector `\mathbf{k}` :

`\mathbf{a} = \begin{cases} \frac{\mathbf{d} \times \mathbf{k}}{|| \mathbf{d} \times \mathbf{k} ||} & \mathrm{if}\; || \mathbf{d} \times \mathbf{k} || \ne 0 \\ \left(\begin{array}{c} 0 \\ 1 \\ 0 \end{array} \right) & \mathrm{if}\; || \mathbf{d} \times \mathbf{k} || = 0 \\ \end{cases}`

`\mathit{s}` and `\mathit{c}` are the sine and cosine of the angle of rotation about `\mathbf{a}` from `\mathbf{d}` to `\mathbf{k}` :

`\begin{aligned} c &= {{\mathbf{d} \cdot \mathbf{k}}\over{||\mathbf{d}||}} \\ s &= \sqrt{1 - c^2} \end{aligned}`

`\mathbf{k}` is the unit vector:

`\mathbf{k} = \left( \begin{array}{c} 0 \\ 0 \\ -1 \end{array} \right)`

`\mathbf{o}` and `\mathbf{d}` are the ray origin and unnormalized direction, respectively; the vector described by x~as~, y~as~, and z~as~ is any position in acceleration structure space; and the vector described by x~r~, y~r~, and z~r~ is the same position in ray space.

An *intersection candidate* is a unique point of intersection between a ray and a geometric primitive. For any primitive that has within its bounds a position `\mathbf{xyz_{as}}` such that

`\begin{aligned} x_r &= 0 \\ y_r &= 0 \\ t_\mathit{min} \lt {-{z_r}\over{||\mathbf{d}||}} &\lt t_\mathit{max} & \text{if the primitive is a triangle,} \\ t_\mathit{min} \leq {-{z_r}\over{||\mathbf{d}||}} &\leq t_\mathit{max} & \text{otherwise} \\ \end{aligned}`

(where `t = {-{z_r}\over{||\mathbf{d}||}}` ), an intersection candidate exists.

Triangle primitive bounds consist of all points on the plane formed by the three vertices and within the bounds of the edges between the vertices, subject to the watertightness constraints below. AABB primitive bounds consist of all points within an implementation-defined bound which includes the specified box.

  -- ----------------------------------------------------------------------------------------------------------------------------------
     The bounds of the AABB including all points internal to the bound implies that a ray started within the AABB will hit that AABB.
  -- ----------------------------------------------------------------------------------------------------------------------------------

![ray intersection candidate](https://docs.vulkan.org/spec/latest/_images/ray_intersection_candidate.svg) Figure 2. Ray intersection candidate

The determination of this condition is performed in an implementation specific manner, and **may** be performed with floating-point operations. Due to the complexity and number of operations involved, inaccuracies are expected, particularly as the scale of values involved begins to diverge. Implementations **should** take efforts to maintain as much precision as possible.

+-----------------------------------+------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+
|                                   | One very common case is when geometries are close to each other at some distance from the origin in acceleration structure space, where an effect similar to "z-fighting" is likely to be observed. Applications can mitigate this by ensuring their detailed geometries remain close to the origin. |
|                                   |                                                                                                                                                                                                                                                                                                      |
|                                   | Another likely case is when the origin of a ray is set to a position on a previously intersected surface, and its t~min~ is zero or near zero; an intersection may be detected on the emitting surface. This case can usually be mitigated by offsetting t~min~ slightly.                            |
+-----------------------------------+------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+

For a motion primitive or a motion instance, the positions for intersection are evaluated at the time specified in the `time` parameter to `OpTraceRayMotionNV` by interpolating between the two endpoints as specified for the given motion type. If a motion acceleration structure is traced with `OpTraceRayKHR`, it behaves as a `OpTraceRayMotionNV` with `time` of 0.0.

In the case of AABB geometries, implementations **may** increase their size in an acceleration structure in order to mitigate precision issues. This **may** result in false positive intersections being reported to the application.

For triangle intersection candidates, the b and c [barycentric coordinates](primsrast.md#primsrast-polygon-barycentrics) on the triangle where the above condition is met are made available to future shading. If the ray was traced with a [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instruction, these values are available as a vector of 2 32-bit floating-point values in the `HitAttributeKHR` storage class. These values are included in the triangle intersection candidate.

For linear swept sphere intersection candidates, the ray t value along with a single u parameter suffice to identify the hit. The u value specifies the position of the hit along the LSS midsection, within the range \[0, 1\]. If the u value is exactly `0` or `1`, then the intersection occurred on the respective endcap `0`, or endcap `1`. For pure sphere primitives, u is always set to 0. LSS primitives may be self-enclosing if one of the endcap spheres is completely enclosed within the other, and both endcaps are enabled. In these instances, only the outer of the two endcaps is intersection tested, and u will be returned as `0` or `1` accordingly. For rays that originate inside an LSS or sphere primitive, or enter through an absent endcap, no intersections will be reported.

Once an intersection candidate is determined, it proceeds through the following operations, in order:

1.  [Ray Intersection Culling](#ray-intersection-culling)

2.  [Ray Intersection Confirmation](#ray-intersection-confirmation)

3.  [Ray Closest Hit Determination](#ray-closest-hit-determination)

4.  [Ray Result Determination](#ray-result-determination)

The sections below describe the exact details of these tests. There is no ordering guarantee between operations performed on different intersection candidates.

### Watertightness {#ray-traversal-watertight}

For a set of triangles with identical transforms, within a single instance:

- Any set of two or more triangles where all triangles have one vertex with an identical position value, that vertex is a *shared vertex*.

- Any set of two triangles with two shared vertices that were specified in the same [winding order](drawing.md#drawing-triangle-lists) in each triangle have a *shared edge* defined by those vertices.

A *closed fan* is a set of three or more triangles where:

- All triangles in the set have the same shared vertex as one of their vertices.

- All edges that include the above vertex are shared edges.

- All above shared edges are shared by exactly two triangles from the set.

- No two triangles in the set intersect, except at shared edges.

- Every triangle in the set is joined to every other triangle in the set by a series of the above shared edges.

Implementations **should** not double-hit or miss when a ray intersects a shared edge, or a shared vertex of a closed fan.

  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Because of the complexity of a definition of watertightness the language above does not list a **must** requirement but it is expected and tested that implementations will perform watertight intersection tests.
  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

For LSS primitives, connected LSS might overlap not only at the shared vertex endcap but also along their midsections. This applies even if an LSS disables the shared endcap. As such, there is no clear equivalent edge or vertex that could deterministically map a hit to just one of the LSS. So, unlike the ray-triangle intersection, the ray-LSS intersection provides no single-hit guarantee for LSS, including those that share a vertex causing the LSS to overlap. However, as with triangles, LSS intersection still returns the closest hit.

## Ray Intersection Culling

Candidate intersections go through several phases of culling before confirmation as an actual hit. There is no particular ordering dependency between the different culling operations.

### Ray Primitive Culling {#ray-traversal-culling-primitive}

If the [`rayTraversalPrimitiveCulling`](features.md#features-rayTraversalPrimitiveCulling) or [`rayQuery`](features.md#features-rayQuery) features are enabled, the `SkipTrianglesKHR` and `SkipAABBsKHR` ray flags **can** be specified when tracing a ray. `SkipTrianglesKHR` and `SkipAABBsKHR` are mutually exclusive. `SkipTrianglesKHR` is also mutually exclusive with `CullBackFacingTrianglesKHR` and `CullFrontFacingTrianglesKHR`.

If `SkipTrianglesKHR` was included in the `Ray Flags` operand of the ray trace instruction, and the intersection is with a triangle primitive, the intersection is dropped, and no further processing of this intersection occurs. If [VK_PIPELINE_CREATE_RAY_TRACING_SKIP_TRIANGLES_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits) was included in the pipeline, traversal with [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instructions will all behave as if `SkipTrianglesKHR` was included in their `Ray Flags` operand.

If `SkipAABBsKHR` was included in the `Ray Flags` operand of the ray trace instruction, and the intersection is with an AABB primitive, the intersection is dropped, and no further processing of this intersection occurs. If [VK_PIPELINE_CREATE_RAY_TRACING_SKIP_AABBS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits) was included in the pipeline, traversal with [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instructions will all behave as if `SkipAABBsKHR` was included in their `Ray Flags` operand.

### Ray Mask Culling {#_ray_mask_culling}

Instances **can** be made invisible to particular rays based on the value of [VkAccelerationStructureInstanceKHR](accelstructures.md#VkAccelerationStructureInstanceKHR)::`mask` used to add that instance to a top-level or mid-level acceleration structure, and the `Cull Mask` parameter used to trace the ray.

For the instance which is intersected, if `mask` & `Cull Mask` == 0, the intersection is dropped, and no further processing occurs.

### Ray Face Culling {#ray-traversal-culling-face}

As in [polygon rasterization](primsrast.md#primsrast-polygons-basic), one of the stages of ray traversal is to determine if a triangle primitive is back- or front-facing, and primitives **can** be culled based on that facing.

If the intersection candidate is with an AABB primitive, this operation is skipped.

#### Determination {#_determination}

When a ray intersects a triangle primitive, the order that vertices are specified for the polygon affects whether the ray intersects the front or back face. Front or back facing is determined in the same way as they are for [rasterization](primsrast.md#primsrast-polygons-basic), based on the sign of the polygon's area but using the ray space coordinates instead of framebuffer coordinates. One way to compute this area is:

`a = -{1 \over 2}\sum_{i=0}^{n-1} x_r^i y_r^{i \oplus 1} - x_r^{i \oplus 1} y_r^i`

where `x_r^i` and `y_r^i` are the x and y [ray space coordinates](#ray-intersection-candidate-determination) of the ith vertex of the n-vertex polygon (vertices are numbered starting at zero for the purposes of this computation) and i ⊕ 1 is (i + 1) mod n.

By default, if a is negative then the intersection is with the front face of the triangle, otherwise it is with the back face. If [VK_GEOMETRY_INSTANCE_TRIANGLE_FLIP_FACING_BIT_KHR](accelstructures.md#VkGeometryInstanceFlagBitsNV) is included in [VkAccelerationStructureInstanceKHR](accelstructures.md#VkAccelerationStructureInstanceKHR)::`flags` for the instance containing the intersected triangle, this determination is reversed. Additionally, if a is 0, the intersection candidate is treated as not intersecting with any face, irrespective of the sign.

  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     In a left-handed coordinate system, an intersection will be with the front face of a triangle if the vertices of the triangle, as defined in index order, appear from the ray's perspective in a clockwise rotation order. [VK_GEOMETRY_INSTANCE_TRIANGLE_FLIP_FACING_BIT_KHR](accelstructures.md#VkGeometryInstanceFlagBitsNV) was previously annotated as [VK_GEOMETRY_INSTANCE_TRIANGLE_FRONT_COUNTERCLOCKWISE_BIT_KHR](accelstructures.md#VkGeometryInstanceFlagBitsNV) because of this.
  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

If the ray was traced with a [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instruction, the `HitKindKHR` built-in is set to `HitKindFrontFacingTriangleKHR` if the intersection is with front-facing geometry, and `HitKindBackFacingTriangleKHR` if the intersection is with back-facing geometry, for shader stages considering this intersection. For LSS or sphere intersections, the `HitKindKHR` built-in is set to `HitKindLssPrimitiveNV` or `HitKindSpherePrimitiveNV` respectively.

If the ray was traced with `OpRayQueryProceedKHR`, `OpRayQueryGetIntersectionFrontFaceKHR` will return true for intersection candidates with front faces, or false for back faces.

#### Culling {#_culling}

If `CullBackFacingTrianglesKHR` was included in the `Ray Flags` parameter of the ray trace instruction, and the intersection is determined as with the back face of a triangle primitive, the intersection is dropped, and no further processing of this intersection occurs.

If `CullFrontFacingTrianglesKHR` was included in the `Ray Flags` parameter of the ray trace instruction, and the intersection is determined as with the front face of a triangle primitive, the intersection is dropped, and no further processing of this intersection occurs.

This culling is disabled if [VK_GEOMETRY_INSTANCE_TRIANGLE_FACING_CULL_DISABLE_BIT_KHR](accelstructures.md#VkGeometryInstanceFlagBitsNV) was included in [VkAccelerationStructureInstanceKHR](accelstructures.md#VkAccelerationStructureInstanceKHR)::`flags` for the instance which the intersected geometry belongs to.

Intersection candidates that have not intersected with any face (a == 0) are unconditionally culled, irrespective of ray flags and geometry instance flags.

The `CullBackFacingTrianglesKHR` and `CullFrontFacingTrianglesKHR` `Ray Flags` are mutually exclusive.

### Ray Opacity Culling {#_ray_opacity_culling}

Each geometry in the acceleration structure **may** be considered either opaque or non-opaque. Opaque geometries continue through traversal as normal, whereas non-opaque geometries need to be either confirmed or discarded by shader code. Intersection candidates **can** also be culled based on their opacity.

#### Determination {#_determination_2}

If the geometry includes an opacity micromap, the intersection candidate is determined as opaque or non-opaque as described in [Ray Opacity Micromap](#ray-opacity-micromap). If the result of the opacity micromap operation is *ignored*, the candidate is considered neither opaque nor non-opaque and execution instead proceeds with enumerating the next candidate. Otherwise, the intersection candidate is determined as opaque if [VK_GEOMETRY_OPAQUE_BIT_KHR](resources.md#VkGeometryFlagBitsNV) was included in the [VkGeometryNV](resources.md#VkGeometryNV)::`flags` or [VkAccelerationStructureGeometryKHR](accelstructures.md#VkAccelerationStructureGeometryKHR)::`flags` when the geometry it intersected with was built.

Setting [VK_GEOMETRY_INSTANCE_FORCE_OPAQUE_BIT_KHR](accelstructures.md#VkGeometryInstanceFlagBitsNV) in [VkAccelerationStructureInstanceKHR](accelstructures.md#VkAccelerationStructureInstanceKHR)::`flags` will override all non-opaque geometries in the instance to be considered opaque. Similarly, setting [VK_GEOMETRY_INSTANCE_FORCE_NO_OPAQUE_BIT_KHR](accelstructures.md#VkGeometryInstanceFlagBitsNV) will override all opaque geometries in the instance to be considered non-opaque.

Including `OpaqueKHR` in the `Ray Flags` parameter when tracing a ray or initializing a ray query object overrides all non-opaque geometries to behave as if they are opaque, ignoring any build instance flag overrides. Similarly, `NoOpaqueKHR` overrides all opaque geometries to behave as if they are non-opaque.

#### Culling {#_culling_2}

If `CullOpaqueKHR` is included in the `Ray Flags` parameter when tracing a ray or initializing a ray query object, an intersection with geometry considered to be opaque is dropped and execution proceeds with enumerating the next candidate. Similarly, `CullNoOpaqueKHR` drops intersections with geometry considered to be non-opaque.

The `OpaqueKHR`, `NoOpaqueKHR`, `CullOpaqueKHR`, and `CullNoOpaqueKHR` `Ray Flags` are mutually exclusive.

#### Ray Query {#_ray_query}

The opacity of geometries is determined as described above by `OpRayQueryProceedKHR` when using it to trace rays.

Intersection candidates with AABB geometry cause proceed to return `true`, incomplete traversal, in order for the shader to confirm the hit. To query the opacity that was determined by proceed, `OpRayQueryGetIntersectionCandidateAABBOpaqueKHR` **can** be used.

Intersection candidates with triangle geometry that cause proceed to return `true` have been determined to be non-opaque. Intersection candidates with opaque triangle geometry continue execution without causing proceed to return.

### Ray Opacity Micromap

A [VK_GEOMETRY_TYPE_TRIANGLES_KHR](resources.md#VkGeometryTypeNV) or [VK_GEOMETRY_TYPE_DENSE_GEOMETRY_FORMAT_TRIANGLES_AMDX](resources.md#VkGeometryTypeNV) geometry in the acceleration structure **may** have an opacity micromap associated with it to give finer-grained opacity information.

If the intersection candidate is with a geometry with an associated opacity micromap and [VK_GEOMETRY_INSTANCE_DISABLE_OPACITY_MICROMAPS_BIT_KHR](accelstructures.md#VkGeometryInstanceFlagBitsNV) is not set in its instance then the micromap is used to determine geometry opacity instead of the [VK_GEOMETRY_OPAQUE_BIT_KHR](resources.md#VkGeometryFlagBitsNV) flag in the geometry.

Using an acceleration structure that contains opacity micromap data requires the shader or pipeline to declare that it does so. For traversals performed by [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instructions the pipeline **must** be created with [VK_PIPELINE_CREATE_RAY_TRACING_OPACITY_MICROMAP_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits). For traversals performed by `OpRayQueryProceedKHR` where [VK_EXT_opacity_micromap](../appendices/extensions.md#VK_EXT_opacity_micromap) is not enabled, the shader **must** declare the `OpacityMicromapIdKHR` execution mode with its specialization-constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE). If [VK_EXT_opacity_micromap](../appendices/extensions.md#VK_EXT_opacity_micromap) is enabled, `OpRayQueryProceedKHR` traversal always uses opacity micromap data without the `OpacityMicromapIdKHR` execution mode being declared. This applies whenever [VK_EXT_opacity_micromap](../appendices/extensions.md#VK_EXT_opacity_micromap) is enabled, including when [VK_KHR_opacity_micromap](../appendices/extensions.md#VK_KHR_opacity_micromap) is enabled as well. A shader executed in a ray tracing pipeline that itself performs ray query operations is subject to both requirements independently, each applying only to the traversal it governs.

  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     These declarations are requirements, not a means of disabling opacity micromaps. Traversing an acceleration structure that contains opacity micromap data without the applicable declaration has **undefined** results, and is not equivalent to ignoring the opacity micromap data. To traverse such an acceleration structure without applying its opacity micromaps, set [VK_GEOMETRY_INSTANCE_DISABLE_OPACITY_MICROMAPS_BIT_KHR](accelstructures.md#VkGeometryInstanceFlagBitsNV) in the instance instead.
  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

The opacity information in the micromap object is accessed using the candidate intersection u and v coordinates. The integer u and v are computed from ⌊u⌋ + ⌊v⌋, clamping ⌊u⌋ as needed to keep the sum less than or equal to 1 \<\< subdivisionlevel. These values are mapped into a linear index with a space filling curve which is defined recursively by traversing into the sub-triangle nearest vertex 0, then the middle triangle with ordering flipped, then nearest vertex 1, then nearest vertex 2 with ordering flipped.

![micromap subd](https://docs.vulkan.org/spec/latest/_images/micromap-subd.svg) Figure 3. Example ordering for micromap data Caption

In the [ordering for micromap data](#img-micromap-ordering) diagram, the dot in each sub-triangle indicates the entry point of the curve and the arrows show the traversal order through its children at the next subdivision level.

+-----------------------------------+----------------------------------------------------------------------------------------------------------------------------------------------+
|                                   | This encoding is spatially coherent, purely hierarchical, and allows a bit-parallel conversion between barycentric address and index values. |
|                                   |                                                                                                                                              |
|                                   | See the [Reference Code](../appendices/extensions.md#opacity-micromap-reference-code) implementing this mapping.                             |
+-----------------------------------+----------------------------------------------------------------------------------------------------------------------------------------------+

The result of the opacity micromap lookup and operations is to treat the intersection as opaque, non-opaque, or ignored.

If the associated opacity micromap has format [VK_OPACITY_MICROMAP_FORMAT_2_STATE_KHR](VK_KHR_opacity_micromap/micromaps.md#VkOpacityMicromapFormatEXT), each element of the micromap is represented by a single bit at the index derived above.

If the associated opacity micromap has format [VK_OPACITY_MICROMAP_FORMAT_4_STATE_KHR](VK_KHR_opacity_micromap/micromaps.md#VkOpacityMicromapFormatEXT), each element is represented by a two bit value at the index derived above.

If the micromap was built with [VK_BUILD_ACCELERATION_STRUCTURE_MICROMAP_LOSSY_BIT_KHR](resources.md#VkBuildAccelerationStructureFlagBitsNV) and has a format of [VK_OPACITY_MICROMAP_FORMAT_4_STATE_KHR](VK_KHR_opacity_micromap/micromaps.md#VkOpacityMicromapFormatEXT), the implementation **may** substitute any element's state value with [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_UNKNOWN_TRANSPARENT_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT) or [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_UNKNOWN_OPAQUE_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT). The application **should** accept the hit if the element was built with [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_OPAQUE_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT) and ignore the hit if the element was built with [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_TRANSPARENT_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT).

The implementation, on an identically created instance and device, **must** perform any lossy substitutions invariantly with respect to acceleration structures and micromaps constructed with an equivalent shape and data.

The final result of the opacity micromap lookup operation is determined as shown in the following table based on the format and retrieved value from the micromap:

  4 State value   2 State value   Special index value                                                                                                      Result
  --------------- --------------- ------------------------------------------------------------------------------------------------------------------------ ------------
  0               0               [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_TRANSPARENT_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT)           Ignored
  1               1               [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_OPAQUE_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT)                Opaque
  2                               [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_UNKNOWN_TRANSPARENT_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT)   Non-opaque
  3                               [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_UNKNOWN_OPAQUE_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT)        Non-opaque

Unless the [VK_GEOMETRY_INSTANCE_FORCE_OPACITY_MICROMAP_2_STATE_BIT_KHR](accelstructures.md#VkGeometryInstanceFlagBitsNV) flag is included in the instance flags of the candidate intersection or `ForceOpacityMicromap2StateEXT` is included in the ray flags on the ray, in which case the opacity micromap information is interpreted in 2 state override mode , including if lossy substitutions were made, and the final result of the opacity lookup operation is instead determined as shown in the following table:

  4 State value   2 State value   Special index value                                                                                                      Result
  --------------- --------------- ------------------------------------------------------------------------------------------------------------------------ ---------
  0               0               [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_TRANSPARENT_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT)           Ignored
  1               1               [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_OPAQUE_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT)                Opaque
  2                               [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_UNKNOWN_TRANSPARENT_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT)   Ignored
  3                               [VK_OPACITY_MICROMAP_SPECIAL_INDEX_FULLY_UNKNOWN_OPAQUE_KHR](accelstructures.md#VkOpacityMicromapSpecialIndexEXT)        Opaque

  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     The Force2state override never evaluates to a *non-opaque* result, even when lossy substitutions are made. While lossy substitutions can affect the final result of Force2state, this behavior preserves the invariance guarantees required for lossy substitutions.
  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

If the result of the micromap lookup is to treat the intersection candidate as ignored, no further processing of that candidate is done and execution proceeds with enumerating the next candidate.

## Ray Intersection Confirmation

Depending on the opacity of intersected geometry and whether it is a triangle or an AABB, candidate intersections are further processed to determine the eventual hit result. Candidates generated from AABB intersections run through the same confirmation process as triangle hits.

For ray queries, the candidate intersection and committed intersection are distinct states. A candidate intersection is available only while `OpRayQueryProceedKHR` has returned `true`, and identifies the intersection currently requiring shader evaluation. Calling `OpRayQueryGenerateIntersectionKHR` or `OpRayQueryConfirmIntersectionKHR` confirms a hit for [Ray Closest Hit Determination](#ray-closest-hit-determination), but does not by itself complete traversal. If that confirmed hit becomes the current closest hit, it becomes the ray query's committed intersection. The committed intersection is the closest recorded hit so far, **can** be queried before traversal is complete, and **may** be replaced by a later confirmed hit that is closer.

### AABB Intersection Candidates {#_aabb_intersection_candidates}

For an intersection candidate with an AABB geometry generated by [Ray Intersection Candidate Determination](#ray-intersection-candidate-determination), shader code is executed to determine whether any hits should be reported to the traversal infrastructure; no further processing of this intersection candidate occurs. The occurrence of an AABB intersection candidate does not guarantee the ray intersects the application-provided AABB. To avoid propagating false intersections the application **should** verify the intersection candidate before reporting any hits and only report intersections within the bounds of the desired geometry. Reporting an intersection outside the AABB either through the implementation giving a conservative bound or reporting a t out of range is legal but **may** result in unpredictable closest hit results.

If the ray was traced with a [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instruction, an [intersection shader](shaders.md#shaders-intersection) is invoked from the [Shader Binding Table](raytracing.md#shader-binding-table) according to the [specified indexing](raytracing.md#shader-binding-table-indexing-rules) for the intersected geometry. If this shader calls `OpReportIntersectionKHR`, a new intersection candidate is generated as described [below](#aabb-intersection-candidate-generation). If the intersection shader is [VK_SHADER_UNUSED_KHR](pipelines.md#VK_SHADER_UNUSED_KHR) (which is only allowed for a zero shader group) then no further processing of the intersection candidate occurs.

Each new candidate generated as a result of this processing is a generated intersection candidate from the intersection with AABB geometry, with a t value equal to the `Hit` parameter of the `OpReportIntersectionKHR` instruction. The generated intersection candidate includes the values stored in variables with the `HitAttributeKHR` storage class at the time `OpReportIntersectionKHR` is executed. The new generated candidate is then independently run through [Ray Intersection Confirmation](#ray-intersection-confirmation) as a [generated intersection](#ray-triangle-and-generated-intersection-candidates).

If the ray was traced with `OpRayQueryProceedKHR`, control is returned to the shader which executed `OpRayQueryProceedKHR`, returning `true`. The resulting ray query has a candidate intersection type of `RayQueryCandidateIntersectionAABBKHR`. `OpRayQueryGenerateIntersectionKHR` **can** be called to report a generated hit for [Ray Closest Hit Determination](#ray-closest-hit-determination). If that hit becomes the current closest hit, the ray query's committed intersection type is `RayQueryCommittedIntersectionGeneratedKHR`. Further ray query processing **can** be continued by executing `OpRayQueryProceedKHR` with the same ray query, or intersection **can** be terminated with `OpRayQueryTerminateKHR`. Unlike rays traced with a [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instruction, candidates generated in this way skip generated intersection candidate confirmation; applications **should** make this determination before generating the intersection.

This operation **may** be executed multiple times for the same intersection candidate.

### Triangle and Generated Intersection Candidates {#ray-triangle-and-generated-intersection-candidates}

For triangle and [generated intersection candidates](#aabb-intersection-candidate-generation), additional shader code **may** be executed based on the intersection's opacity.

If the intersection is opaque, the candidate is immediately confirmed as a valid hit and passes to the next stage of processing.

For non-opaque intersection candidates, shader code is executed to determine whether a hit occurred or not.

If the ray was traced with a [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instruction, an [any-hit shader](shaders.md#shaders-any-hit) is invoked from the [Shader Binding Table](raytracing.md#shader-binding-table) according to the specified indexing. If this shader calls `OpIgnoreIntersectionKHR`, the candidate is dropped and no further processing of the candidate occurs. If the [any-hit shader](shaders.md#shaders-any-hit) identified is [VK_SHADER_UNUSED_KHR](pipelines.md#VK_SHADER_UNUSED_KHR), the candidate is immediately confirmed as a valid hit and passes to the next stage of processing.

If the ray was traced with `OpRayQueryProceedKHR`, control is returned to the shader which executed `OpRayQueryProceedKHR`, returning `true`. As only triangle candidates participate in this operation with ray queries, the resulting candidate intersection type is always `RayQueryCandidateIntersectionTriangleKHR`. `OpRayQueryConfirmIntersectionKHR` **can** be called on the ray query to confirm the candidate as a hit for [Ray Closest Hit Determination](#ray-closest-hit-determination). If that hit becomes the current closest hit, the ray query's committed intersection type is `RayQueryCommittedIntersectionTriangleKHR`. Further ray query processing **can** be continued by executing `OpRayQueryProceedKHR` with the same ray query, or intersection **can** be terminated with `OpRayQueryTerminateKHR`. If `OpRayQueryConfirmIntersectionKHR` has not been executed, the candidate is dropped and no further processing of the candidate occurs.

This operation **may** be executed multiple times for the same intersection candidate unless [VK_GEOMETRY_NO_DUPLICATE_ANY_HIT_INVOCATION_BIT_KHR](resources.md#VkGeometryFlagBitsNV) was specified for the intersected geometry.

## Ray Closest Hit Determination

Unless the ray was traced with the `TerminateOnFirstHitKHR` ray flag, the implementation **must** track the closest confirmed hit until all geometries have been tested and either confirmed or dropped.

After an intersection candidate is confirmed, its t value is compared to t~max~ to determine which intersection is closer, where t is the parametric distance along the ray at which the intersection occurred.

- If t \< t~max~, t~max~ is set to t and the candidate is set as the current closest hit.

- If t \> t~max~, the candidate is dropped and no further processing of that candidate occurs.

- If t = t~max~, the candidate **may** be set as the current closest hit or dropped.

For ray queries, the current closest hit is the current committed intersection. When a confirmed hit is set as the current closest hit, values returned by `OpRayQueryGetIntersection*KHR` instructions with `Intersection` set to `RayQueryCommittedIntersectionKHR` are updated to describe that hit. If no closest hit has been identified, the committed intersection type is `RayQueryCommittedIntersectionNoneKHR`.

If `TerminateOnFirstHitKHR` was included in the `Ray Flags` used to trace the ray, once the first hit is confirmed, the ray trace is terminated.

## Ray Result Determination

Once all candidates have finished processing the prior stages, or if the ray is forcibly terminated, the final result of the ray trace is determined.

If a closest hit result was identified by [Ray Closest Hit Determination](#ray-closest-hit-determination), a closest hit has occurred, otherwise the final result is a miss.

For rays traced with [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instructions which **can** invoke a closest hit shader, if a closest hit result was identified, a [closest hit shader](shaders.md#shaders-closest-hit) is invoked from the [Shader Binding Table](raytracing.md#shader-binding-table) according to the [specified indexing](raytracing.md#shader-binding-table-indexing-rules) for the intersected geometry. Control returns to the shader that executed the [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instruction once this shader returns. This shader is skipped if either the ray flags included `SkipClosestHitShaderKHR`, or if the [closest hit shader](shaders.md#shaders-closest-hit) identified is [VK_SHADER_UNUSED_KHR](pipelines.md#VK_SHADER_UNUSED_KHR).

For rays traced with a [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instruction where no hit result was identified, the [miss shader](shaders.md#shaders-miss) identified by the `Miss Index` parameter of the instruction is invoked. Control returns to the shader that executed the pipeline trace ray instruction once this shader returns. This shader is skipped if the miss shader identified is [VK_SHADER_UNUSED_KHR](pipelines.md#VK_SHADER_UNUSED_KHR).

If the ray was traced with `OpRayQueryProceedKHR`, control is returned to the shader which executed `OpRayQueryProceedKHR`, returning `false`. No candidate intersection is available after this result is returned. If a closest hit was identified by [Ray Closest Hit Determination](#ray-closest-hit-determination), the ray query's committed intersection is the final result and has a committed intersection type of `RayQueryCommittedIntersectionGeneratedKHR` or `RayQueryCommittedIntersectionTriangleKHR`. If no closest hit was identified, the committed intersection type will be `RayQueryCommittedIntersectionNoneKHR`.

No further processing of a ray query occurs after this result is determined.
