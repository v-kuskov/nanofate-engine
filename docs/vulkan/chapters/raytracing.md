# Ray Tracing

Ray tracing uses a separate rendering pipeline from both the graphics and compute pipelines (see [Ray Tracing Pipeline](pipelines.md#pipelines-ray-tracing)).

![ray tracing execution](https://docs.vulkan.org/spec/latest/_images/ray_tracing_execution.svg) Figure 1. Ray tracing pipeline execution Caption

Interaction between the different shader stages in the ray tracing pipeline

Within the ray tracing pipeline, a [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instruction **can** be called to perform a [ray traversal](raytraversal.md#ray-traversal) that invokes the various ray tracing shader stages during its execution. The relationship between the ray tracing pipeline object and the geometries present in the acceleration structure traversed is passed into the ray tracing command in a [VkBuffer](resources.md#VkBuffer) object known as a *shader binding table*. `OpExecuteCallableKHR` can also be used in ray tracing pipelines to invoke a [callable shader](shaders.md#shaders-callable).

During execution, control alternates between scheduling and other operations. The scheduling functionality is implementation-specific and is responsible for workload execution. The shader stages are programmable. [*Traversal*](raytraversal.md#ray-traversal), which refers to the process of traversing acceleration structures to find potential intersections of rays with geometry, is fixed function.

The programmable portions of the pipeline are exposed in a single-ray programming model, with each invocation handling one ray at a time. Memory operations **can** be synchronized using standard memory barriers. The `Workgroup` scope and variables with a storage class of `Workgroup` **must** not be used in the ray tracing pipeline.

## Shader Call Instructions {#ray-tracing-shader-call}

A *shader call* is an instruction which **may** cause execution to continue elsewhere by creating one or more invocations that execute a different shader stage.

The following table lists all shader call instructions and which stages each one **can** directly call.

  Instruction                                 Intersection   Any-Hit   Closest Hit   Miss   Callable
  ------------------------------------------- -------------- --------- ------------- ------ ----------
  `OpTraceRayKHR`                             X              X         X             X      
  `OpTraceRayMotionNV`                        X              X         X             X      
  `OpReportIntersectionKHR`                                  X                              
  `OpExecuteCallableKHR`                                                                    X
  `OpHitObjectTraceRayNV`                     X              X                              
  `OpHitObjectTraceRayMotionNV`               X              X                              
  `OpHitObjectExecuteShaderNV`                                         X             X      
  `OpHitObjectExecuteShaderEXT`                                        X             X      
  `OpHitObjectTraceRayEXT`                    X              X                              
  `OpHitObjectReorderExecuteShaderEXT`                                 X             X      
  `OpHitObjectTraceReorderExecuteEXT`         X              X         X             X      
  `OpHitObjectTraceRayMotionEXT`              X              X                              
  `OpHitObjectTraceMotionReorderExecuteEXT`   X              X         X             X      

The invocations created by shader call instructions are grouped into subgroups by the implementation. Those subgroups **may** be unrelated to the subgroup of the parent invocation.

*Pipeline trace ray instructions* **can** be used recursively; invoked shaders **can** themselves execute pipeline trace ray instructions, to a maximum depth defined by the [`maxRecursionDepth`](limits.md#limits-maxRecursionDepth) or [`maxRayRecursionDepth`](limits.md#limits-maxRayRecursionDepth) limit.

Shaders directly invoked from the API always have a recursion depth of 0; each shader executed by a pipeline trace ray instruction has a recursion depth one higher than the recursion depth of the shader which invoked it. Applications **must** not invoke a shader with a recursion depth greater than the value of `maxRecursionDepth` or `maxPipelineRayRecursionDepth` specified in the pipeline.

There is no explicit recursion limit for other shader call instructions which may recurse (e.g. `OpExecuteCallableKHR`) but there is an upper bound determined by the [stack size](#ray-tracing-pipeline-stack).

An *invocation repack instruction* is a ray tracing instruction where the implementation **may** change the set of invocations that are executing. When a repack instruction is encountered, the invocation is suspended and a new invocation begins and executes the instruction. After executing the repack instruction (which **may** result in other ray tracing shader stages executing) the new invocation ends and the original invocation is resumed, but it **may** be resumed in a different subgroup or at a different `SubgroupLocalInvocationId` within the same subgroup.

The `OpTraceRayKHR`, `OpTraceRayMotionNV`, `OpReorderThreadWithHintNV`, `OpReorderThreadWithHitObjectNV`, `OpReorderThreadWithHintEXT`, `OpReorderThreadWithHitObjectEXT`, `OpHitObjectTraceRayEXT`, `OpHitObjectReorderExecuteShaderEXT`, `OpHitObjectTraceReorderExecuteEXT`, `OpHitObjectTraceRayMotionEXT`, `OpHitObjectTraceMotionReorderExecuteEXT`, `OpReportIntersectionKHR`, and `OpExecuteCallableKHR` instructions are invocation repack instructions.

The invocations that are executing before a shader call instruction, after the instruction, or are created by the instruction, are [shader-call-related](../appendices/memorymodel.md#shader-call-related).

If the implementation changes the composition of subgroups, the values of `SubgroupSize`, `SubgroupLocalInvocationId`, `SMIDNV`, `WarpIDNV`, and builtin variables that are derived from them (`SubgroupEqMask`, `SubgroupGeMask`, `SubgroupGtMask`, `SubgroupLeMask`, `SubgroupLtMask`) **must** be changed accordingly by the invocation repack instruction. The application **must** use [`Volatile` semantics](../appendices/spirvenv.md#builtin-volatile-semantics) on these `BuiltIn` variables when used in the ray generation, closest hit, miss, intersection, and callable shaders. Similarly, the application **must** use `Volatile` semantics on any `RayTmaxKHR` decorated `BuiltIn` used in an intersection shader.

+-----------------------------------+----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+
|                                   | [Subgroup operations](shaders.md#shaders-group-operations) are permitted in the programmable ray tracing shader stages. However, shader call instructions place a bound on where results of subgroup instructions or subgroup-scoped instructions that execute the dynamic instance of that instruction are potentially valid. For example, care **must** be taken when using the result of a ballot operation that was computed before an invocation repack instruction, after that repack instruction. The ballot **may** be incorrect as the set of invocations could have changed. |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
|                                   | While the `SubgroupSize` built-in is required to be declared `Volatile`, its value will never change unless [VK_PIPELINE_SHADER_STAGE_CREATE_ALLOW_VARYING_SUBGROUP_SIZE_BIT](pipelines.md#VkPipelineShaderStageCreateFlagBits) is set on pipeline creation, as without that bit set, its value is required to match that of [VkPhysicalDeviceSubgroupProperties](limits.md#VkPhysicalDeviceSubgroupProperties)::`subgroupSize`.                                                                                                                                                       |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
|                                   | For clock operations, the value of a `Subgroup` scoped `OpReadClockKHR` read before the dynamic instance of a repack instruction **should** not be compared to the result of that clock instruction after the repack instruction.                                                                                                                                                                                                                                                                                                                                                      |
+-----------------------------------+----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+

When a ray tracing shader executes a dynamic instance of an invocation repack instruction which results in another ray tracing shader being invoked, their instructions are related by [shader-call-order](../appendices/memorymodel.md#shader-call-order).

For ray tracing invocations that are [shader-call-related](../appendices/memorymodel.md#shader-call-related):

- [memory operations](../appendices/memorymodel.md#memory-model-memory-operation) on `StorageBuffer`, `Image`, and `ShaderRecordBufferKHR` storage classes **can** be synchronized using the `ShaderCallKHR` scope.

- the `CallableDataKHR`, `IncomingCallableDataKHR`, `RayPayloadKHR`, `HitAttributeKHR`, and `IncomingRayPayloadKHR` storage classes are [system-synchronized](../appendices/memorymodel.md#memory-model-shader-io) and no application availability and visibility operations are required.

- memory operations within a single invocation before and after the shader call instruction are ordered by [program-order](../appendices/memorymodel.md#memory-model-program-order) and do not require explicit synchronization.

## Ray Tracing Commands

*Ray tracing commands* provoke work in the ray tracing pipeline. Ray tracing commands are recorded into a command buffer and when executed by a queue will produce work that executes according to the bound ray tracing pipeline. A ray tracing pipeline **must** be bound to a command buffer before any ray tracing commands are recorded in that command buffer.

To dispatch ray tracing use:

    // Provided by VK_KHR_ray_tracing_pipeline
    void vkCmdTraceRaysKHR(
        VkCommandBuffer                             commandBuffer,
        const VkStridedDeviceAddressRegionKHR*      pRaygenShaderBindingTable,
        const VkStridedDeviceAddressRegionKHR*      pMissShaderBindingTable,
        const VkStridedDeviceAddressRegionKHR*      pHitShaderBindingTable,
        const VkStridedDeviceAddressRegionKHR*      pCallableShaderBindingTable,
        uint32_t                                    width,
        uint32_t                                    height,
        uint32_t                                    depth);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pRaygenShaderBindingTable` is a [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) that holds the shader binding table data for the ray generation shader stage.

- `pMissShaderBindingTable` is a [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) that holds the shader binding table data for the miss shader stage.

- `pHitShaderBindingTable` is a [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) that holds the shader binding table data for the hit shader stage.

- `pCallableShaderBindingTable` is a [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) that holds the shader binding table data for the callable shader stage.

- `width` is the width of the ray trace query dimensions.

- `height` is the height of the ray trace query dimensions.

- `depth` is the depth of the ray trace query dimensions.

When the command is executed, a ray generation group of `width` × `height` × `depth` rays is assembled.

### Valid Usage

- VUID-vkCmdTraceRaysKHR-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdTraceRaysKHR-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdTraceRaysKHR-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdTraceRaysKHR-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysKHR-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysKHR-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysKHR-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysKHR-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdTraceRaysKHR-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysKHR-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysKHR-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysKHR-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysKHR-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdTraceRaysKHR-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdTraceRaysKHR-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdTraceRaysKHR-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdTraceRaysKHR-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysKHR-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysKHR-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysKHR-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdTraceRaysKHR-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdTraceRaysKHR-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdTraceRaysKHR-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdTraceRaysKHR-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdTraceRaysKHR-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdTraceRaysKHR-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysKHR-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdTraceRaysKHR-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdTraceRaysKHR-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdTraceRaysKHR-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdTraceRaysKHR-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysKHR-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysKHR-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysKHR-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysKHR-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdTraceRaysKHR-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdTraceRaysKHR-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdTraceRaysKHR-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdTraceRaysKHR-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdTraceRaysKHR-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdTraceRaysKHR-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdTraceRaysKHR-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdTraceRaysKHR-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdTraceRaysKHR-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdTraceRaysKHR-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdTraceRaysKHR-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdTraceRaysKHR-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdTraceRaysKHR-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdTraceRaysKHR-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdTraceRaysKHR-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdTraceRaysKHR-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysKHR-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysKHR-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdTraceRaysKHR-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdTraceRaysKHR-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdTraceRaysKHR-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdTraceRaysKHR-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdTraceRaysKHR-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdTraceRaysKHR-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdTraceRaysKHR-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdTraceRaysKHR-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdTraceRaysKHR-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdTraceRaysKHR-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdTraceRaysKHR-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdTraceRaysKHR-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdTraceRaysKHR-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdTraceRaysKHR-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdTraceRaysKHR-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdTraceRaysKHR-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdTraceRaysKHR-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdTraceRaysKHR-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdTraceRaysKHR-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdTraceRaysKHR-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdTraceRaysKHR-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdTraceRaysKHR-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdTraceRaysKHR-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdTraceRaysKHR-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdTraceRaysKHR-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdTraceRaysKHR-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdTraceRaysKHR-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysKHR-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysKHR-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysKHR-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdTraceRaysKHR-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdTraceRaysKHR-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdTraceRaysKHR-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysKHR-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysKHR-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdTraceRaysKHR-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysKHR-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdTraceRaysKHR-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdTraceRaysKHR-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdTraceRaysKHR-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdTraceRaysKHR-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdTraceRaysKHR-None-03429\
  Any shader group handle referenced by this call **must** have been queried from the bound ray tracing pipeline

- VUID-vkCmdTraceRaysKHR-None-09458\
  If the bound ray tracing pipeline state was created with the [VK_DYNAMIC_STATE_RAY_TRACING_PIPELINE_STACK_SIZE_KHR](pipelines.md#VkDynamicState) dynamic state enabled then [vkCmdSetRayTracingPipelineStackSizeKHR](pipelines.md#vkCmdSetRayTracingPipelineStackSizeKHR) **must** have been called in the current command buffer prior to this trace command

- VUID-vkCmdTraceRaysKHR-None-11319\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the value of the address at the expected location in shader record data **must** be a valid address

<!-- -->

- VUID-vkCmdTraceRaysKHR-maxPipelineRayRecursionDepth-03679\
  This command **must** not cause a shader call instruction to be executed from a shader invocation with a [recursion depth](#ray-tracing-recursion-depth) greater than the value of `maxPipelineRayRecursionDepth` used to create the bound ray tracing pipeline

- VUID-vkCmdTraceRaysKHR-commandBuffer-03635\
  `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdTraceRaysKHR-micromap-11640\
  If a [VK_DESCRIPTOR_TYPE_ACCELERATION_STRUCTURE_KHR](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, the access is not through an `OpRayQueryProceedKHR` operation, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) or [VkAccelerationStructureTrianglesOpacityMicromapEXT](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapEXT) structure included in its `pNext` chain, the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** have been created with `flags` that includes [VK_PIPELINE_CREATE_RAY_TRACING_OPACITY_MICROMAP_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

<!-- -->

- VUID-vkCmdTraceRaysKHR-size-04023\
  The `size` member of `pRayGenShaderBindingTable` **must** be equal to its `stride` member

<!-- -->

- VUID-vkCmdTraceRaysKHR-pRayGenShaderBindingTable-03681\
  `pRaygenShaderBindingTable->deviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysKHR-pRayGenShaderBindingTable-03682\
  `pRaygenShaderBindingTable->deviceAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysKHR-pMissShaderBindingTable-03684\
  `pMissShaderBindingTable->deviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysKHR-pMissShaderBindingTable-03685\
  `pMissShaderBindingTable->deviceAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysKHR-stride-03686\
  `pMissShaderBindingTable->stride` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupHandleAlignment`

- VUID-vkCmdTraceRaysKHR-stride-04029\
  `pMissShaderBindingTable->stride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxShaderGroupStride`

- VUID-vkCmdTraceRaysKHR-pHitShaderBindingTable-03688\
  `pHitShaderBindingTable->deviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysKHR-pHitShaderBindingTable-03689\
  `pHitShaderBindingTable->deviceAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysKHR-stride-03690\
  `pHitShaderBindingTable->stride` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupHandleAlignment`

- VUID-vkCmdTraceRaysKHR-stride-04035\
  `pHitShaderBindingTable->stride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxShaderGroupStride`

- VUID-vkCmdTraceRaysKHR-pCallableShaderBindingTable-03692\
  `pCallableShaderBindingTable->deviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysKHR-pCallableShaderBindingTable-03693\
  `pCallableShaderBindingTable->deviceAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysKHR-stride-03694\
  `pCallableShaderBindingTable->stride` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupHandleAlignment`

- VUID-vkCmdTraceRaysKHR-stride-04041\
  `pCallableShaderBindingTable->stride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxShaderGroupStride`

- VUID-vkCmdTraceRaysKHR-flags-03511\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_MISS_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), the entries in the table identified by `pMissShaderBindingTable->deviceAddress` accessed as a result of this command in order to execute a miss shader **must** not be zero

- VUID-vkCmdTraceRaysKHR-flags-03512\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_ANY_HIT_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed as a result of this command in order to execute an any-hit shader **must** not be zero

- VUID-vkCmdTraceRaysKHR-flags-03513\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_CLOSEST_HIT_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed as a result of this command in order to execute a closest hit shader **must** not be zero

- VUID-vkCmdTraceRaysKHR-flags-03514\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_INTERSECTION_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed as a result of this command in order to execute an intersection shader **must** not be zero

- VUID-vkCmdTraceRaysKHR-pHitShaderBindingTable-04735\
  Any non-zero hit shader group entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed by this call from a geometry with a `geometryType` of [VK_GEOMETRY_TYPE_TRIANGLES_KHR](resources.md#VkGeometryTypeNV) **must** have been created with [VK_RAY_TRACING_SHADER_GROUP_TYPE_TRIANGLES_HIT_GROUP_KHR](pipelines.md#VkRayTracingShaderGroupTypeNV)

- VUID-vkCmdTraceRaysKHR-pHitShaderBindingTable-04736\
  Any non-zero hit shader group entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed by this call from a geometry with a `geometryType` of [VK_GEOMETRY_TYPE_AABBS_KHR](resources.md#VkGeometryTypeNV) **must** have been created with [VK_RAY_TRACING_SHADER_GROUP_TYPE_PROCEDURAL_HIT_GROUP_KHR](pipelines.md#VkRayTracingShaderGroupTypeNV)

<!-- -->

- VUID-vkCmdTraceRaysKHR-width-03638\
  `width` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\] × `VkPhysicalDeviceLimits`::`maxComputeWorkGroupSize`\[0\]

- VUID-vkCmdTraceRaysKHR-height-03639\
  `height` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\] × `VkPhysicalDeviceLimits`::`maxComputeWorkGroupSize`\[1\]

- VUID-vkCmdTraceRaysKHR-depth-03640\
  `depth` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\] × `VkPhysicalDeviceLimits`::`maxComputeWorkGroupSize`\[2\]

- VUID-vkCmdTraceRaysKHR-width-03641\
  `width` × `height` × `depth` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxRayDispatchInvocationCount`

<!-- -->

- VUID-vkCmdTraceRaysKHR-allowClusterAccelerationStructure-10578\
  If the traced geometry contains a cluster acceleration structure, then [VkRayTracingPipelineClusterAccelerationStructureCreateInfoNV](pipelines.md#VkRayTracingPipelineClusterAccelerationStructureCreateInfoNV)::`allowClusterAccelerationStructure` **must** have been set for that pipeline

### Valid Usage (Implicit)

- VUID-vkCmdTraceRaysKHR-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdTraceRaysKHR-pRaygenShaderBindingTable-parameter\
  `pRaygenShaderBindingTable` **must** be a valid pointer to a valid [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) structure

- VUID-vkCmdTraceRaysKHR-pMissShaderBindingTable-parameter\
  `pMissShaderBindingTable` **must** be a valid pointer to a valid [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) structure

- VUID-vkCmdTraceRaysKHR-pHitShaderBindingTable-parameter\
  `pHitShaderBindingTable` **must** be a valid pointer to a valid [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) structure

- VUID-vkCmdTraceRaysKHR-pCallableShaderBindingTable-parameter\
  `pCallableShaderBindingTable` **must** be a valid pointer to a valid [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) structure

- VUID-vkCmdTraceRaysKHR-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdTraceRaysKHR-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdTraceRaysKHR-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdTraceRaysKHR-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdTraceRaysKHR-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdTraceRaysKHR is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

When invocation mask image usage is enabled in the bound ray tracing pipeline, the pipeline uses an invocation mask image specified by the command:

    // Provided by VK_HUAWEI_invocation_mask
    void vkCmdBindInvocationMaskHUAWEI(
        VkCommandBuffer                             commandBuffer,
        VkImageView                                 imageView,
        VkImageLayout                               imageLayout);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `imageView` is an image view handle specifying the invocation mask image. `imageView` **may** be [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), which is equivalent to specifying a view of an image filled with ones value.

- `imageLayout` is the layout that the image subresources accessible from `imageView` will be in when the invocation mask image is accessed.

### Valid Usage

- VUID-vkCmdBindInvocationMaskHUAWEI-None-04976\
  The [`invocationMask`](features.md#features-invocationMask) feature **must** be enabled

- VUID-vkCmdBindInvocationMaskHUAWEI-imageView-04977\
  If `imageView` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), it **must** be a valid [VkImageView](resources.md#VkImageView) handle of type [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdBindInvocationMaskHUAWEI-imageView-04978\
  If `imageView` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), it **must** have a format of [VK_FORMAT_R8_UINT](formats.md#VkFormat)

- VUID-vkCmdBindInvocationMaskHUAWEI-imageView-04979\
  If `imageView` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), it **must** have been created with the [VK_IMAGE_USAGE_INVOCATION_MASK_BIT_HUAWEI](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdBindInvocationMaskHUAWEI-imageView-04980\
  If `imageView` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), `imageLayout` **must** be [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-vkCmdBindInvocationMaskHUAWEI-width-04981\
  Thread mask image resolution **must** match the `width` and `height` in [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR)

- VUID-vkCmdBindInvocationMaskHUAWEI-None-04982\
  Each element in the invocation mask image **must** have the value `0` or `1`. The value 1 means the invocation is active

- VUID-vkCmdBindInvocationMaskHUAWEI-depth-04983\
  `depth` in [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR) **must** be 1

### Valid Usage (Implicit)

- VUID-vkCmdBindInvocationMaskHUAWEI-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdBindInvocationMaskHUAWEI-imageView-parameter\
  If `imageView` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), `imageView` **must** be a valid [VkImageView](resources.md#VkImageView) handle

- VUID-vkCmdBindInvocationMaskHUAWEI-imageLayout-parameter\
  `imageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdBindInvocationMaskHUAWEI-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdBindInvocationMaskHUAWEI-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdBindInvocationMaskHUAWEI-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdBindInvocationMaskHUAWEI-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdBindInvocationMaskHUAWEI-commonparent\
  Both of `commandBuffer`, and `imageView` that are valid handles of non-ignored parameters **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | State                                                                     |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdBindInvocationMaskHUAWEI is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To dispatch ray tracing, with some parameters sourced on the device, use:

    // Provided by VK_KHR_ray_tracing_pipeline
    void vkCmdTraceRaysIndirectKHR(
        VkCommandBuffer                             commandBuffer,
        const VkStridedDeviceAddressRegionKHR*      pRaygenShaderBindingTable,
        const VkStridedDeviceAddressRegionKHR*      pMissShaderBindingTable,
        const VkStridedDeviceAddressRegionKHR*      pHitShaderBindingTable,
        const VkStridedDeviceAddressRegionKHR*      pCallableShaderBindingTable,
        VkDeviceAddress                             indirectDeviceAddress);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pRaygenShaderBindingTable` is a [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) that holds the shader binding table data for the ray generation shader stage.

- `pMissShaderBindingTable` is a [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) that holds the shader binding table data for the miss shader stage.

- `pHitShaderBindingTable` is a [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) that holds the shader binding table data for the hit shader stage.

- `pCallableShaderBindingTable` is a [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) that holds the shader binding table data for the callable shader stage.

- `indirectDeviceAddress` is a buffer device address which is a pointer to a [VkTraceRaysIndirectCommandKHR](#VkTraceRaysIndirectCommandKHR) structure containing the trace ray parameters.

`vkCmdTraceRaysIndirectKHR` behaves similarly to [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR) except that the ray trace query dimensions are read by the device from `indirectDeviceAddress` during execution.

### Valid Usage

- VUID-vkCmdTraceRaysIndirectKHR-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdTraceRaysIndirectKHR-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdTraceRaysIndirectKHR-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdTraceRaysIndirectKHR-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdTraceRaysIndirectKHR-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdTraceRaysIndirectKHR-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdTraceRaysIndirectKHR-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdTraceRaysIndirectKHR-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdTraceRaysIndirectKHR-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdTraceRaysIndirectKHR-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdTraceRaysIndirectKHR-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdTraceRaysIndirectKHR-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdTraceRaysIndirectKHR-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdTraceRaysIndirectKHR-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdTraceRaysIndirectKHR-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysIndirectKHR-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdTraceRaysIndirectKHR-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdTraceRaysIndirectKHR-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdTraceRaysIndirectKHR-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdTraceRaysIndirectKHR-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysIndirectKHR-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysIndirectKHR-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysIndirectKHR-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysIndirectKHR-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdTraceRaysIndirectKHR-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdTraceRaysIndirectKHR-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdTraceRaysIndirectKHR-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdTraceRaysIndirectKHR-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdTraceRaysIndirectKHR-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdTraceRaysIndirectKHR-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdTraceRaysIndirectKHR-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdTraceRaysIndirectKHR-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdTraceRaysIndirectKHR-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdTraceRaysIndirectKHR-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdTraceRaysIndirectKHR-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdTraceRaysIndirectKHR-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdTraceRaysIndirectKHR-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysIndirectKHR-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysIndirectKHR-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdTraceRaysIndirectKHR-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdTraceRaysIndirectKHR-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdTraceRaysIndirectKHR-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdTraceRaysIndirectKHR-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirectKHR-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdTraceRaysIndirectKHR-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdTraceRaysIndirectKHR-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdTraceRaysIndirectKHR-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdTraceRaysIndirectKHR-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdTraceRaysIndirectKHR-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdTraceRaysIndirectKHR-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdTraceRaysIndirectKHR-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdTraceRaysIndirectKHR-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdTraceRaysIndirectKHR-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdTraceRaysIndirectKHR-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdTraceRaysIndirectKHR-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdTraceRaysIndirectKHR-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdTraceRaysIndirectKHR-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdTraceRaysIndirectKHR-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdTraceRaysIndirectKHR-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdTraceRaysIndirectKHR-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdTraceRaysIndirectKHR-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdTraceRaysIndirectKHR-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdTraceRaysIndirectKHR-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdTraceRaysIndirectKHR-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdTraceRaysIndirectKHR-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdTraceRaysIndirectKHR-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysIndirectKHR-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysIndirectKHR-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysIndirectKHR-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdTraceRaysIndirectKHR-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdTraceRaysIndirectKHR-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdTraceRaysIndirectKHR-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirectKHR-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirectKHR-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdTraceRaysIndirectKHR-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirectKHR-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdTraceRaysIndirectKHR-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdTraceRaysIndirectKHR-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdTraceRaysIndirectKHR-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdTraceRaysIndirectKHR-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdTraceRaysIndirectKHR-None-03429\
  Any shader group handle referenced by this call **must** have been queried from the bound ray tracing pipeline

- VUID-vkCmdTraceRaysIndirectKHR-None-09458\
  If the bound ray tracing pipeline state was created with the [VK_DYNAMIC_STATE_RAY_TRACING_PIPELINE_STACK_SIZE_KHR](pipelines.md#VkDynamicState) dynamic state enabled then [vkCmdSetRayTracingPipelineStackSizeKHR](pipelines.md#vkCmdSetRayTracingPipelineStackSizeKHR) **must** have been called in the current command buffer prior to this trace command

- VUID-vkCmdTraceRaysIndirectKHR-None-11319\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the value of the address at the expected location in shader record data **must** be a valid address

<!-- -->

- VUID-vkCmdTraceRaysIndirectKHR-maxPipelineRayRecursionDepth-03679\
  This command **must** not cause a shader call instruction to be executed from a shader invocation with a [recursion depth](#ray-tracing-recursion-depth) greater than the value of `maxPipelineRayRecursionDepth` used to create the bound ray tracing pipeline

- VUID-vkCmdTraceRaysIndirectKHR-commandBuffer-03635\
  `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdTraceRaysIndirectKHR-micromap-11640\
  If a [VK_DESCRIPTOR_TYPE_ACCELERATION_STRUCTURE_KHR](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, the access is not through an `OpRayQueryProceedKHR` operation, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) or [VkAccelerationStructureTrianglesOpacityMicromapEXT](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapEXT) structure included in its `pNext` chain, the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** have been created with `flags` that includes [VK_PIPELINE_CREATE_RAY_TRACING_OPACITY_MICROMAP_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

<!-- -->

- VUID-vkCmdTraceRaysIndirectKHR-size-04023\
  The `size` member of `pRayGenShaderBindingTable` **must** be equal to its `stride` member

<!-- -->

- VUID-vkCmdTraceRaysIndirectKHR-pRayGenShaderBindingTable-03681\
  `pRaygenShaderBindingTable->deviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirectKHR-pRayGenShaderBindingTable-03682\
  `pRaygenShaderBindingTable->deviceAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysIndirectKHR-pMissShaderBindingTable-03684\
  `pMissShaderBindingTable->deviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirectKHR-pMissShaderBindingTable-03685\
  `pMissShaderBindingTable->deviceAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysIndirectKHR-stride-03686\
  `pMissShaderBindingTable->stride` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupHandleAlignment`

- VUID-vkCmdTraceRaysIndirectKHR-stride-04029\
  `pMissShaderBindingTable->stride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxShaderGroupStride`

- VUID-vkCmdTraceRaysIndirectKHR-pHitShaderBindingTable-03688\
  `pHitShaderBindingTable->deviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirectKHR-pHitShaderBindingTable-03689\
  `pHitShaderBindingTable->deviceAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysIndirectKHR-stride-03690\
  `pHitShaderBindingTable->stride` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupHandleAlignment`

- VUID-vkCmdTraceRaysIndirectKHR-stride-04035\
  `pHitShaderBindingTable->stride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxShaderGroupStride`

- VUID-vkCmdTraceRaysIndirectKHR-pCallableShaderBindingTable-03692\
  `pCallableShaderBindingTable->deviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirectKHR-pCallableShaderBindingTable-03693\
  `pCallableShaderBindingTable->deviceAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysIndirectKHR-stride-03694\
  `pCallableShaderBindingTable->stride` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupHandleAlignment`

- VUID-vkCmdTraceRaysIndirectKHR-stride-04041\
  `pCallableShaderBindingTable->stride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxShaderGroupStride`

- VUID-vkCmdTraceRaysIndirectKHR-flags-03511\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_MISS_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), the entries in the table identified by `pMissShaderBindingTable->deviceAddress` accessed as a result of this command in order to execute a miss shader **must** not be zero

- VUID-vkCmdTraceRaysIndirectKHR-flags-03512\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_ANY_HIT_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed as a result of this command in order to execute an any-hit shader **must** not be zero

- VUID-vkCmdTraceRaysIndirectKHR-flags-03513\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_CLOSEST_HIT_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed as a result of this command in order to execute a closest hit shader **must** not be zero

- VUID-vkCmdTraceRaysIndirectKHR-flags-03514\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_INTERSECTION_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed as a result of this command in order to execute an intersection shader **must** not be zero

- VUID-vkCmdTraceRaysIndirectKHR-pHitShaderBindingTable-04735\
  Any non-zero hit shader group entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed by this call from a geometry with a `geometryType` of [VK_GEOMETRY_TYPE_TRIANGLES_KHR](resources.md#VkGeometryTypeNV) **must** have been created with [VK_RAY_TRACING_SHADER_GROUP_TYPE_TRIANGLES_HIT_GROUP_KHR](pipelines.md#VkRayTracingShaderGroupTypeNV)

- VUID-vkCmdTraceRaysIndirectKHR-pHitShaderBindingTable-04736\
  Any non-zero hit shader group entries in the table identified by `pHitShaderBindingTable->deviceAddress` accessed by this call from a geometry with a `geometryType` of [VK_GEOMETRY_TYPE_AABBS_KHR](resources.md#VkGeometryTypeNV) **must** have been created with [VK_RAY_TRACING_SHADER_GROUP_TYPE_PROCEDURAL_HIT_GROUP_KHR](pipelines.md#VkRayTracingShaderGroupTypeNV)

<!-- -->

- VUID-vkCmdTraceRaysIndirectKHR-indirectDeviceAddress-03633\
  `indirectDeviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirectKHR-indirectDeviceAddress-03634\
  `indirectDeviceAddress` **must** be a multiple of `4`

- VUID-vkCmdTraceRaysIndirectKHR-indirectDeviceAddress-03636\
  All device addresses between `indirectDeviceAddress` and `indirectDeviceAddress` + `sizeof`(`VkTraceRaysIndirectCommandKHR`) - 1 **must** be in the buffer device address range of the same buffer

- VUID-vkCmdTraceRaysIndirectKHR-rayTracingPipelineTraceRaysIndirect-03637\
  The [`rayTracingPipelineTraceRaysIndirect`](#features-rayTracingPipelineTraceRaysIndirect) feature **must** be enabled

- VUID-vkCmdTraceRaysIndirectKHR-rayTracingMotionBlurPipelineTraceRaysIndirect-04951\
  If the bound ray tracing pipeline was created with [VK_PIPELINE_CREATE_RAY_TRACING_ALLOW_MOTION_BIT_NV](pipelines.md#VkPipelineCreateFlagBits), the `VkPhysicalDeviceRayTracingMotionBlurFeaturesNV`::`rayTracingMotionBlurPipelineTraceRaysIndirect` feature **must** be enabled

### Valid Usage (Implicit)

- VUID-vkCmdTraceRaysIndirectKHR-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdTraceRaysIndirectKHR-pRaygenShaderBindingTable-parameter\
  `pRaygenShaderBindingTable` **must** be a valid pointer to a valid [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) structure

- VUID-vkCmdTraceRaysIndirectKHR-pMissShaderBindingTable-parameter\
  `pMissShaderBindingTable` **must** be a valid pointer to a valid [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) structure

- VUID-vkCmdTraceRaysIndirectKHR-pHitShaderBindingTable-parameter\
  `pHitShaderBindingTable` **must** be a valid pointer to a valid [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) structure

- VUID-vkCmdTraceRaysIndirectKHR-pCallableShaderBindingTable-parameter\
  `pCallableShaderBindingTable` **must** be a valid pointer to a valid [VkStridedDeviceAddressRegionKHR](resources.md#VkStridedDeviceAddressRegionKHR) structure

- VUID-vkCmdTraceRaysIndirectKHR-indirectDeviceAddress-parameter\
  `indirectDeviceAddress` **must** be a valid `VkDeviceAddress` value

- VUID-vkCmdTraceRaysIndirectKHR-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdTraceRaysIndirectKHR-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdTraceRaysIndirectKHR-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdTraceRaysIndirectKHR-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdTraceRaysIndirectKHR-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdTraceRaysIndirectKHR is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkTraceRaysIndirectCommandKHR` structure is defined as:

    // Provided by VK_KHR_ray_tracing_pipeline
    typedef struct VkTraceRaysIndirectCommandKHR {
        uint32_t    width;
        uint32_t    height;
        uint32_t    depth;
    } VkTraceRaysIndirectCommandKHR;

- `width` is the width of the ray trace query dimensions.

- `height` is the height of the ray trace query dimensions.

- `depth` is the depth of the ray trace query dimensions.

The members of `VkTraceRaysIndirectCommandKHR` have the same meaning as the similarly named parameters of [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR).

### Valid Usage

- VUID-VkTraceRaysIndirectCommandKHR-width-03638\
  `width` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\] × `VkPhysicalDeviceLimits`::`maxComputeWorkGroupSize`\[0\]

- VUID-VkTraceRaysIndirectCommandKHR-height-03639\
  `height` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\] × `VkPhysicalDeviceLimits`::`maxComputeWorkGroupSize`\[1\]

- VUID-VkTraceRaysIndirectCommandKHR-depth-03640\
  `depth` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\] × `VkPhysicalDeviceLimits`::`maxComputeWorkGroupSize`\[2\]

- VUID-VkTraceRaysIndirectCommandKHR-width-03641\
  `width` × `height` × `depth` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxRayDispatchInvocationCount`

To dispatch ray tracing, with some parameters sourced on the device, use:

    // Provided by VK_KHR_ray_tracing_maintenance1 with VK_KHR_ray_tracing_pipeline
    void vkCmdTraceRaysIndirect2KHR(
        VkCommandBuffer                             commandBuffer,
        VkDeviceAddress                             indirectDeviceAddress);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `indirectDeviceAddress` is a buffer device address which is a pointer to a [VkTraceRaysIndirectCommand2KHR](#VkTraceRaysIndirectCommand2KHR) structure containing the trace ray parameters.

`vkCmdTraceRaysIndirect2KHR` behaves similarly to [vkCmdTraceRaysIndirectKHR](#vkCmdTraceRaysIndirectKHR) except that shader binding table parameters as well as dispatch dimensions are read by the device from `indirectDeviceAddress` during execution.

### Valid Usage

- VUID-vkCmdTraceRaysIndirect2KHR-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdTraceRaysIndirect2KHR-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdTraceRaysIndirect2KHR-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdTraceRaysIndirect2KHR-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdTraceRaysIndirect2KHR-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdTraceRaysIndirect2KHR-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdTraceRaysIndirect2KHR-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdTraceRaysIndirect2KHR-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdTraceRaysIndirect2KHR-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdTraceRaysIndirect2KHR-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdTraceRaysIndirect2KHR-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdTraceRaysIndirect2KHR-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdTraceRaysIndirect2KHR-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdTraceRaysIndirect2KHR-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdTraceRaysIndirect2KHR-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysIndirect2KHR-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdTraceRaysIndirect2KHR-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdTraceRaysIndirect2KHR-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdTraceRaysIndirect2KHR-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdTraceRaysIndirect2KHR-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysIndirect2KHR-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysIndirect2KHR-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysIndirect2KHR-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysIndirect2KHR-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdTraceRaysIndirect2KHR-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdTraceRaysIndirect2KHR-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdTraceRaysIndirect2KHR-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdTraceRaysIndirect2KHR-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdTraceRaysIndirect2KHR-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdTraceRaysIndirect2KHR-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdTraceRaysIndirect2KHR-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdTraceRaysIndirect2KHR-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysIndirect2KHR-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysIndirect2KHR-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdTraceRaysIndirect2KHR-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdTraceRaysIndirect2KHR-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdTraceRaysIndirect2KHR-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdTraceRaysIndirect2KHR-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdTraceRaysIndirect2KHR-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdTraceRaysIndirect2KHR-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdTraceRaysIndirect2KHR-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdTraceRaysIndirect2KHR-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdTraceRaysIndirect2KHR-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdTraceRaysIndirect2KHR-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdTraceRaysIndirect2KHR-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdTraceRaysIndirect2KHR-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdTraceRaysIndirect2KHR-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdTraceRaysIndirect2KHR-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdTraceRaysIndirect2KHR-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdTraceRaysIndirect2KHR-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdTraceRaysIndirect2KHR-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdTraceRaysIndirect2KHR-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdTraceRaysIndirect2KHR-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdTraceRaysIndirect2KHR-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdTraceRaysIndirect2KHR-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdTraceRaysIndirect2KHR-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdTraceRaysIndirect2KHR-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdTraceRaysIndirect2KHR-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdTraceRaysIndirect2KHR-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdTraceRaysIndirect2KHR-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdTraceRaysIndirect2KHR-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysIndirect2KHR-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysIndirect2KHR-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysIndirect2KHR-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdTraceRaysIndirect2KHR-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdTraceRaysIndirect2KHR-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdTraceRaysIndirect2KHR-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirect2KHR-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirect2KHR-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdTraceRaysIndirect2KHR-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirect2KHR-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdTraceRaysIndirect2KHR-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdTraceRaysIndirect2KHR-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdTraceRaysIndirect2KHR-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdTraceRaysIndirect2KHR-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdTraceRaysIndirect2KHR-None-03429\
  Any shader group handle referenced by this call **must** have been queried from the bound ray tracing pipeline

- VUID-vkCmdTraceRaysIndirect2KHR-None-09458\
  If the bound ray tracing pipeline state was created with the [VK_DYNAMIC_STATE_RAY_TRACING_PIPELINE_STACK_SIZE_KHR](pipelines.md#VkDynamicState) dynamic state enabled then [vkCmdSetRayTracingPipelineStackSizeKHR](pipelines.md#vkCmdSetRayTracingPipelineStackSizeKHR) **must** have been called in the current command buffer prior to this trace command

- VUID-vkCmdTraceRaysIndirect2KHR-None-11319\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the value of the address at the expected location in shader record data **must** be a valid address

<!-- -->

- VUID-vkCmdTraceRaysIndirect2KHR-maxPipelineRayRecursionDepth-03679\
  This command **must** not cause a shader call instruction to be executed from a shader invocation with a [recursion depth](#ray-tracing-recursion-depth) greater than the value of `maxPipelineRayRecursionDepth` used to create the bound ray tracing pipeline

- VUID-vkCmdTraceRaysIndirect2KHR-commandBuffer-03635\
  `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdTraceRaysIndirect2KHR-micromap-11640\
  If a [VK_DESCRIPTOR_TYPE_ACCELERATION_STRUCTURE_KHR](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, the access is not through an `OpRayQueryProceedKHR` operation, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) or [VkAccelerationStructureTrianglesOpacityMicromapEXT](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapEXT) structure included in its `pNext` chain, the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** have been created with `flags` that includes [VK_PIPELINE_CREATE_RAY_TRACING_OPACITY_MICROMAP_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

<!-- -->

- VUID-vkCmdTraceRaysIndirect2KHR-indirectDeviceAddress-03633\
  `indirectDeviceAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysIndirect2KHR-indirectDeviceAddress-03634\
  `indirectDeviceAddress` **must** be a multiple of `4`

- VUID-vkCmdTraceRaysIndirect2KHR-indirectDeviceAddress-03636\
  All device addresses between `indirectDeviceAddress` and `indirectDeviceAddress` + `sizeof`(`VkTraceRaysIndirectCommand2KHR`) - 1 **must** be in the buffer device address range of the same buffer

- VUID-vkCmdTraceRaysIndirect2KHR-rayTracingPipelineTraceRaysIndirect2-03637\
  The [`rayTracingPipelineTraceRaysIndirect2`](#features-rayTracingPipelineTraceRaysIndirect2) feature **must** be enabled

- VUID-vkCmdTraceRaysIndirect2KHR-rayTracingMotionBlurPipelineTraceRaysIndirect-04951\
  If the bound ray tracing pipeline was created with [VK_PIPELINE_CREATE_RAY_TRACING_ALLOW_MOTION_BIT_NV](pipelines.md#VkPipelineCreateFlagBits), the `VkPhysicalDeviceRayTracingMotionBlurFeaturesNV`::`rayTracingMotionBlurPipelineTraceRaysIndirect` feature **must** be enabled

### Valid Usage (Implicit)

- VUID-vkCmdTraceRaysIndirect2KHR-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdTraceRaysIndirect2KHR-indirectDeviceAddress-parameter\
  `indirectDeviceAddress` **must** be a valid `VkDeviceAddress` value

- VUID-vkCmdTraceRaysIndirect2KHR-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdTraceRaysIndirect2KHR-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdTraceRaysIndirect2KHR-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdTraceRaysIndirect2KHR-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdTraceRaysIndirect2KHR-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdTraceRaysIndirect2KHR is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkTraceRaysIndirectCommand2KHR` structure is defined as:

    // Provided by VK_KHR_ray_tracing_maintenance1 with VK_KHR_ray_tracing_pipeline
    typedef struct VkTraceRaysIndirectCommand2KHR {
        VkDeviceAddress    raygenShaderRecordAddress;
        VkDeviceSize       raygenShaderRecordSize;
        VkDeviceAddress    missShaderBindingTableAddress;
        VkDeviceSize       missShaderBindingTableSize;
        VkDeviceSize       missShaderBindingTableStride;
        VkDeviceAddress    hitShaderBindingTableAddress;
        VkDeviceSize       hitShaderBindingTableSize;
        VkDeviceSize       hitShaderBindingTableStride;
        VkDeviceAddress    callableShaderBindingTableAddress;
        VkDeviceSize       callableShaderBindingTableSize;
        VkDeviceSize       callableShaderBindingTableStride;
        uint32_t           width;
        uint32_t           height;
        uint32_t           depth;
    } VkTraceRaysIndirectCommand2KHR;

- `raygenShaderRecordAddress` is a `VkDeviceAddress` of the ray generation shader binding table record used by this command.

- `raygenShaderRecordSize` is a `VkDeviceSize` number of bytes corresponding to the ray generation shader binding table record at base address `raygenShaderRecordAddress`.

- `missShaderBindingTableAddress` is a `VkDeviceAddress` of the first record in the miss shader binding table used by this command.

- `missShaderBindingTableSize` is a `VkDeviceSize` number of bytes corresponding to the total size of the miss shader binding table at `missShaderBindingTableAddress` that may be accessed by this command.

- `missShaderBindingTableStride` is a `VkDeviceSize` number of bytes between records of the miss shader binding table.

- `hitShaderBindingTableAddress` is a `VkDeviceAddress` of the first record in the hit shader binding table used by this command.

- `hitShaderBindingTableSize` is a `VkDeviceSize` number of bytes corresponding to the total size of the hit shader binding table at `hitShaderBindingTableAddress` that may be accessed by this command.

- `hitShaderBindingTableStride` is a `VkDeviceSize` number of bytes between records of the hit shader binding table.

- `callableShaderBindingTableAddress` is a `VkDeviceAddress` of the first record in the callable shader binding table used by this command.

- `callableShaderBindingTableSize` is a `VkDeviceSize` number of bytes corresponding to the total size of the callable shader binding table at `callableShaderBindingTableAddress` that may be accessed by this command.

- `callableShaderBindingTableStride` is a `VkDeviceSize` number of bytes between records of the callable shader binding table.

- `width` is the width of the ray trace query dimensions.

- `height` is the height of the ray trace query dimensions.

- `depth` is the depth of the ray trace query dimensions.

The members of `VkTraceRaysIndirectCommand2KHR` have the same meaning as the similarly named parameters of [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR).

Indirect shader binding table buffer parameters **must** satisfy the same memory alignment and binding requirements as their counterparts in [vkCmdTraceRaysIndirectKHR](#vkCmdTraceRaysIndirectKHR) and [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR).

### Valid Usage

- VUID-VkTraceRaysIndirectCommand2KHR-pRayGenShaderBindingTable-03681\
  `raygenShaderRecordAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-VkTraceRaysIndirectCommand2KHR-pRayGenShaderBindingTable-03682\
  `raygenShaderRecordAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-VkTraceRaysIndirectCommand2KHR-pMissShaderBindingTable-03684\
  `missShaderBindingTableAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-VkTraceRaysIndirectCommand2KHR-pMissShaderBindingTable-03685\
  `missShaderBindingTableAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-VkTraceRaysIndirectCommand2KHR-stride-03686\
  `missShaderBindingTableStride` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupHandleAlignment`

- VUID-VkTraceRaysIndirectCommand2KHR-stride-04029\
  `missShaderBindingTableStride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxShaderGroupStride`

- VUID-VkTraceRaysIndirectCommand2KHR-pHitShaderBindingTable-03688\
  `hitShaderBindingTableAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-VkTraceRaysIndirectCommand2KHR-pHitShaderBindingTable-03689\
  `hitShaderBindingTableAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-VkTraceRaysIndirectCommand2KHR-stride-03690\
  `hitShaderBindingTableStride` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupHandleAlignment`

- VUID-VkTraceRaysIndirectCommand2KHR-stride-04035\
  `hitShaderBindingTableStride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxShaderGroupStride`

- VUID-VkTraceRaysIndirectCommand2KHR-pCallableShaderBindingTable-03692\
  `callableShaderBindingTableAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_SHADER_BINDING_TABLE_BIT_KHR](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-VkTraceRaysIndirectCommand2KHR-pCallableShaderBindingTable-03693\
  `callableShaderBindingTableAddress` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupBaseAlignment`

- VUID-VkTraceRaysIndirectCommand2KHR-stride-03694\
  `callableShaderBindingTableStride` **must** be a multiple of `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`shaderGroupHandleAlignment`

- VUID-VkTraceRaysIndirectCommand2KHR-stride-04041\
  `callableShaderBindingTableStride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxShaderGroupStride`

- VUID-VkTraceRaysIndirectCommand2KHR-flags-03511\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_MISS_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), the entries in the table identified by `missShaderBindingTableAddress` accessed as a result of this command in order to execute a miss shader **must** not be zero

- VUID-VkTraceRaysIndirectCommand2KHR-flags-03512\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_ANY_HIT_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), entries in the table identified by `hitShaderBindingTableAddress` accessed as a result of this command in order to execute an any-hit shader **must** not be zero

- VUID-VkTraceRaysIndirectCommand2KHR-flags-03513\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_CLOSEST_HIT_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), entries in the table identified by `hitShaderBindingTableAddress` accessed as a result of this command in order to execute a closest hit shader **must** not be zero

- VUID-VkTraceRaysIndirectCommand2KHR-flags-03514\
  If the bound ray tracing pipeline was created with `flags` that included [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_INTERSECTION_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), entries in the table identified by `hitShaderBindingTableAddress` accessed as a result of this command in order to execute an intersection shader **must** not be zero

- VUID-VkTraceRaysIndirectCommand2KHR-pHitShaderBindingTable-04735\
  Any non-zero hit shader group entries in the table identified by `hitShaderBindingTableAddress` accessed by this call from a geometry with a `geometryType` of [VK_GEOMETRY_TYPE_TRIANGLES_KHR](resources.md#VkGeometryTypeNV) **must** have been created with [VK_RAY_TRACING_SHADER_GROUP_TYPE_TRIANGLES_HIT_GROUP_KHR](pipelines.md#VkRayTracingShaderGroupTypeNV)

- VUID-VkTraceRaysIndirectCommand2KHR-pHitShaderBindingTable-04736\
  Any non-zero hit shader group entries in the table identified by `hitShaderBindingTableAddress` accessed by this call from a geometry with a `geometryType` of [VK_GEOMETRY_TYPE_AABBS_KHR](resources.md#VkGeometryTypeNV) **must** have been created with [VK_RAY_TRACING_SHADER_GROUP_TYPE_PROCEDURAL_HIT_GROUP_KHR](pipelines.md#VkRayTracingShaderGroupTypeNV)

<!-- -->

- VUID-VkTraceRaysIndirectCommand2KHR-width-03638\
  `width` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\] × `VkPhysicalDeviceLimits`::`maxComputeWorkGroupSize`\[0\]

- VUID-VkTraceRaysIndirectCommand2KHR-height-03639\
  `height` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\] × `VkPhysicalDeviceLimits`::`maxComputeWorkGroupSize`\[1\]

- VUID-VkTraceRaysIndirectCommand2KHR-depth-03640\
  `depth` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\] × `VkPhysicalDeviceLimits`::`maxComputeWorkGroupSize`\[2\]

- VUID-VkTraceRaysIndirectCommand2KHR-width-03641\
  `width` × `height` × `depth` **must** be less than or equal to `VkPhysicalDeviceRayTracingPipelinePropertiesKHR`::`maxRayDispatchInvocationCount`

### Valid Usage (Implicit)

- VUID-VkTraceRaysIndirectCommand2KHR-raygenShaderRecordAddress-parameter\
  `raygenShaderRecordAddress` **must** be a valid `VkDeviceAddress` value

- VUID-VkTraceRaysIndirectCommand2KHR-missShaderBindingTableAddress-parameter\
  `missShaderBindingTableAddress` **must** be a valid `VkDeviceAddress` value

- VUID-VkTraceRaysIndirectCommand2KHR-hitShaderBindingTableAddress-parameter\
  `hitShaderBindingTableAddress` **must** be a valid `VkDeviceAddress` value

- VUID-VkTraceRaysIndirectCommand2KHR-callableShaderBindingTableAddress-parameter\
  `callableShaderBindingTableAddress` **must** be a valid `VkDeviceAddress` value

To dispatch ray tracing for the [`VK_NV_ray_tracing`](../appendices/extensions.md#VK_NV_ray_tracing) extension use:

    // Provided by VK_NV_ray_tracing
    void vkCmdTraceRaysNV(
        VkCommandBuffer                             commandBuffer,
        VkBuffer                                    raygenShaderBindingTableBuffer,
        VkDeviceSize                                raygenShaderBindingOffset,
        VkBuffer                                    missShaderBindingTableBuffer,
        VkDeviceSize                                missShaderBindingOffset,
        VkDeviceSize                                missShaderBindingStride,
        VkBuffer                                    hitShaderBindingTableBuffer,
        VkDeviceSize                                hitShaderBindingOffset,
        VkDeviceSize                                hitShaderBindingStride,
        VkBuffer                                    callableShaderBindingTableBuffer,
        VkDeviceSize                                callableShaderBindingOffset,
        VkDeviceSize                                callableShaderBindingStride,
        uint32_t                                    width,
        uint32_t                                    height,
        uint32_t                                    depth);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `raygenShaderBindingTableBuffer` is the buffer object that holds the shader binding table data for the ray generation shader stage.

- `raygenShaderBindingOffset` is the offset in bytes (relative to `raygenShaderBindingTableBuffer`) of the ray generation shader being used for the trace.

- `missShaderBindingTableBuffer` is the buffer object that holds the shader binding table data for the miss shader stage.

- `missShaderBindingOffset` is the offset in bytes (relative to `missShaderBindingTableBuffer`) of the miss shader being used for the trace.

- `missShaderBindingStride` is the size in bytes of each shader binding table record in `missShaderBindingTableBuffer`.

- `hitShaderBindingTableBuffer` is the buffer object that holds the shader binding table data for the hit shader stages.

- `hitShaderBindingOffset` is the offset in bytes (relative to `hitShaderBindingTableBuffer`) of the hit shader group being used for the trace.

- `hitShaderBindingStride` is the size in bytes of each shader binding table record in `hitShaderBindingTableBuffer`.

- `callableShaderBindingTableBuffer` is the buffer object that holds the shader binding table data for the callable shader stage.

- `callableShaderBindingOffset` is the offset in bytes (relative to `callableShaderBindingTableBuffer`) of the callable shader being used for the trace.

- `callableShaderBindingStride` is the size in bytes of each shader binding table record in `callableShaderBindingTableBuffer`.

- `width` is the width of the ray trace query dimensions.

- `height` is the height of the ray trace query dimensions.

- `depth` is the depth of the ray trace query dimensions.

When the command is executed, a ray generation group of `width` × `height` × `depth` rays is assembled.

### Valid Usage

- VUID-vkCmdTraceRaysNV-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdTraceRaysNV-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdTraceRaysNV-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdTraceRaysNV-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysNV-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysNV-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysNV-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdTraceRaysNV-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdTraceRaysNV-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysNV-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysNV-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysNV-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysNV-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdTraceRaysNV-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdTraceRaysNV-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdTraceRaysNV-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdTraceRaysNV-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysNV-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysNV-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdTraceRaysNV-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdTraceRaysNV-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdTraceRaysNV-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdTraceRaysNV-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdTraceRaysNV-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdTraceRaysNV-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdTraceRaysNV-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysNV-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdTraceRaysNV-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdTraceRaysNV-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdTraceRaysNV-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdTraceRaysNV-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysNV-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysNV-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysNV-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdTraceRaysNV-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdTraceRaysNV-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdTraceRaysNV-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdTraceRaysNV-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdTraceRaysNV-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdTraceRaysNV-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdTraceRaysNV-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdTraceRaysNV-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdTraceRaysNV-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdTraceRaysNV-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdTraceRaysNV-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdTraceRaysNV-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdTraceRaysNV-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdTraceRaysNV-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdTraceRaysNV-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdTraceRaysNV-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdTraceRaysNV-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysNV-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdTraceRaysNV-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdTraceRaysNV-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdTraceRaysNV-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdTraceRaysNV-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdTraceRaysNV-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdTraceRaysNV-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdTraceRaysNV-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdTraceRaysNV-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdTraceRaysNV-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdTraceRaysNV-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdTraceRaysNV-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdTraceRaysNV-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdTraceRaysNV-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdTraceRaysNV-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdTraceRaysNV-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdTraceRaysNV-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdTraceRaysNV-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdTraceRaysNV-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdTraceRaysNV-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdTraceRaysNV-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdTraceRaysNV-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdTraceRaysNV-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdTraceRaysNV-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdTraceRaysNV-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdTraceRaysNV-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdTraceRaysNV-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdTraceRaysNV-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdTraceRaysNV-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysNV-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysNV-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdTraceRaysNV-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdTraceRaysNV-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdTraceRaysNV-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdTraceRaysNV-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysNV-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysNV-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdTraceRaysNV-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdTraceRaysNV-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdTraceRaysNV-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdTraceRaysNV-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdTraceRaysNV-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdTraceRaysNV-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdTraceRaysNV-None-03429\
  Any shader group handle referenced by this call **must** have been queried from the bound ray tracing pipeline

- VUID-vkCmdTraceRaysNV-None-09458\
  If the bound ray tracing pipeline state was created with the [VK_DYNAMIC_STATE_RAY_TRACING_PIPELINE_STACK_SIZE_KHR](pipelines.md#VkDynamicState) dynamic state enabled then [vkCmdSetRayTracingPipelineStackSizeKHR](pipelines.md#vkCmdSetRayTracingPipelineStackSizeKHR) **must** have been called in the current command buffer prior to this trace command

- VUID-vkCmdTraceRaysNV-None-11319\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the value of the address at the expected location in shader record data **must** be a valid address

- VUID-vkCmdTraceRaysNV-commandBuffer-04624\
  `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdTraceRaysNV-maxRecursionDepth-03625\
  This command **must** not cause a pipeline trace ray instruction to be executed from a shader invocation with a [recursion depth](#ray-tracing-recursion-depth) greater than the value of `maxRecursionDepth` used to create the bound ray tracing pipeline

- VUID-vkCmdTraceRaysNV-raygenShaderBindingTableBuffer-04042\
  If `raygenShaderBindingTableBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdTraceRaysNV-raygenShaderBindingOffset-02455\
  `raygenShaderBindingOffset` **must** be less than the size of `raygenShaderBindingTableBuffer`

- VUID-vkCmdTraceRaysNV-raygenShaderBindingOffset-02456\
  `raygenShaderBindingOffset` **must** be a multiple of `VkPhysicalDeviceRayTracingPropertiesNV`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysNV-missShaderBindingTableBuffer-04043\
  If `missShaderBindingTableBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdTraceRaysNV-missShaderBindingOffset-02457\
  `missShaderBindingOffset` **must** be less than the size of `missShaderBindingTableBuffer`

- VUID-vkCmdTraceRaysNV-missShaderBindingOffset-02458\
  `missShaderBindingOffset` **must** be a multiple of `VkPhysicalDeviceRayTracingPropertiesNV`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysNV-hitShaderBindingTableBuffer-04044\
  If `hitShaderBindingTableBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdTraceRaysNV-hitShaderBindingOffset-02459\
  `hitShaderBindingOffset` **must** be less than the size of `hitShaderBindingTableBuffer`

- VUID-vkCmdTraceRaysNV-hitShaderBindingOffset-02460\
  `hitShaderBindingOffset` **must** be a multiple of `VkPhysicalDeviceRayTracingPropertiesNV`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysNV-callableShaderBindingTableBuffer-04045\
  If `callableShaderBindingTableBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdTraceRaysNV-callableShaderBindingOffset-02461\
  `callableShaderBindingOffset` **must** be less than the size of `callableShaderBindingTableBuffer`

- VUID-vkCmdTraceRaysNV-callableShaderBindingOffset-02462\
  `callableShaderBindingOffset` **must** be a multiple of `VkPhysicalDeviceRayTracingPropertiesNV`::`shaderGroupBaseAlignment`

- VUID-vkCmdTraceRaysNV-missShaderBindingStride-02463\
  `missShaderBindingStride` **must** be a multiple of `VkPhysicalDeviceRayTracingPropertiesNV`::`shaderGroupHandleSize`

- VUID-vkCmdTraceRaysNV-hitShaderBindingStride-02464\
  `hitShaderBindingStride` **must** be a multiple of `VkPhysicalDeviceRayTracingPropertiesNV`::`shaderGroupHandleSize`

- VUID-vkCmdTraceRaysNV-callableShaderBindingStride-02465\
  `callableShaderBindingStride` **must** be a multiple of `VkPhysicalDeviceRayTracingPropertiesNV`::`shaderGroupHandleSize`

- VUID-vkCmdTraceRaysNV-missShaderBindingStride-02466\
  `missShaderBindingStride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPropertiesNV`::`maxShaderGroupStride`

- VUID-vkCmdTraceRaysNV-hitShaderBindingStride-02467\
  `hitShaderBindingStride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPropertiesNV`::`maxShaderGroupStride`

- VUID-vkCmdTraceRaysNV-callableShaderBindingStride-02468\
  `callableShaderBindingStride` **must** be less than or equal to `VkPhysicalDeviceRayTracingPropertiesNV`::`maxShaderGroupStride`

- VUID-vkCmdTraceRaysNV-width-02469\
  `width` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\]

- VUID-vkCmdTraceRaysNV-height-02470\
  `height` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\]

- VUID-vkCmdTraceRaysNV-depth-02471\
  `depth` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\]

- VUID-vkCmdTraceRaysNV-allowClusterAccelerationStructure-10577\
  If the traced geometry contains a cluster acceleration structure, then [VkRayTracingPipelineClusterAccelerationStructureCreateInfoNV](pipelines.md#VkRayTracingPipelineClusterAccelerationStructureCreateInfoNV)::`allowClusterAccelerationStructure` **must** have been set for that pipeline

### Valid Usage (Implicit)

- VUID-vkCmdTraceRaysNV-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdTraceRaysNV-raygenShaderBindingTableBuffer-parameter\
  `raygenShaderBindingTableBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdTraceRaysNV-missShaderBindingTableBuffer-parameter\
  If `missShaderBindingTableBuffer` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), `missShaderBindingTableBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdTraceRaysNV-hitShaderBindingTableBuffer-parameter\
  If `hitShaderBindingTableBuffer` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), `hitShaderBindingTableBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdTraceRaysNV-callableShaderBindingTableBuffer-parameter\
  If `callableShaderBindingTableBuffer` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), `callableShaderBindingTableBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdTraceRaysNV-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdTraceRaysNV-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdTraceRaysNV-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdTraceRaysNV-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdTraceRaysNV-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdTraceRaysNV-commonparent\
  Each of `callableShaderBindingTableBuffer`, `commandBuffer`, `hitShaderBindingTableBuffer`, `missShaderBindingTableBuffer`, and `raygenShaderBindingTableBuffer` that are valid handles of non-ignored parameters **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdTraceRaysNV is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

## Shader Binding Table

A *shader binding table* is a resource which establishes the relationship between the ray tracing pipeline and the acceleration structures that were built for the ray tracing pipeline. It indicates the shaders that operate on each geometry in an acceleration structure. In addition, it contains the resources accessed by each shader, including indices of textures, buffer device addresses, and constants. The application allocates and manages *shader binding tables* as [VkBuffer](resources.md#VkBuffer) objects.

Each entry in the shader binding table consists of `shaderGroupHandleSize` bytes of data, either as queried by [vkGetRayTracingShaderGroupHandlesKHR](pipelines.md#vkGetRayTracingShaderGroupHandlesKHR) to refer to those specified shaders, or all zeros to refer to a zero shader group. A zero shader group behaves as though it is a shader group consisting entirely of [VK_SHADER_UNUSED_KHR](pipelines.md#VK_SHADER_UNUSED_KHR). The remainder of the data specified by the stride is application-visible data that can be referenced by a `ShaderRecordBufferKHR` block in the shader.

The shader binding tables to use in a ray tracing pipeline are passed to the [vkCmdTraceRaysNV](#vkCmdTraceRaysNV) , [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR), or [vkCmdTraceRaysIndirectKHR](#vkCmdTraceRaysIndirectKHR) commands. Shader binding tables are read-only in shaders that are executing on the ray tracing pipeline.

Shader variables identified with the `ShaderRecordBufferKHR` storage class are used to access the provided shader binding table. Such variables **must** be:

- typed as `OpTypeStruct`, or an array of this type,

- identified with a `Block` decoration, and

- laid out explicitly using the `Offset`, `ArrayStride`, and `MatrixStride` decorations as specified in [Offset and Stride Assignment](interfaces.md#interfaces-resources-layout).

The `Offset` decoration for any member of a `Block`-decorated variable in the `ShaderRecordBufferKHR` storage class **must** not cause the space required for that variable to extend outside the range \[0, `maxStorageBufferRange`).

Accesses to the shader binding table from ray tracing pipelines **must** be [synchronized](synchronization.md#synchronization-dependencies) with the [VK_PIPELINE_STAGE_RAY_TRACING_SHADER_BIT_KHR](synchronization.md#VkPipelineStageFlagBits) [pipeline stage](synchronization.md#synchronization-pipeline-stages) and an [access type](synchronization.md#synchronization-access-types) of [VK_ACCESS_SHADER_READ_BIT](synchronization.md#VkAccessFlagBits).

  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Because different shader record buffers can be associated with the same shader, a shader variable with `ShaderRecordBufferKHR` storage class will not be dynamically uniform if different invocations of the same shader can reference different data in the shader record buffer, such as if the same shader occurs twice in the shader binding table with a different shader record buffer. In this case, if the `DescriptorHeapEXT` capability is not declared, when indexing resources based on values in the `ShaderRecordBufferKHR` storage class, the index should be decorated as `NonUniform`.
  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

### Indexing Rules {#shader-binding-table-indexing-rules}

In order to execute the correct shaders and access the correct resources during a ray tracing dispatch, the implementation **must** be able to locate shader binding table entries at various stages of execution. This is accomplished by defining a set of indexing rules that compute shader binding table record positions relative to the buffer's base address in memory. The application **must** organize the contents of the shader binding table's memory in a way that application of the indexing rules will lead to correct records.

#### Ray Generation Shaders {#_ray_generation_shaders}

Only one ray generation shader is executed per ray tracing dispatch.

For [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR), the location of the ray generation shader is specified by the `pRaygenShaderBindingTable->deviceAddress` parameter --- there is no indexing. All data accessed **must** be less than `pRaygenShaderBindingTable->size` bytes from `deviceAddress`. `pRaygenShaderBindingTable->stride` is unused, and **must** be equal to `pRaygenShaderBindingTable->size`.

For [vkCmdTraceRaysNV](#vkCmdTraceRaysNV), the location of the ray generation shader is specified by the `raygenShaderBindingTableBuffer` and `raygenShaderBindingOffset` parameters --- there is no indexing.

#### Hit Shaders {#shader-binding-table-hit-shader-indexing}

The base for the computation of intersection, any-hit, and closest hit shader locations is the `instanceShaderBindingTableRecordOffset` value stored with each instance of a top-level or mid-level acceleration structure ([VkAccelerationStructureInstanceKHR](accelstructures.md#VkAccelerationStructureInstanceKHR)). This value determines the beginning of the shader binding table records for a given instance.

In the following rule, `geometryIndex` refers to the [geometry index](accelstructures.md#acceleration-structure-geometry-index) of the intersected geometry within the instance.

The `sbtRecordOffset` and `sbtRecordStride` values are passed in as parameters to `traceNV`() or `traceRayEXT`() calls made in the shaders. See Section 8.19 (Ray Tracing Functions) of the OpenGL Shading Language Specification for more details. In SPIR-V, these correspond to the `SBTOffset` and `SBTStride` parameters to the [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instructions.

The result of this computation is then added to `pHitShaderBindingTable->deviceAddress`, a device address passed to [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR) , or `hitShaderBindingOffset`, a base offset passed to [vkCmdTraceRaysNV](#vkCmdTraceRaysNV) .

For [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR), the complete rule to compute a hit shader binding table record address in the `pHitShaderBindingTable` is:

: `pHitShaderBindingTable->deviceAddress` + `pHitShaderBindingTable->stride` × ( `instanceShaderBindingTableRecordOffset` + `geometryIndex` × `sbtRecordStride` + `sbtRecordOffset` )

All data accessed **must** be less than `pHitShaderBindingTable->size` bytes from the base address.

For [vkCmdTraceRaysNV](#vkCmdTraceRaysNV), the offset and stride come from direct parameters, so the full rule to compute a hit shader binding table record address in the `hitShaderBindingTableBuffer` is:

: `hitShaderBindingOffset` + `hitShaderBindingStride` × ( `instanceShaderBindingTableRecordOffset` + `geometryIndex` × `sbtRecordStride` + `sbtRecordOffset` )

#### Miss Shaders {#_miss_shaders}

A miss shader is executed whenever a ray query fails to find an intersection for the given scene geometry. Multiple miss shaders **may** be executed throughout a ray tracing dispatch.

The base for the computation of miss shader locations is `pMissShaderBindingTable->deviceAddress`, a device address passed into [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR) , or `missShaderBindingOffset`, a base offset passed into [vkCmdTraceRaysNV](#vkCmdTraceRaysNV) .

The `missIndex` value is passed in as a parameter to `traceNV`() or `traceRayEXT`() calls made in the shaders. See Section 8.19 (Ray Tracing Functions) of the OpenGL Shading Language Specification for more details. In SPIR-V, this corresponds to the `MissIndex` parameter to the [pipeline trace ray](../appendices/glossary.md#glossary-pipeline-trace-ray) instructions.

For [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR), the complete rule to compute a miss shader binding table record address in the `pMissShaderBindingTable` is:

: `pMissShaderBindingTable->deviceAddress` + `pMissShaderBindingTable->stride` × `missIndex`

All data accessed **must** be less than `pMissShaderBindingTable->size` bytes from the base address.

For [vkCmdTraceRaysNV](#vkCmdTraceRaysNV), the offset and stride come from direct parameters, so the full rule to compute a miss shader binding table record address in the `missShaderBindingTableBuffer` is:

: `missShaderBindingOffset` + `missShaderBindingStride` × `missIndex`

#### Callable Shaders {#_callable_shaders}

A callable shader is executed when requested by a ray tracing shader. Multiple callable shaders **may** be executed throughout a ray tracing dispatch.

The base for the computation of callable shader locations is `pCallableShaderBindingTable->deviceAddress`, a device address passed into [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR) , or `callableShaderBindingOffset`, a base offset passed into [vkCmdTraceRaysNV](#vkCmdTraceRaysNV) .

The `sbtRecordIndex` value is passed in as a parameter to `executeCallableNV`() or `executeCallableEXT`() calls made in the shaders. See Section 8.19 (Ray Tracing Functions) of the OpenGL Shading Language Specification for more details. In SPIR-V, this corresponds to the `SBTIndex` parameter to the `OpExecuteCallableNV` or `OpExecuteCallableKHR` instruction.

For [vkCmdTraceRaysKHR](#vkCmdTraceRaysKHR), the complete rule to compute a callable shader binding table record address in the `pCallableShaderBindingTable` is:

: `pCallableShaderBindingTable->deviceAddress` + `pCallableShaderBindingTable->stride` × `sbtRecordIndex`

All data accessed **must** be less than `pCallableShaderBindingTable->size` bytes from the base address.

For [vkCmdTraceRaysNV](#vkCmdTraceRaysNV), the offset and stride come from direct parameters, so the full rule to compute a callable shader binding table record address in the `callableShaderBindingTableBuffer` is:

: `callableShaderBindingOffset` + `callableShaderBindingStride` × `sbtRecordIndex`

## Ray Tracing Pipeline Stack

Ray tracing pipelines have a potentially large set of shaders which **may** be invoked in various call chain combinations to perform ray tracing. To store parameters for a given shader execution, an implementation **may** use a stack of data in memory. This stack **must** be sized to the sum of the stack sizes of all shaders in any call chain executed by the application.

If the stack size is not set explicitly, the stack size for a pipeline is:

: rayGenStackMax + min(1, `maxPipelineRayRecursionDepth`) × max(closestHitStackMax, missStackMax, intersectionStackMax + anyHitStackMax) + max(0, `maxPipelineRayRecursionDepth`-1) × max(closestHitStackMax, missStackMax) + 2 × callableStackMax

where rayGenStackMax, closestHitStackMax, missStackMax, anyHitStackMax, intersectionStackMax, and callableStackMax are the maximum stack values queried by the respective shader stages for any shaders in any shader groups defined by the pipeline.

This stack size is potentially significant, so an application **may** want to provide a more accurate stack size after pipeline compilation. The value that the application provides is the maximum value of the sum of all shaders in a call chain across all possible call chains, taking into account any application specific knowledge about the properties of the call chains.

+-----------------------------------+------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+
|                                   | For example, if an application has two types of closest hit and miss shaders that it can use but the first level of rays will only use the first kind (possibly reflection) and the second level will only use the second kind (occlusion or shadow ray, for example) then the application can compute the stack size by something similar to: |
|                                   |                                                                                                                                                                                                                                                                                                                                                |
|                                   | : `rayGenStack` + max(`closestHit1Stack`, `miss1Stack`) + max(`closestHit2Stack`, `miss2Stack`)                                                                                                                                                                                                                                                |
|                                   |                                                                                                                                                                                                                                                                                                                                                |
|                                   | This is guaranteed to be no larger than the default stack size computation which assumes that both call levels may be the larger of the two.                                                                                                                                                                                                   |
+-----------------------------------+------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+

## Ray Tracing Capture Replay

In a similar way to [bufferDeviceAddressCaptureReplay](features.md#features-bufferDeviceAddressCaptureReplay), the [`rayTracingPipelineShaderGroupHandleCaptureReplay`](features.md#features-rayTracingPipelineShaderGroupHandleCaptureReplay) feature allows the querying of opaque data which **can** be used in a future replay.

During the capture phase, capture/replay tools are expected to query opaque data for shader group handle replay using [vkGetRayTracingCaptureReplayShaderGroupHandlesKHR](pipelines.md#vkGetRayTracingCaptureReplayShaderGroupHandlesKHR).

Providing the opaque data during replay, using [VkRayTracingShaderGroupCreateInfoKHR](pipelines.md#VkRayTracingShaderGroupCreateInfoKHR)::`pShaderGroupCaptureReplayHandle` at pipeline creation time, causes the implementation to generate identical shader group handles to those in the capture phase, allowing capture/replay tools to reuse previously recorded shader binding table buffer contents or to obtain the same handles by calling [vkGetRayTracingCaptureReplayShaderGroupHandlesKHR](pipelines.md#vkGetRayTracingCaptureReplayShaderGroupHandlesKHR) again.

## Ray Tracing Validation

Ray tracing validation **can** help root cause application issues and improve performance. Unlike existing validation layers, ray tracing validation performs checks at an implementation level, which helps identify potential problems that **may** not be caught by the layer.

By enabling the [ray tracing validation](features.md#features-rayTracingValidation) feature, warnings and errors **can** be delivered straight from a ray tracing implementation to the application through a [messenger callback](debugging.md#debugging-debug-messengers) registered with the implementation, where they **can** be processed through existing application-side debugging or logging systems.
