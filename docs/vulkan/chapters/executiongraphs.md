# Execution Graphs

*Execution graphs* provide a way for applications to dispatch multiple operations dynamically from a single initial command on the host. To achieve this, a new execution graph pipeline is provided, that links together multiple shaders or pipelines which each describe one or more operations that can be dispatched within the execution graph. Each linked pipeline or shader describes an *execution node* within the graph, which **can** be dispatched dynamically from another shader within the same graph. This allows applications to describe much richer execution topologies at a finer granularity than would typically be possible with API commands alone.

## Pipeline Creation {#_pipeline_creation}

To create execution graph pipelines, call:

    // Provided by VK_AMDX_shader_enqueue
    VkResult vkCreateExecutionGraphPipelinesAMDX(
        VkDevice                                    device,
        VkPipelineCache                             pipelineCache,
        uint32_t                                    createInfoCount,
        const VkExecutionGraphPipelineCreateInfoAMDX* pCreateInfos,
        const VkAllocationCallbacks*                pAllocator,
        VkPipeline*                                 pPipelines);

- `device` is the logical device that creates the execution graph pipelines.

- `pipelineCache` is either [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), indicating that pipeline caching is disabled; or the handle of a valid [pipeline cache](pipelines.md#pipelines-cache) object, in which case use of that cache is enabled for the duration of the command. The implementation **must** not access this object outside of the duration of this command.

- `createInfoCount` is the length of the `pCreateInfos` and `pPipelines` arrays.

- `pCreateInfos` is a pointer to an array of [VkExecutionGraphPipelineCreateInfoAMDX](#VkExecutionGraphPipelineCreateInfoAMDX) structures.

- `pAllocator` controls host memory allocation as described in the [Memory Allocation](memory.md#memory-allocation) chapter.

- `pPipelines` is a pointer to an array of [VkPipeline](pipelines.md#VkPipeline) handles in which the resulting execution graph pipeline objects are returned.

Pipelines are created and returned as described for [Multiple Pipeline Creation](pipelines.md#pipelines-multiple).

### Valid Usage

- VUID-vkCreateExecutionGraphPipelinesAMDX-shaderEnqueue-09124\
  The [`shaderEnqueue`](features.md#features-shaderEnqueue) feature **must** be enabled

- VUID-vkCreateExecutionGraphPipelinesAMDX-flags-09125\
  If the `flags` member of any element of `pCreateInfos` contains the [VK_PIPELINE_CREATE_DERIVATIVE_BIT](pipelines.md#VkPipelineCreateFlagBits) flag, and the `basePipelineIndex` member of that same element is not `-1`, `basePipelineIndex` **must** be less than the index into `pCreateInfos` that corresponds to that element

- VUID-vkCreateExecutionGraphPipelinesAMDX-flags-09126\
  If the `flags` member of any element of `pCreateInfos` contains the [VK_PIPELINE_CREATE_DERIVATIVE_BIT](pipelines.md#VkPipelineCreateFlagBits) flag, the base pipeline **must** have been created with the [VK_PIPELINE_CREATE_ALLOW_DERIVATIVES_BIT](pipelines.md#VkPipelineCreateFlagBits) flag set

- VUID-vkCreateExecutionGraphPipelinesAMDX-pipelineCache-09127\
  If `pipelineCache` was created with [VK_PIPELINE_CACHE_CREATE_EXTERNALLY_SYNCHRONIZED_BIT](pipelines.md#VkPipelineCacheCreateFlagBits), host access to `pipelineCache` **must** be [externally synchronized](fundamentals.md#fundamentals-threadingbehavior)

<!-- -->

- VUID-vkCreateExecutionGraphPipelinesAMDX-pNext-09616\
  If [VkPipelineBinaryInfoKHR](pipelines.md#VkPipelineBinaryInfoKHR)::`binaryCount` is not `0` for any element of `pCreateInfos`, `pipelineCache` **must** be [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE)

- VUID-vkCreateExecutionGraphPipelinesAMDX-pNext-09617\
  If a [VkPipelineCreateFlags2CreateInfoKHR](pipelines.md#VkPipelineCreateFlags2CreateInfoKHR) structure with the [VK_PIPELINE_CREATE_2_CAPTURE_DATA_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR) flag set is included in the `pNext` chain of any element of `pCreateInfos`, `pipelineCache` **must** be [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE)

- VUID-vkCreateExecutionGraphPipelinesAMDX-binaryCount-09620\
  If [VkPipelineBinaryInfoKHR](pipelines.md#VkPipelineBinaryInfoKHR)::`binaryCount` is not `0` for any element of `pCreateInfos`, [VK_PIPELINE_CREATION_FEEDBACK_APPLICATION_PIPELINE_CACHE_HIT_BIT](pipelines.md#VkPipelineCreationFeedbackFlagBitsEXT) **must** not be set in the `flags` of that element

- VUID-vkCreateExecutionGraphPipelinesAMDX-binaryCount-09621\
  If [VkPipelineBinaryInfoKHR](pipelines.md#VkPipelineBinaryInfoKHR)::`binaryCount` is not `0` for any element of `pCreateInfos`, [VK_PIPELINE_CREATION_FEEDBACK_BASE_PIPELINE_ACCELERATION_BIT](pipelines.md#VkPipelineCreationFeedbackFlagBitsEXT) **must** not be set in the `flags` of that element

- VUID-vkCreateExecutionGraphPipelinesAMDX-binaryCount-09622\
  If [VkPipelineBinaryInfoKHR](pipelines.md#VkPipelineBinaryInfoKHR)::`binaryCount` is not `0` for any element of `pCreateInfos`, [VK_PIPELINE_CREATE_FAIL_ON_PIPELINE_COMPILE_REQUIRED_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits) **must** not be set in the `flags` of that element

- VUID-vkCreateExecutionGraphPipelinesAMDX-pCreateInfos-11414\
  If any element of `pCreateInfos` sets [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) and includes embedded sampler mappings, there **must** be less than ([`maxSamplerAllocationCount`](limits.md#limits-maxSamplerAllocationCount) - ( [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded) / [`samplerDescriptorSize`](limits.md#limits-samplerDescriptorSize))) [VkSampler](samplers.md#VkSampler) objects currently created on the device

- VUID-vkCreateExecutionGraphPipelinesAMDX-pCreateInfos-11429\
  If any element of `pCreateInfos` sets [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) and includes embedded sampler mappings, this command **must** not cause the total number of unique embedded samplers in pipelines and shaders on this device to exceed [`maxDescriptorHeapEmbeddedSamplers`](limits.md#limits-maxDescriptorHeapEmbeddedSamplers)

### Valid Usage (Implicit)

- VUID-vkCreateExecutionGraphPipelinesAMDX-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkCreateExecutionGraphPipelinesAMDX-pipelineCache-parameter\
  If `pipelineCache` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), `pipelineCache` **must** be a valid [VkPipelineCache](pipelines.md#VkPipelineCache) handle

- VUID-vkCreateExecutionGraphPipelinesAMDX-pCreateInfos-parameter\
  `pCreateInfos` **must** be a valid pointer to an array of `createInfoCount` valid [VkExecutionGraphPipelineCreateInfoAMDX](#VkExecutionGraphPipelineCreateInfoAMDX) structures

- VUID-vkCreateExecutionGraphPipelinesAMDX-pAllocator-parameter\
  If `pAllocator` is not `NULL`, `pAllocator` **must** be a valid pointer to a valid [VkAllocationCallbacks](memory.md#VkAllocationCallbacks) structure

- VUID-vkCreateExecutionGraphPipelinesAMDX-pPipelines-parameter\
  `pPipelines` **must** be a valid pointer to an array of `createInfoCount` [VkPipeline](pipelines.md#VkPipeline) handles

- VUID-vkCreateExecutionGraphPipelinesAMDX-createInfoCount-arraylength\
  `createInfoCount` **must** be greater than `0`

- VUID-vkCreateExecutionGraphPipelinesAMDX-pipelineCache-parent\
  If `pipelineCache` is a valid handle, it **must** have been created, allocated, or retrieved from `device`

### Return Codes

[Success](fundamentals.md#fundamentals-successcodes)

: - [VK_PIPELINE_COMPILE_REQUIRED_EXT](fundamentals.md#VkResult)

  - [VK_SUCCESS](fundamentals.md#VkResult)

[Failure](fundamentals.md#fundamentals-errorcodes)

: - [VK_ERROR_OUT_OF_DEVICE_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_OUT_OF_HOST_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_UNKNOWN](fundamentals.md#VkResult)

  - [VK_ERROR_VALIDATION_FAILED](fundamentals.md#VkResult)

The `VkExecutionGraphPipelineCreateInfoAMDX` structure is defined as:

    // Provided by VK_AMDX_shader_enqueue
    typedef struct VkExecutionGraphPipelineCreateInfoAMDX {
        VkStructureType                           sType;
        const void*                               pNext;
        VkPipelineCreateFlags                     flags;
        uint32_t                                  stageCount;
        const VkPipelineShaderStageCreateInfo*    pStages;
        const VkPipelineLibraryCreateInfoKHR*     pLibraryInfo;
        VkPipelineLayout                          layout;
        VkPipeline                                basePipelineHandle;
        int32_t                                   basePipelineIndex;
    } VkExecutionGraphPipelineCreateInfoAMDX;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `flags` is a bitmask of [VkPipelineCreateFlagBits](pipelines.md#VkPipelineCreateFlagBits) specifying how the pipeline will be generated.

- `stageCount` is the number of entries in the `pStages` array.

- `pStages` is a pointer to an array of `stageCount` [VkPipelineShaderStageCreateInfo](pipelines.md#VkPipelineShaderStageCreateInfo) structures describing the set of the shader stages to be included in the execution graph pipeline.

- `pLibraryInfo` is a pointer to a [VkPipelineLibraryCreateInfoKHR](pipelines.md#VkPipelineLibraryCreateInfoKHR) structure defining pipeline libraries to include.

- `layout` is the description of binding locations used by both the pipeline and descriptor sets used with the pipeline. The implementation **must** not access this object outside of the duration of the command this structure is passed to.

- `basePipelineHandle` is a pipeline to derive from.

- `basePipelineIndex` is an index into the `pCreateInfos` parameter to use as a pipeline to derive from.

The parameters `basePipelineHandle` and `basePipelineIndex` are described in more detail in [Pipeline Derivatives](pipelines.md#pipelines-pipeline-derivatives).

Each shader stage provided when creating an execution graph pipeline (including those in libraries) is associated with a name and an index, determined by the inclusion or omission of a [VkPipelineShaderStageNodeCreateInfoAMDX](#VkPipelineShaderStageNodeCreateInfoAMDX) structure in its `pNext` chain. For any graphics pipeline libraries, only the name and index of the vertex or mesh shader stage is linked directly to the graph as a node - other shader stages in the pipeline will be executed after those shader stages as normal. Task shaders cannot be included in a graphics pipeline used for a draw node.

In addition to the shader name and index, an internal "node index" is also generated for each node, which can be queried with [vkGetExecutionGraphPipelineNodeIndexAMDX](#vkGetExecutionGraphPipelineNodeIndexAMDX), and is used exclusively for initial dispatch of an execution graph.

### Valid Usage

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-None-09497\
  If the `pNext` chain does not include a [VkPipelineCreateFlags2CreateInfo](pipelines.md#VkPipelineCreateFlags2CreateInfo) structure, `flags` **must** be a valid combination of [VkPipelineCreateFlagBits](pipelines.md#VkPipelineCreateFlagBits) values

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-07984\
  If `flags` contains the [VK_PIPELINE_CREATE_DERIVATIVE_BIT](pipelines.md#VkPipelineCreateFlagBits) flag, and `basePipelineIndex` is -1, `basePipelineHandle` **must** be a valid execution graph `VkPipeline` handle

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-07985\
  If `flags` contains the [VK_PIPELINE_CREATE_DERIVATIVE_BIT](pipelines.md#VkPipelineCreateFlagBits) flag, and `basePipelineHandle` is [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), `basePipelineIndex` **must** be a valid index into the calling command's `pCreateInfos` parameter

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-07986\
  If `flags` contains the [VK_PIPELINE_CREATE_DERIVATIVE_BIT](pipelines.md#VkPipelineCreateFlagBits) flag, `basePipelineIndex` **must** be -1 or `basePipelineHandle` **must** be [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-layout-07987\
  If a push constant block is declared in a shader and `layout` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), a push constant range in `layout` **must** match the shader stage

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-layout-10069\
  If a push constant block is declared in a shader and `layout` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), the block must be contained inside the push constant range in `layout` that matches the stage

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-layout-07988\
  If a [resource variable](interfaces.md#interfaces-resources) is declared in a shader and `layout` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), the corresponding descriptor set in `layout` **must** match the shader stage

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-layout-07990\
  If a [resource variable](interfaces.md#interfaces-resources) is declared in a shader, `layout` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), and the descriptor type is not [VK_DESCRIPTOR_TYPE_MUTABLE_EXT](descriptors.md#VkDescriptorType), the corresponding descriptor set in `layout` **must** match the descriptor type

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-layout-07991\
  If a [resource variable](interfaces.md#interfaces-resources) is declared in a shader as an array and `layout` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), the corresponding descriptor binding used to create `layout` **must** have a `descriptorCount` that is greater than or equal to the length of the array

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-None-10391\
  If a [resource variable](interfaces.md#interfaces-resources) is declared in a shader as an array of descriptors, then the descriptor type of that variable **must** not be [VK_DESCRIPTOR_TYPE_INLINE_UNIFORM_BLOCK](descriptors.md#VkDescriptorType)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-11798\
  If the [shader64BitIndexing](features.md#features-shader64BitIndexing) feature is not enabled, `flags` **must** not contain [VK_PIPELINE_CREATE_2_64_BIT_INDEXING_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pipelineCreationCacheControl-02878\
  If the [`pipelineCreationCacheControl`](features.md#features-pipelineCreationCacheControl) feature is not enabled, `flags` **must** not include [VK_PIPELINE_CREATE_FAIL_ON_PIPELINE_COMPILE_REQUIRED_BIT](pipelines.md#VkPipelineCreateFlagBits) nor [VK_PIPELINE_CREATE_EARLY_RETURN_ON_FAILURE_BIT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pipelineProtectedAccess-07368\
  If the [`pipelineProtectedAccess`](features.md#features-pipelineProtectedAccess) feature is not enabled, `flags` **must** not include [VK_PIPELINE_CREATE_NO_PROTECTED_ACCESS_BIT](pipelines.md#VkPipelineCreateFlagBits) nor [VK_PIPELINE_CREATE_PROTECTED_ACCESS_ONLY_BIT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-07369\
  `flags` **must** not include both [VK_PIPELINE_CREATE_NO_PROTECTED_ACCESS_BIT](pipelines.md#VkPipelineCreateFlagBits) and [VK_PIPELINE_CREATE_PROTECTED_ACCESS_ONLY_BIT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-11311\
  If [VkPipelineCreateFlags2CreateInfoKHR](pipelines.md#VkPipelineCreateFlags2CreateInfoKHR)::`flags` includes [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR), `layout` **must** be [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-11312\
  If [VkPipelineCreateFlags2CreateInfoKHR](pipelines.md#VkPipelineCreateFlags2CreateInfoKHR)::`flags` includes [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR), all shader variables in the [shader resource interface](interfaces.md#interfaces-resources) with a `DescriptorSet` and `Binding` decoration **must** have a mapping declared in [VkShaderDescriptorSetAndBindingMappingInfoEXT](descriptorheaps.md#VkShaderDescriptorSetAndBindingMappingInfoEXT)::`pMappings`

<!-- -->

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-03365\
  `flags` **must** not include [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_ANY_HIT_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-03366\
  `flags` **must** not include [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_CLOSEST_HIT_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-03367\
  `flags` **must** not include [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_MISS_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-03368\
  `flags` **must** not include [VK_PIPELINE_CREATE_RAY_TRACING_NO_NULL_INTERSECTION_SHADERS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-03369\
  `flags` **must** not include [VK_PIPELINE_CREATE_RAY_TRACING_SKIP_TRIANGLES_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-03370\
  `flags` **must** not include [VK_PIPELINE_CREATE_RAY_TRACING_SKIP_AABBS_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-03576\
  `flags` **must** not include [VK_PIPELINE_CREATE_RAY_TRACING_SHADER_GROUP_HANDLE_CAPTURE_REPLAY_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-04945\
  `flags` **must** not include [VK_PIPELINE_CREATE_RAY_TRACING_ALLOW_MOTION_BIT_NV](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-09007\
  If the [`VkPhysicalDeviceDeviceGeneratedCommandsComputeFeaturesNV`::`deviceGeneratedComputePipelines`](features.md#features-deviceGeneratedComputePipelines) feature is not enabled, `flags` **must** not include [VK_PIPELINE_CREATE_INDIRECT_BINDABLE_BIT_NV](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-09008\
  If `flags` includes [VK_PIPELINE_CREATE_INDIRECT_BINDABLE_BIT_NV](pipelines.md#VkPipelineCreateFlagBits), then the `pNext` chain **must** include a pointer to a valid instance of [VkComputePipelineIndirectBufferInfoNV](pipelines.md#VkComputePipelineIndirectBufferInfoNV) specifying the address where the pipeline's metadata will be saved

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-11007\
  If `flags` includes [VK_PIPELINE_CREATE_2_INDIRECT_BINDABLE_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR), then the [`VkPhysicalDeviceDeviceGeneratedCommandsFeaturesEXT`::`deviceGeneratedCommands`](features.md#features-deviceGeneratedCommands) feature **must** be enabled

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-stage-09128\
  The `stage` member of any element of `pStages` **must** be [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pStages-09129\
  The shader code for the entry point identified by each element of `pStages` and the rest of the state identified by this structure **must** adhere to the pipeline linking rules described in the [Shader Interfaces](interfaces.md#interfaces) chapter

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-layout-09130\
  If `layout` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), it **must** be [consistent](descriptorsets.md#descriptors-pipelinelayout-consistency) with the layout of the shaders specified in `pStages`

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pLibraryInfo-09131\
  If `pLibraryInfo` is not `NULL` and `layout` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), each element of `pLibraryInfo->pLibraries` **must** have been created with a `layout` that is compatible with the `layout` in this pipeline

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-layout-09132\
  If `layout` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), the number of resources in `layout` accessible to each shader stage that is used by the pipeline **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxPerStageResources`

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pLibraryInfo-09133\
  If `pLibraryInfo` is not `NULL`, each element of `pLibraryInfo->pLibraries` **must** be either a compute pipeline, an execution graph pipeline, or a graphics pipeline

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pLibraryInfo-10181\
  If `pLibraryInfo` is not `NULL`, each element of `pLibraryInfo->pLibraries` that is a compute pipeline or a graphics pipeline **must** have been created with [VK_PIPELINE_CREATE_2_EXECUTION_GRAPH_BIT_AMDX](pipelines.md#VkPipelineCreateFlagBits2KHR) set

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-shaderMeshEnqueue-10182\
  If the [`shaderMeshEnqueue`](features.md#features-shaderMeshEnqueue) feature is not enabled, and `pLibraryInfo->pLibraries` is not `NULL`, `pLibraryInfo->pLibraries` **must** not contain any graphics pipelines

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pLibraryInfo-10183\
  Any element of `pLibraryInfo->pLibraries` identifying a graphics pipeline **must** have been created with [all possible state subsets](pipelines.md#pipelines-graphics-subsets-complete)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-None-09134\
  There **must** be no two nodes in the pipeline that share both the same shader name and index, as specified by [VkPipelineShaderStageNodeCreateInfoAMDX](#VkPipelineShaderStageNodeCreateInfoAMDX)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-None-09135\
  There **must** be no two nodes in the pipeline that share the same shader name and have input payload declarations with different sizes

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-None-09136\
  There **must** be no two nodes in the pipeline that share the same name but have different execution models

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-CoalescedInputCountAMDX-09137\
  There **must** be no two nodes in the pipeline that share the same name where one includes `CoalescedInputCountAMDX` and the other does not

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-StaticNumWorkgroupsAMDX-09138\
  There **must** be no two nodes in the pipeline that share the same name where one includes `StaticNumWorkgroupsAMDX` and the other does not

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-PayloadNodeNameAMDX-09139\
  If an output payload declared in any shader in the pipeline has a `PayloadNodeNameAMDX` decoration with a `Node` `Name` that matches the shader name of any other node in the graph, the size of the output payload **must** match the size of the input payload in the matching node

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-10184\
  If `flags` does not include [VK_PIPELINE_CREATE_LIBRARY_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits), and an output payload declared in any shader in the pipeline does not have a `PayloadNodeSparseArrayAMDX` decoration, there **must** be a node in the graph corresponding to every index from 0 to its `PayloadNodeArraySizeAMDX` decoration

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-12334\
  `flags` **must** not include [VK_PIPELINE_CREATE_NO_PROTECTED_ACCESS_BIT](pipelines.md#VkPipelineCreateFlagBits) nor [VK_PIPELINE_CREATE_PROTECTED_ACCESS_ONLY_BIT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-11271\
  If [VkPipelineCreateFlags2CreateInfoKHR](pipelines.md#VkPipelineCreateFlags2CreateInfoKHR)::`flags` includes [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR), all libraries linked to this pipeline **must** also have that flag set

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-flags-11272\
  If [VkPipelineCreateFlags2CreateInfoKHR](pipelines.md#VkPipelineCreateFlags2CreateInfoKHR)::`flags` does not include [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR), all libraries linked to this pipeline **must** also not have that flag set

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-None-11363\
  If [VkPipelineCreateFlags2CreateInfoKHR](pipelines.md#VkPipelineCreateFlags2CreateInfoKHR)::`flags` does not include [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR), `layout` **must** not be [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE)

### Valid Usage (Implicit)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_EXECUTION_GRAPH_PIPELINE_CREATE_INFO_AMDX](fundamentals.md#VkStructureType)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pNext-pNext\
  Each `pNext` member of any structure (including this one) in the `pNext` chain **must** be either `NULL` or a pointer to a valid instance of [VkPipelineCompilerControlCreateInfoAMD](pipelines.md#VkPipelineCompilerControlCreateInfoAMD) or [VkPipelineCreationFeedbackCreateInfo](pipelines.md#VkPipelineCreationFeedbackCreateInfo)

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-sType-unique\
  The `sType` value of each structure in the `pNext` chain **must** be unique

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pStages-parameter\
  If `stageCount` is not `0`, and `pStages` is not `NULL`, `pStages` **must** be a valid pointer to an array of `stageCount` valid [VkPipelineShaderStageCreateInfo](pipelines.md#VkPipelineShaderStageCreateInfo) structures

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-pLibraryInfo-parameter\
  If `pLibraryInfo` is not `NULL`, `pLibraryInfo` **must** be a valid pointer to a valid [VkPipelineLibraryCreateInfoKHR](pipelines.md#VkPipelineLibraryCreateInfoKHR) structure

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-layout-parameter\
  If `layout` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), `layout` **must** be a valid [VkPipelineLayout](descriptorsets.md#VkPipelineLayout) handle

- VUID-VkExecutionGraphPipelineCreateInfoAMDX-commonparent\
  Both of `basePipelineHandle`, and `layout` that are valid handles of non-ignored parameters **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Structure Chaining

[Extends the structure](fundamentals.md#fundamentals-validusage-pNext)

: - [VkPipelineCreateInfoKHR](pipelines.md#VkPipelineCreateInfoKHR)

[VK_SHADER_INDEX_UNUSED_AMDX](#VK_SHADER_INDEX_UNUSED_AMDX) is a special shader index used to indicate that the created node does not override the index. In this case, the shader index is determined through other means. It is defined as:

    #define VK_SHADER_INDEX_UNUSED_AMDX       (~0U)

The `VkPipelineShaderStageNodeCreateInfoAMDX` structure is defined as:

    // Provided by VK_AMDX_shader_enqueue
    typedef struct VkPipelineShaderStageNodeCreateInfoAMDX {
          VkStructureType    sType;
        const void*          pNext;
        const char*          pName;
        uint32_t             index;
    } VkPipelineShaderStageNodeCreateInfoAMDX;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `pName` is the shader name to use when creating a node in an execution graph. If `pName` is `NULL`, the name of the entry point specified in SPIR-V is used as the shader name.

- `index` is the shader index to use when creating a node in an execution graph. If `index` is [VK_SHADER_INDEX_UNUSED_AMDX](#VK_SHADER_INDEX_UNUSED_AMDX) then the original index is used, either as specified by the `ShaderIndexAMDX` execution mode, or `0` if that too is not specified.

When included in the `pNext` chain of a [VkPipelineShaderStageCreateInfo](pipelines.md#VkPipelineShaderStageCreateInfo) structure, this structure specifies the shader name and shader index of a node when creating an execution graph pipeline. If this structure is omitted, the shader name is set to the name of the entry point in SPIR-V and the shader index is set to `0`.

When dispatching a node from another shader, the name is fixed at pipeline creation, but the index **can** be set dynamically. By associating multiple shaders with the same name but different indexes, applications can dynamically select different nodes to execute. Applications **must** ensure each node has a unique name and index.

  -- -----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Shaders with the same name **must** be of the same type - e.g. a compute and graphics shader, or even two compute shaders where one is coalescing and the other is not, cannot share the same name.
  -- -----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

### Valid Usage (Implicit)

- VUID-VkPipelineShaderStageNodeCreateInfoAMDX-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_NODE_CREATE_INFO_AMDX](fundamentals.md#VkStructureType)

- VUID-VkPipelineShaderStageNodeCreateInfoAMDX-pName-parameter\
  If `pName` is not `NULL`, `pName` **must** be a null-terminated UTF-8 string

### Structure Chaining

[Extends the structure](fundamentals.md#fundamentals-validusage-pNext)

: - [VkPipelineShaderStageCreateInfo](pipelines.md#VkPipelineShaderStageCreateInfo)

To query the internal node index for a particular node in an execution graph, call:

    // Provided by VK_AMDX_shader_enqueue
    VkResult vkGetExecutionGraphPipelineNodeIndexAMDX(
        VkDevice                                    device,
        VkPipeline                                  executionGraph,
        const VkPipelineShaderStageNodeCreateInfoAMDX* pNodeInfo,
        uint32_t*                                   pNodeIndex);

- `device` is the logical device that `executionGraph` was created on.

- `executionGraph` is the execution graph pipeline to query the internal node index for.

- `pNodeInfo` is a pointer to a [VkPipelineShaderStageNodeCreateInfoAMDX](#VkPipelineShaderStageNodeCreateInfoAMDX) structure identifying the name and index of the node to query.

- `pNodeIndex` is the returned internal node index of the identified node.

Once this function returns, the contents of `pNodeIndex` contain the internal node index of the identified node.

### Valid Usage

- VUID-vkGetExecutionGraphPipelineNodeIndexAMDX-pNodeInfo-09140\
  `pNodeInfo->pName` **must** not be `NULL`

- VUID-vkGetExecutionGraphPipelineNodeIndexAMDX-pNodeInfo-09141\
  `pNodeInfo->index` **must** not be [VK_SHADER_INDEX_UNUSED_AMDX](#VK_SHADER_INDEX_UNUSED_AMDX)

- VUID-vkGetExecutionGraphPipelineNodeIndexAMDX-executionGraph-09142\
  There **must** be a node in `executionGraph` with a shader name and index equal to `pNodeInfo->pName` and `pNodeInfo->index`

### Valid Usage (Implicit)

- VUID-vkGetExecutionGraphPipelineNodeIndexAMDX-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkGetExecutionGraphPipelineNodeIndexAMDX-executionGraph-parameter\
  `executionGraph` **must** be a valid [VkPipeline](pipelines.md#VkPipeline) handle

- VUID-vkGetExecutionGraphPipelineNodeIndexAMDX-pNodeInfo-parameter\
  `pNodeInfo` **must** be a valid pointer to a valid [VkPipelineShaderStageNodeCreateInfoAMDX](#VkPipelineShaderStageNodeCreateInfoAMDX) structure

- VUID-vkGetExecutionGraphPipelineNodeIndexAMDX-pNodeIndex-parameter\
  `pNodeIndex` **must** be a valid pointer to a `uint32_t` value

- VUID-vkGetExecutionGraphPipelineNodeIndexAMDX-executionGraph-parent\
  `executionGraph` **must** have been created, allocated, or retrieved from `device`

### Return Codes

[Success](fundamentals.md#fundamentals-successcodes)

: - [VK_SUCCESS](fundamentals.md#VkResult)

[Failure](fundamentals.md#fundamentals-errorcodes)

: - [VK_ERROR_OUT_OF_HOST_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_UNKNOWN](fundamentals.md#VkResult)

  - [VK_ERROR_VALIDATION_FAILED](fundamentals.md#VkResult)

## Initializing Scratch Memory {#_initializing_scratch_memory}

Implementations **may** need scratch memory to manage dispatch queues or similar when executing a pipeline graph, and this is explicitly managed by the application.

To query the scratch space required to dispatch an execution graph, call:

    // Provided by VK_AMDX_shader_enqueue
    VkResult vkGetExecutionGraphPipelineScratchSizeAMDX(
        VkDevice                                    device,
        VkPipeline                                  executionGraph,
        VkExecutionGraphPipelineScratchSizeAMDX*    pSizeInfo);

- `device` is the logical device that `executionGraph` was created on.

- `executionGraph` is the execution graph pipeline to query the scratch space for.

- `pSizeInfo` is a pointer to a [VkExecutionGraphPipelineScratchSizeAMDX](#VkExecutionGraphPipelineScratchSizeAMDX) structure that will contain the required scratch size.

After this function returns, information about the scratch space required will be returned in `pSizeInfo`.

### Valid Usage (Implicit)

- VUID-vkGetExecutionGraphPipelineScratchSizeAMDX-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkGetExecutionGraphPipelineScratchSizeAMDX-executionGraph-parameter\
  `executionGraph` **must** be a valid [VkPipeline](pipelines.md#VkPipeline) handle

- VUID-vkGetExecutionGraphPipelineScratchSizeAMDX-pSizeInfo-parameter\
  `pSizeInfo` **must** be a valid pointer to a [VkExecutionGraphPipelineScratchSizeAMDX](#VkExecutionGraphPipelineScratchSizeAMDX) structure

- VUID-vkGetExecutionGraphPipelineScratchSizeAMDX-executionGraph-parent\
  `executionGraph` **must** have been created, allocated, or retrieved from `device`

### Return Codes

[Success](fundamentals.md#fundamentals-successcodes)

: - [VK_SUCCESS](fundamentals.md#VkResult)

[Failure](fundamentals.md#fundamentals-errorcodes)

: - [VK_ERROR_OUT_OF_HOST_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_UNKNOWN](fundamentals.md#VkResult)

  - [VK_ERROR_VALIDATION_FAILED](fundamentals.md#VkResult)

The `VkExecutionGraphPipelineScratchSizeAMDX` structure is defined as:

    // Provided by VK_AMDX_shader_enqueue
    typedef struct VkExecutionGraphPipelineScratchSizeAMDX {
        VkStructureType    sType;
        void*              pNext;
        VkDeviceSize       minSize;
        VkDeviceSize       maxSize;
        VkDeviceSize       sizeGranularity;
    } VkExecutionGraphPipelineScratchSizeAMDX;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `minSize` indicates the minimum scratch space required for dispatching the queried execution graph.

- `maxSize` indicates the maximum scratch space that can be used for dispatching the queried execution graph.

- `sizeGranularity` indicates the granularity at which the scratch space can be increased from `minSize`.

Applications **can** use any amount of scratch memory greater than `minSize` for dispatching a graph, however only the values equal to `minSize` + an integer multiple of `sizeGranularity` will be used. Greater values **may** result in higher performance, up to `maxSize` which indicates the most memory that an implementation can use effectively.

### Valid Usage (Implicit)

- VUID-VkExecutionGraphPipelineScratchSizeAMDX-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_EXECUTION_GRAPH_PIPELINE_SCRATCH_SIZE_AMDX](fundamentals.md#VkStructureType)

To initialize scratch memory for a particular execution graph, call:

    // Provided by VK_AMDX_shader_enqueue
    void vkCmdInitializeGraphScratchMemoryAMDX(
        VkCommandBuffer                             commandBuffer,
        VkPipeline                                  executionGraph,
        VkDeviceAddress                             scratch,
        VkDeviceSize                                scratchSize);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `executionGraph` is the execution graph pipeline to initialize the scratch memory for.

- `scratch` is the address of scratch memory to be initialized.

- `scratchSize` is a range in bytes of scratch memory to be initialized.

This command **must** be called before using `scratch` to dispatch the bound execution graph pipeline.

Execution of this command **may** modify any memory locations in the range \[`scratch`,`scratch` + `scratchSize`). Accesses to this memory range are performed in the [VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR) pipeline stage with the [VK_ACCESS_2_SHADER_STORAGE_READ_BIT](synchronization.md#VkAccessFlagBits2KHR) and [VK_ACCESS_2_SHADER_STORAGE_WRITE_BIT](synchronization.md#VkAccessFlagBits2KHR) access flags.

If any portion of `scratch` is modified by any command other than [vkCmdDispatchGraphAMDX](#vkCmdDispatchGraphAMDX), [vkCmdDispatchGraphIndirectAMDX](#vkCmdDispatchGraphIndirectAMDX), [vkCmdDispatchGraphIndirectCountAMDX](#vkCmdDispatchGraphIndirectCountAMDX), or [vkCmdInitializeGraphScratchMemoryAMDX](#vkCmdInitializeGraphScratchMemoryAMDX) with the same execution graph, it **must** be reinitialized for the execution graph again before dispatching against it.

### Valid Usage

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-scratch-10185\
  `scratch` **must** be the device address of an allocated memory range at least as large as `scratchSize`

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-scratchSize-10186\
  `scratchSize` **must** be greater than or equal to [VkExecutionGraphPipelineScratchSizeAMDX](#VkExecutionGraphPipelineScratchSizeAMDX)::`minSize` returned by [vkGetExecutionGraphPipelineScratchSizeAMDX](#vkGetExecutionGraphPipelineScratchSizeAMDX) for the bound execution graph pipeline

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-scratch-09144\
  `scratch` **must** be a multiple of 64

### Valid Usage (Implicit)

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-executionGraph-parameter\
  `executionGraph` **must** be a valid [VkPipeline](pipelines.md#VkPipeline) handle

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-scratch-parameter\
  `scratch` **must** be a valid `VkDeviceAddress` value

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-bufferlevel\
  `commandBuffer` **must** be a primary `VkCommandBuffer`

- VUID-vkCmdInitializeGraphScratchMemoryAMDX-commonparent\
  Both of `commandBuffer`, and `executionGraph` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary                                                     | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
|                                                             |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdInitializeGraphScratchMemoryAMDX is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

## Dispatching a Graph {#_dispatching_a_graph}

Initial dispatch of an execution graph is done from the host in the same way as any other command, and **can** be used in a similar way to compute dispatch commands, with indirect variants available.

To record an execution graph dispatch, call:

    // Provided by VK_AMDX_shader_enqueue
    void vkCmdDispatchGraphAMDX(
        VkCommandBuffer                             commandBuffer,
        VkDeviceAddress                             scratch,
        VkDeviceSize                                scratchSize,
        const VkDispatchGraphCountInfoAMDX*         pCountInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `scratch` is the address of scratch memory to be used.

- `scratchSize` is a range in bytes of scratch memory to be used.

- `pCountInfo` is a host pointer to a [VkDispatchGraphCountInfoAMDX](#VkDispatchGraphCountInfoAMDX) structure defining the nodes which will be initially executed.

When this command is executed, the nodes specified in `pCountInfo` are executed. Nodes executed as part of this command are not implicitly synchronized in any way against each other once they are dispatched. There are no rasterization order guarantees between separately dispatched graphics nodes, though individual primitives within a single dispatch do adhere to rasterization order. Draw calls executed before or after the execution graph also execute relative to each graphics node with respect to rasterization order.

For this command, all device/host pointers in substructures are treated as host pointers and read only during host execution of this command. Once this command returns, no reference to the original pointers is retained.

Execution of this command **may** modify any memory locations in the range \[`scratch`,`scratch` + `scratchSize`). Accesses to this memory range are performed in the [VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR) pipeline stage with the [VK_ACCESS_2_SHADER_STORAGE_READ_BIT](synchronization.md#VkAccessFlagBits2KHR) and [VK_ACCESS_2_SHADER_STORAGE_WRITE_BIT](synchronization.md#VkAccessFlagBits2KHR) access flags.

This command [captures command buffer state](#executiongraphs-meshnodes-statecapture) for mesh nodes similarly to draw commands.

### Valid Usage

- VUID-vkCmdDispatchGraphAMDX-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdDispatchGraphAMDX-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdDispatchGraphAMDX-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdDispatchGraphAMDX-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphAMDX-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphAMDX-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphAMDX-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphAMDX-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdDispatchGraphAMDX-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphAMDX-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphAMDX-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphAMDX-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphAMDX-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdDispatchGraphAMDX-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdDispatchGraphAMDX-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdDispatchGraphAMDX-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdDispatchGraphAMDX-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphAMDX-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphAMDX-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphAMDX-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdDispatchGraphAMDX-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchGraphAMDX-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchGraphAMDX-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdDispatchGraphAMDX-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdDispatchGraphAMDX-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdDispatchGraphAMDX-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchGraphAMDX-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdDispatchGraphAMDX-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdDispatchGraphAMDX-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdDispatchGraphAMDX-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdDispatchGraphAMDX-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphAMDX-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphAMDX-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphAMDX-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphAMDX-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdDispatchGraphAMDX-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdDispatchGraphAMDX-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdDispatchGraphAMDX-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdDispatchGraphAMDX-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdDispatchGraphAMDX-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchGraphAMDX-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchGraphAMDX-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchGraphAMDX-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchGraphAMDX-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchGraphAMDX-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchGraphAMDX-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchGraphAMDX-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchGraphAMDX-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchGraphAMDX-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdDispatchGraphAMDX-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchGraphAMDX-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchGraphAMDX-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchGraphAMDX-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdDispatchGraphAMDX-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdDispatchGraphAMDX-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdDispatchGraphAMDX-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdDispatchGraphAMDX-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdDispatchGraphAMDX-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdDispatchGraphAMDX-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdDispatchGraphAMDX-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdDispatchGraphAMDX-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdDispatchGraphAMDX-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdDispatchGraphAMDX-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdDispatchGraphAMDX-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdDispatchGraphAMDX-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdDispatchGraphAMDX-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdDispatchGraphAMDX-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdDispatchGraphAMDX-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdDispatchGraphAMDX-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdDispatchGraphAMDX-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdDispatchGraphAMDX-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdDispatchGraphAMDX-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdDispatchGraphAMDX-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchGraphAMDX-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchGraphAMDX-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdDispatchGraphAMDX-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchGraphAMDX-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchGraphAMDX-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdDispatchGraphAMDX-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdDispatchGraphAMDX-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchGraphAMDX-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchGraphAMDX-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchGraphAMDX-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdDispatchGraphAMDX-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdDispatchGraphAMDX-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdDispatchGraphAMDX-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphAMDX-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphAMDX-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdDispatchGraphAMDX-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphAMDX-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdDispatchGraphAMDX-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdDispatchGraphAMDX-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdDispatchGraphAMDX-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchGraphAMDX-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchGraphAMDX-commandBuffer-09181\
  `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdDispatchGraphAMDX-commandBuffer-09182\
  `commandBuffer` **must** be a primary command buffer

- VUID-vkCmdDispatchGraphAMDX-scratch-10192\
  `scratch` **must** be the device address of an allocated memory range at least as large as `scratchSize`

- VUID-vkCmdDispatchGraphAMDX-scratchSize-10193\
  `scratchSize` **must** be greater than or equal to [VkExecutionGraphPipelineScratchSizeAMDX](#VkExecutionGraphPipelineScratchSizeAMDX)::`minSize` returned by [vkGetExecutionGraphPipelineScratchSizeAMDX](#vkGetExecutionGraphPipelineScratchSizeAMDX) for the bound execution graph pipeline

- VUID-vkCmdDispatchGraphAMDX-scratch-09184\
  `scratch` **must** be a device address within a [VkBuffer](resources.md#VkBuffer) created with the [VK_BUFFER_USAGE_EXECUTION_GRAPH_SCRATCH_BIT_AMDX](resources.md#VkBufferUsageFlagBits) or [VK_BUFFER_USAGE_2_EXECUTION_GRAPH_SCRATCH_BIT_AMDX](resources.md#VkBufferUsageFlagBits2KHR) usage flags set

- VUID-vkCmdDispatchGraphAMDX-scratch-10194\
  The device memory range \[`scratch`,`scratch`\
  `scratchSize`\] **must** have been initialized with [vkCmdInitializeGraphScratchMemoryAMDX](#vkCmdInitializeGraphScratchMemoryAMDX) using the bound execution graph pipeline, and not modified after that by anything other than another execution graph dispatch command

- VUID-vkCmdDispatchGraphAMDX-maxComputeWorkGroupCount-09186\
  Execution of this command **must** not cause a node to be dispatched with a larger number of workgroups than that specified by either a `MaxNumWorkgroupsAMDX` decoration in the dispatched node or [`maxComputeWorkGroupCount`](limits.md#limits-maxComputeWorkGroupCount)

- VUID-vkCmdDispatchGraphAMDX-maxExecutionGraphShaderPayloadCount-09187\
  Execution of this command **must** not cause any shader to initialize more than [`maxExecutionGraphShaderPayloadCount`](limits.md#limits-maxExecutionGraphShaderPayloadCount) output payloads

- VUID-vkCmdDispatchGraphAMDX-NodeMaxPayloadsAMDX-09188\
  Execution of this command **must** not cause any shader that declares `NodeMaxPayloadsAMDX` to initialize more output payloads than specified by the max number of payloads for that decoration. This requirement applies to each `NodeMaxPayloadsAMDX` decoration separately

- VUID-vkCmdDispatchGraphAMDX-None-10195\
  If the bound execution graph pipeline includes draw nodes, this command **must** be called within a render pass instance that is compatible with the graphics pipeline used to create each of those nodes

- VUID-vkCmdDispatchGraphAMDX-pCountInfo-09145\
  `pCountInfo->infos` **must** be a host pointer to a memory allocation at least as large as the product of `count` and `stride`

- VUID-vkCmdDispatchGraphAMDX-infos-09146\
  Host memory locations at indexes in the range \[`infos`, `infos` + (`count`\*`stride`)), at a granularity of `stride` **must** contain valid [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structures in the first 24 bytes

- VUID-vkCmdDispatchGraphAMDX-pCountInfo-09147\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `pCountInfo->infos`, `payloads` **must** be a host pointer to a memory allocation at least as large as the product of `payloadCount` and `payloadStride`

- VUID-vkCmdDispatchGraphAMDX-pCountInfo-09148\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `pCountInfo->infos`, `nodeIndex` **must** be a valid node index in the bound execution graph pipeline, as returned by [vkGetExecutionGraphPipelineNodeIndexAMDX](#vkGetExecutionGraphPipelineNodeIndexAMDX)

- VUID-vkCmdDispatchGraphAMDX-pCountInfo-09149\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `pCountInfo->infos`, host memory locations at indexes in the range \[`payloads`, `payloads` + (`payloadCount` \* `payloadStride`)), at a granularity of `payloadStride` **must** contain a payload matching the size of the input payload expected by the node in `nodeIndex` in the first bytes

### Valid Usage (Implicit)

- VUID-vkCmdDispatchGraphAMDX-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdDispatchGraphAMDX-scratch-parameter\
  `scratch` **must** be a valid `VkDeviceAddress` value

- VUID-vkCmdDispatchGraphAMDX-pCountInfo-parameter\
  `pCountInfo` **must** be a valid pointer to a valid [VkDispatchGraphCountInfoAMDX](#VkDispatchGraphCountInfoAMDX) structure

- VUID-vkCmdDispatchGraphAMDX-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdDispatchGraphAMDX-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdDispatchGraphAMDX-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdDispatchGraphAMDX-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdDispatchGraphAMDX-bufferlevel\
  `commandBuffer` **must** be a primary `VkCommandBuffer`

### Host Synchronization

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary                                                     | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
|                                                             |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdDispatchGraphAMDX is affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To record an execution graph dispatch with node and payload parameters read on device, call:

    // Provided by VK_AMDX_shader_enqueue
    void vkCmdDispatchGraphIndirectAMDX(
        VkCommandBuffer                             commandBuffer,
        VkDeviceAddress                             scratch,
        VkDeviceSize                                scratchSize,
        const VkDispatchGraphCountInfoAMDX*         pCountInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `scratch` is the address of scratch memory to be used.

- `scratchSize` is a range in bytes of scratch memory to be used.

- `pCountInfo` is a host pointer to a [VkDispatchGraphCountInfoAMDX](#VkDispatchGraphCountInfoAMDX) structure defining the nodes which will be initially executed.

When this command is executed, the nodes specified in `pCountInfo` are executed. Nodes executed as part of this command are not implicitly synchronized in any way against each other once they are dispatched. There are no rasterization order guarantees between separately dispatched graphics nodes, though individual primitives within a single dispatch do adhere to rasterization order. Draw calls executed before or after the execution graph also execute relative to each graphics node with respect to rasterization order.

For this command, all device/host pointers in substructures are treated as device pointers and read during device execution of this command. The allocation and contents of these pointers only need to be valid during device execution. All of these addresses will be read in the [VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR) pipeline stage with the [VK_ACCESS_2_SHADER_STORAGE_READ_BIT](synchronization.md#VkAccessFlagBits2KHR) access flag.

Execution of this command **may** modify any memory locations in the range \[`scratch`,`scratch` + `scratchSize`). Accesses to this memory range are performed in the [VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR) pipeline stage with the [VK_ACCESS_2_SHADER_STORAGE_READ_BIT](synchronization.md#VkAccessFlagBits2KHR) and [VK_ACCESS_2_SHADER_STORAGE_WRITE_BIT](synchronization.md#VkAccessFlagBits2KHR) access flags.

This command [captures command buffer state](#executiongraphs-meshnodes-statecapture) for mesh nodes similarly to draw commands.

### Valid Usage

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdDispatchGraphIndirectAMDX-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdDispatchGraphIndirectAMDX-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdDispatchGraphIndirectAMDX-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdDispatchGraphIndirectAMDX-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchGraphIndirectAMDX-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchGraphIndirectAMDX-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdDispatchGraphIndirectAMDX-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdDispatchGraphIndirectAMDX-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdDispatchGraphIndirectAMDX-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdDispatchGraphIndirectAMDX-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdDispatchGraphIndirectAMDX-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdDispatchGraphIndirectAMDX-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphIndirectAMDX-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphIndirectAMDX-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphIndirectAMDX-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdDispatchGraphIndirectAMDX-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdDispatchGraphIndirectAMDX-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchGraphIndirectAMDX-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchGraphIndirectAMDX-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchGraphIndirectAMDX-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchGraphIndirectAMDX-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchGraphIndirectAMDX-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchGraphIndirectAMDX-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchGraphIndirectAMDX-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdDispatchGraphIndirectAMDX-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdDispatchGraphIndirectAMDX-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdDispatchGraphIndirectAMDX-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectAMDX-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdDispatchGraphIndirectAMDX-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdDispatchGraphIndirectAMDX-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdDispatchGraphIndirectAMDX-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdDispatchGraphIndirectAMDX-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdDispatchGraphIndirectAMDX-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdDispatchGraphIndirectAMDX-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdDispatchGraphIndirectAMDX-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdDispatchGraphIndirectAMDX-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchGraphIndirectAMDX-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdDispatchGraphIndirectAMDX-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdDispatchGraphIndirectAMDX-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdDispatchGraphIndirectAMDX-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchGraphIndirectAMDX-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchGraphIndirectAMDX-commandBuffer-09181\
  `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdDispatchGraphIndirectAMDX-commandBuffer-09182\
  `commandBuffer` **must** be a primary command buffer

- VUID-vkCmdDispatchGraphIndirectAMDX-scratch-10192\
  `scratch` **must** be the device address of an allocated memory range at least as large as `scratchSize`

- VUID-vkCmdDispatchGraphIndirectAMDX-scratchSize-10193\
  `scratchSize` **must** be greater than or equal to [VkExecutionGraphPipelineScratchSizeAMDX](#VkExecutionGraphPipelineScratchSizeAMDX)::`minSize` returned by [vkGetExecutionGraphPipelineScratchSizeAMDX](#vkGetExecutionGraphPipelineScratchSizeAMDX) for the bound execution graph pipeline

- VUID-vkCmdDispatchGraphIndirectAMDX-scratch-09184\
  `scratch` **must** be a device address within a [VkBuffer](resources.md#VkBuffer) created with the [VK_BUFFER_USAGE_EXECUTION_GRAPH_SCRATCH_BIT_AMDX](resources.md#VkBufferUsageFlagBits) or [VK_BUFFER_USAGE_2_EXECUTION_GRAPH_SCRATCH_BIT_AMDX](resources.md#VkBufferUsageFlagBits2KHR) usage flags set

- VUID-vkCmdDispatchGraphIndirectAMDX-scratch-10194\
  The device memory range \[`scratch`,`scratch`\
  `scratchSize`\] **must** have been initialized with [vkCmdInitializeGraphScratchMemoryAMDX](#vkCmdInitializeGraphScratchMemoryAMDX) using the bound execution graph pipeline, and not modified after that by anything other than another execution graph dispatch command

- VUID-vkCmdDispatchGraphIndirectAMDX-maxComputeWorkGroupCount-09186\
  Execution of this command **must** not cause a node to be dispatched with a larger number of workgroups than that specified by either a `MaxNumWorkgroupsAMDX` decoration in the dispatched node or [`maxComputeWorkGroupCount`](limits.md#limits-maxComputeWorkGroupCount)

- VUID-vkCmdDispatchGraphIndirectAMDX-maxExecutionGraphShaderPayloadCount-09187\
  Execution of this command **must** not cause any shader to initialize more than [`maxExecutionGraphShaderPayloadCount`](limits.md#limits-maxExecutionGraphShaderPayloadCount) output payloads

- VUID-vkCmdDispatchGraphIndirectAMDX-NodeMaxPayloadsAMDX-09188\
  Execution of this command **must** not cause any shader that declares `NodeMaxPayloadsAMDX` to initialize more output payloads than specified by the max number of payloads for that decoration. This requirement applies to each `NodeMaxPayloadsAMDX` decoration separately

- VUID-vkCmdDispatchGraphIndirectAMDX-None-10195\
  If the bound execution graph pipeline includes draw nodes, this command **must** be called within a render pass instance that is compatible with the graphics pipeline used to create each of those nodes

- VUID-vkCmdDispatchGraphIndirectAMDX-pCountInfo-09150\
  `pCountInfo->infos` **must** be a device pointer to a memory allocation at least as large as the product of `count` and `stride` when this command is executed on the device

- VUID-vkCmdDispatchGraphIndirectAMDX-pCountInfo-09151\
  `pCountInfo->infos` **must** be a device address within a [VkBuffer](resources.md#VkBuffer) created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectAMDX-pCountInfo-09152\
  `pCountInfo->infos` **must** be a multiple of [`executionGraphDispatchAddressAlignment`](limits.md#limits-executionGraphDispatchAddressAlignment)

- VUID-vkCmdDispatchGraphIndirectAMDX-infos-09153\
  Device memory locations at indexes in the range \[`infos`, `infos` + (`count`\*`stride`)), at a granularity of `stride` **must** contain valid [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structures in the first 24 bytes when this command is executed on the device

- VUID-vkCmdDispatchGraphIndirectAMDX-pCountInfo-09154\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `pCountInfo->infos`, `payloads` **must** be a device pointer to a memory allocation at least as large as the product of `payloadCount` and `payloadStride` when this command is executed on the device

- VUID-vkCmdDispatchGraphIndirectAMDX-pCountInfo-09155\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `pCountInfo->infos`, `payloads` **must** be a device address within a [VkBuffer](resources.md#VkBuffer) created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectAMDX-pCountInfo-09156\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `pCountInfo->infos`, `payloads` **must** be a multiple of [`executionGraphDispatchAddressAlignment`](limits.md#limits-executionGraphDispatchAddressAlignment)

- VUID-vkCmdDispatchGraphIndirectAMDX-pCountInfo-09157\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `pCountInfo->infos`, `nodeIndex` **must** be a valid node index in the bound execution graph pipeline, as returned by [vkGetExecutionGraphPipelineNodeIndexAMDX](#vkGetExecutionGraphPipelineNodeIndexAMDX) when this command is executed on the device

- VUID-vkCmdDispatchGraphIndirectAMDX-pCountInfo-09158\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `pCountInfo->infos`, device memory locations at indexes in the range \[`payloads`, `payloads` + (`payloadCount` \* `payloadStride`)), at a granularity of `payloadStride` **must** contain a payload matching the size of the input payload expected by the node in `nodeIndex` in the first bytes when this command is executed on the device

### Valid Usage (Implicit)

- VUID-vkCmdDispatchGraphIndirectAMDX-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdDispatchGraphIndirectAMDX-scratch-parameter\
  `scratch` **must** be a valid `VkDeviceAddress` value

- VUID-vkCmdDispatchGraphIndirectAMDX-pCountInfo-parameter\
  `pCountInfo` **must** be a valid pointer to a valid [VkDispatchGraphCountInfoAMDX](#VkDispatchGraphCountInfoAMDX) structure

- VUID-vkCmdDispatchGraphIndirectAMDX-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdDispatchGraphIndirectAMDX-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdDispatchGraphIndirectAMDX-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdDispatchGraphIndirectAMDX-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdDispatchGraphIndirectAMDX-bufferlevel\
  `commandBuffer` **must** be a primary `VkCommandBuffer`

### Host Synchronization

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary                                                     | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
|                                                             |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdDispatchGraphIndirectAMDX is affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To record an execution graph dispatch with all parameters read on device, call:

    // Provided by VK_AMDX_shader_enqueue
    void vkCmdDispatchGraphIndirectCountAMDX(
        VkCommandBuffer                             commandBuffer,
        VkDeviceAddress                             scratch,
        VkDeviceSize                                scratchSize,
        VkDeviceAddress                             countInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `scratch` is the address of scratch memory to be used.

- `scratchSize` is a range in bytes of scratch memory to be used.

- `countInfo` is a device address of a [VkDispatchGraphCountInfoAMDX](#VkDispatchGraphCountInfoAMDX) structure defining the nodes which will be initially executed.

When this command is executed, the nodes specified in `countInfo` are executed. Nodes executed as part of this command are not implicitly synchronized in any way against each other once they are dispatched.

For this command, all pointers in substructures are treated as device pointers and read during device execution of this command. The allocation and contents of these pointers only need to be valid during device execution. All of these addresses will be read in the [VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR) pipeline stage with the [VK_ACCESS_2_SHADER_STORAGE_READ_BIT](synchronization.md#VkAccessFlagBits2KHR) access flag.

Execution of this command **may** modify any memory locations in the range \[`scratch`,`scratch` + `scratchSize`). Accesses to this memory range are performed in the [VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR) pipeline stage with the [VK_ACCESS_2_SHADER_STORAGE_READ_BIT](synchronization.md#VkAccessFlagBits2KHR) and [VK_ACCESS_2_SHADER_STORAGE_WRITE_BIT](synchronization.md#VkAccessFlagBits2KHR) access flags.

### Valid Usage

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdDispatchGraphIndirectCountAMDX-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdDispatchGraphIndirectCountAMDX-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdDispatchGraphIndirectCountAMDX-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphIndirectCountAMDX-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchGraphIndirectCountAMDX-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdDispatchGraphIndirectCountAMDX-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchGraphIndirectCountAMDX-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchGraphIndirectCountAMDX-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchGraphIndirectCountAMDX-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchGraphIndirectCountAMDX-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchGraphIndirectCountAMDX-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdDispatchGraphIndirectCountAMDX-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdDispatchGraphIndirectCountAMDX-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdDispatchGraphIndirectCountAMDX-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdDispatchGraphIndirectCountAMDX-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdDispatchGraphIndirectCountAMDX-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchGraphIndirectCountAMDX-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdDispatchGraphIndirectCountAMDX-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-commandBuffer-09181\
  `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdDispatchGraphIndirectCountAMDX-commandBuffer-09182\
  `commandBuffer` **must** be a primary command buffer

- VUID-vkCmdDispatchGraphIndirectCountAMDX-scratch-10192\
  `scratch` **must** be the device address of an allocated memory range at least as large as `scratchSize`

- VUID-vkCmdDispatchGraphIndirectCountAMDX-scratchSize-10193\
  `scratchSize` **must** be greater than or equal to [VkExecutionGraphPipelineScratchSizeAMDX](#VkExecutionGraphPipelineScratchSizeAMDX)::`minSize` returned by [vkGetExecutionGraphPipelineScratchSizeAMDX](#vkGetExecutionGraphPipelineScratchSizeAMDX) for the bound execution graph pipeline

- VUID-vkCmdDispatchGraphIndirectCountAMDX-scratch-09184\
  `scratch` **must** be a device address within a [VkBuffer](resources.md#VkBuffer) created with the [VK_BUFFER_USAGE_EXECUTION_GRAPH_SCRATCH_BIT_AMDX](resources.md#VkBufferUsageFlagBits) or [VK_BUFFER_USAGE_2_EXECUTION_GRAPH_SCRATCH_BIT_AMDX](resources.md#VkBufferUsageFlagBits2KHR) usage flags set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-scratch-10194\
  The device memory range \[`scratch`,`scratch`\
  `scratchSize`\] **must** have been initialized with [vkCmdInitializeGraphScratchMemoryAMDX](#vkCmdInitializeGraphScratchMemoryAMDX) using the bound execution graph pipeline, and not modified after that by anything other than another execution graph dispatch command

- VUID-vkCmdDispatchGraphIndirectCountAMDX-maxComputeWorkGroupCount-09186\
  Execution of this command **must** not cause a node to be dispatched with a larger number of workgroups than that specified by either a `MaxNumWorkgroupsAMDX` decoration in the dispatched node or [`maxComputeWorkGroupCount`](limits.md#limits-maxComputeWorkGroupCount)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-maxExecutionGraphShaderPayloadCount-09187\
  Execution of this command **must** not cause any shader to initialize more than [`maxExecutionGraphShaderPayloadCount`](limits.md#limits-maxExecutionGraphShaderPayloadCount) output payloads

- VUID-vkCmdDispatchGraphIndirectCountAMDX-NodeMaxPayloadsAMDX-09188\
  Execution of this command **must** not cause any shader that declares `NodeMaxPayloadsAMDX` to initialize more output payloads than specified by the max number of payloads for that decoration. This requirement applies to each `NodeMaxPayloadsAMDX` decoration separately

- VUID-vkCmdDispatchGraphIndirectCountAMDX-None-10195\
  If the bound execution graph pipeline includes draw nodes, this command **must** be called within a render pass instance that is compatible with the graphics pipeline used to create each of those nodes

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09159\
  `countInfo` **must** be a device pointer to a memory allocation containing a valid [VkDispatchGraphCountInfoAMDX](#VkDispatchGraphCountInfoAMDX) structure when this command is executed on the device

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09160\
  `countInfo` **must** be a device address within a [VkBuffer](resources.md#VkBuffer) created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09161\
  `countInfo` **must** be a multiple of [`executionGraphDispatchAddressAlignment`](limits.md#limits-executionGraphDispatchAddressAlignment)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09162\
  `countInfo->infos` **must** be a device pointer to a memory allocation at least as large as the product of `count` and `stride` when this command is executed on the device

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09163\
  `countInfo->infos` **must** be a device address within a [VkBuffer](resources.md#VkBuffer) created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09164\
  `countInfo->infos` **must** be a multiple of [`executionGraphDispatchAddressAlignment`](limits.md#limits-executionGraphDispatchAddressAlignment)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-infos-09165\
  Device memory locations at indexes in the range \[`infos`, `infos` + (`count`\*`stride`)), at a granularity of `stride` **must** contain valid [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structures in the first 24 bytes when this command is executed on the device

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09166\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `countInfo->infos`, `payloads` **must** be a device pointer to a memory allocation at least as large as the product of `payloadCount` and `payloadStride` when this command is executed on the device

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09167\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `countInfo->infos`, `payloads` **must** be a device address within a [VkBuffer](resources.md#VkBuffer) created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09168\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `countInfo->infos`, `payloads` **must** be a multiple of [`executionGraphDispatchAddressAlignment`](limits.md#limits-executionGraphDispatchAddressAlignment)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09169\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `countInfo->infos`, `nodeIndex` **must** be a valid node index in the bound execution graph pipeline, as returned by [vkGetExecutionGraphPipelineNodeIndexAMDX](#vkGetExecutionGraphPipelineNodeIndexAMDX) when this command is executed on the device

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-09170\
  For each [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structure in `countInfo->infos`, device memory locations at indexes in the range \[`payloads`, `payloads` + (`payloadCount` \* `payloadStride`)), at a granularity of `payloadStride` **must** contain a payload matching the size of the input payload expected by the node in `nodeIndex` in the first bytes when this command is executed on the device

### Valid Usage (Implicit)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdDispatchGraphIndirectCountAMDX-scratch-parameter\
  `scratch` **must** be a valid `VkDeviceAddress` value

- VUID-vkCmdDispatchGraphIndirectCountAMDX-countInfo-parameter\
  `countInfo` **must** be a valid `VkDeviceAddress` value

- VUID-vkCmdDispatchGraphIndirectCountAMDX-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdDispatchGraphIndirectCountAMDX-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdDispatchGraphIndirectCountAMDX-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdDispatchGraphIndirectCountAMDX-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdDispatchGraphIndirectCountAMDX-bufferlevel\
  `commandBuffer` **must** be a primary `VkCommandBuffer`

### Host Synchronization

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary                                                     | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
|                                                             |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdDispatchGraphIndirectCountAMDX is affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkDeviceOrHostAddressConstAMDX` union is defined as:

    // Provided by VK_AMDX_shader_enqueue
    typedef union VkDeviceOrHostAddressConstAMDX {
        VkDeviceAddress    deviceAddress;
        const void*        hostAddress;
    } VkDeviceOrHostAddressConstAMDX;

- `deviceAddress` is a buffer device address as returned by the [vkGetBufferDeviceAddressKHR](resources.md#vkGetBufferDeviceAddressKHR) command.

- `hostAddress` is a const host memory address.

The `VkDispatchGraphCountInfoAMDX` structure is defined as:

    // Provided by VK_AMDX_shader_enqueue
    typedef struct VkDispatchGraphCountInfoAMDX {
        uint32_t                          count;
        VkDeviceOrHostAddressConstAMDX    infos;
        uint64_t                          stride;
    } VkDispatchGraphCountInfoAMDX;

- `count` is the number of dispatches to perform.

- `infos` is the device or host address of a flat array of [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structures.

- `stride` is the byte stride between successive [VkDispatchGraphInfoAMDX](#VkDispatchGraphInfoAMDX) structures in `infos`.

Whether `infos` is consumed as a device or host pointer is defined by the command this structure is used in.

The `VkDispatchGraphInfoAMDX` structure is defined as:

    // Provided by VK_AMDX_shader_enqueue
    typedef struct VkDispatchGraphInfoAMDX {
        uint32_t                          nodeIndex;
        uint32_t                          payloadCount;
        VkDeviceOrHostAddressConstAMDX    payloads;
        uint64_t                          payloadStride;
    } VkDispatchGraphInfoAMDX;

- `nodeIndex` is the index of a node in an execution graph to be dispatched.

- `payloadCount` is the number of payloads to dispatch for the specified node.

- `payloads` is a device or host address pointer to a flat array of payloads with size equal to the product of `payloadCount` and `payloadStride`.

- `payloadStride` is the byte stride between successive payloads in `payloads`.

Whether `payloads` is consumed as a device or host pointer is defined by the command this structure is used in.

### Valid Usage

- VUID-VkDispatchGraphInfoAMDX-payloadCount-09171\
  `payloadCount` **must** be no greater than [`maxExecutionGraphShaderPayloadCount`](limits.md#limits-maxExecutionGraphShaderPayloadCount)

## Shader Enqueue {#_shader_enqueue}

Compute shaders in an execution graph **can** use the `OpInitializeNodePayloadsAMDX` to initialize nodes for dispatch. Any node payload initialized in this way will be enqueued for dispatch once the shader is done writing to the payload. As compilers **may** be conservative when making this determination, shaders **can** further call `OpFinalizeNodePayloadsAMDX` to guarantee that the payload is no longer being written.

The `Node` `Name` operand of the `PayloadNodeNameAMDX` decoration on a payload identifies the shader name of the node to be enqueued, and the `Shader` `Index` operand of `OpInitializeNodePayloadsAMDX` identifies the shader index. A node identified in this way is dispatched as described in the following sections.

### Compute Nodes {#_compute_nodes}

Compute shaders added as nodes to an execution graph are executed differently based on the presence or absence of the `StaticNumWorkgroupsAMDX` or `CoalescingAMDX` execution modes.

Dispatching a compute shader node that does not declare either the `StaticNumWorkgroupsAMDX` or `CoalescingAMDX` execution mode will execute a number of workgroups in each dimension specified by the first 12 bytes of the payload, interpreted as a [VkDispatchIndirectCommand](dispatch.md#VkDispatchIndirectCommand). The same payload will be broadcast to each workgroup in the same dispatch. Additional values in the payload have no effect on execution.

Dispatching a compute shader node with the `StaticNumWorkgroupsAMDX` execution mode will execute workgroups in each dimension according to the `x`, `y`, and `z` `size` operands to the `StaticNumWorkgroupsAMDX` execution mode. The same payload will be broadcast to each workgroup in the same dispatch. Any values in the payload have no effect on execution.

Dispatching a compute shader node with the `CoalescingAMDX` execution mode will enqueue a single invocation for execution. Implementations **may** combine multiple such dispatches into the same workgroup, up to the size of the workgroup. The number of invocations coalesced into a given workgroup in this way **can** be queried via the [`CoalescedInputCountAMDX`](interfaces.md#interfaces-builtin-variables-coalescedinputcountamd) built-in. Any values in the payload have no effect on execution.

### Mesh Nodes {#executiongraphs-meshnodes}

Graphics pipelines added as nodes to an execution graph are executed in a manner similar to a [vkCmdDrawMeshTasksIndirectEXT](drawing.md#vkCmdDrawMeshTasksIndirectEXT), using the same payloads as compute shaders, but capturing some state from the command buffer.

When an execution graph dispatch is recorded into a command buffer, it captures the following dynamic state for use with draw nodes:

- [VK_DYNAMIC_STATE_VIEWPORT](pipelines.md#VkDynamicState)

- [VK_DYNAMIC_STATE_SCISSOR](pipelines.md#VkDynamicState)

- [VK_DYNAMIC_STATE_LINE_WIDTH](pipelines.md#VkDynamicState)

- [VK_DYNAMIC_STATE_DEPTH_BIAS](pipelines.md#VkDynamicState)

- [VK_DYNAMIC_STATE_BLEND_CONSTANTS](pipelines.md#VkDynamicState)

- [VK_DYNAMIC_STATE_DEPTH_BOUNDS](pipelines.md#VkDynamicState)

- [VK_DYNAMIC_STATE_VIEWPORT_WITH_COUNT](pipelines.md#VkDynamicState)

- [VK_DYNAMIC_STATE_SCISSOR_WITH_COUNT](pipelines.md#VkDynamicState)

- [VK_DYNAMIC_STATE_FRAGMENT_SHADING_RATE_KHR](pipelines.md#VkDynamicState)

Other state is not captured, and graphics pipelines **must** not be created with other dynamic states when used as a library in an execution graph pipeline.
