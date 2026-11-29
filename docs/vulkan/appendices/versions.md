# Core Revisions (Informative)

New minor versions of the Vulkan API are defined periodically by the Khronos Vulkan Working Group. These consist of some amount of additional functionality added to the core API, potentially including both new functionality and functionality [promoted](../chapters/extensions.md#extendingvulkan-compatibility-promotion) from extensions.

It is possible to build the Specification for earlier versions, but to aid readability of the latest versions, this appendix gives an overview of the changes as compared to earlier versions.

## Vulkan Version 1.4 {#versions-1.4}

Vulkan Version 1.4 [promoted](../chapters/extensions.md#extendingvulkan-compatibility-promotion) a number of key extensions into the core API:

- [VK_KHR_dynamic_rendering_local_read](extensions.md#VK_KHR_dynamic_rendering_local_read)

- [VK_KHR_global_priority](extensions.md#VK_KHR_global_priority)

- [VK_KHR_index_type_uint8](extensions.md#VK_KHR_index_type_uint8)

- [VK_KHR_line_rasterization](extensions.md#VK_KHR_line_rasterization)

- [VK_KHR_load_store_op_none](extensions.md#VK_KHR_load_store_op_none)

- [VK_KHR_maintenance5](extensions.md#VK_KHR_maintenance5)

- [VK_KHR_maintenance6](extensions.md#VK_KHR_maintenance6)

- [VK_KHR_map_memory2](extensions.md#VK_KHR_map_memory2)

- [VK_KHR_push_descriptor](extensions.md#VK_KHR_push_descriptor)

- [VK_KHR_shader_expect_assume](extensions.md#VK_KHR_shader_expect_assume)

- [VK_KHR_shader_float_controls2](extensions.md#VK_KHR_shader_float_controls2)

- [VK_KHR_shader_subgroup_rotate](extensions.md#VK_KHR_shader_subgroup_rotate)

- [VK_KHR_vertex_attribute_divisor](extensions.md#VK_KHR_vertex_attribute_divisor)

- [VK_EXT_host_image_copy](extensions.md#VK_EXT_host_image_copy)

- [VK_EXT_pipeline_protected_access](extensions.md#VK_EXT_pipeline_protected_access)

- [VK_EXT_pipeline_robustness](extensions.md#VK_EXT_pipeline_robustness)

All differences in behavior between these extensions and the corresponding Vulkan 1.4 functionality are summarized below.

Differences Relative to `VK_KHR_dynamic_rendering_local_read`

: If the [VK_KHR_dynamic_rendering_local_read](extensions.md#VK_KHR_dynamic_rendering_local_read) extension is not supported, Vulkan 1.4 implementations **must** support local read only for storage resources and single sampled color attachments.

  Support for reading depth/stencil attachments and multi-sampled attachments are respectively gated behind the new boolean `dynamicRenderingLocalReadDepthStencilAttachments` and `dynamicRenderingLocalReadMultisampledAttachments` properties.

  - If `dynamicRenderingLocalReadDepthStencilAttachments` is [VK_FALSE](../chapters/fundamentals.md#VK_FALSE), implementations do not support depth/stencil attachment access within dynamic rendering.

  - If `dynamicRenderingLocalReadMultisampledAttachments` is [VK_FALSE](../chapters/fundamentals.md#VK_FALSE), implementations do not support multisampled attachment access within dynamic rendering.

  - If both properties are [VK_TRUE](../chapters/fundamentals.md#VK_TRUE), the full functionality of the extension is supported.

Differences Relative to `VK_EXT_host_image_copy`

: If the [VK_EXT_host_image_copy](extensions.md#VK_EXT_host_image_copy) extension is not supported, support for it is optional in Vulkan 1.4.

  - An implementation that has a [VK_QUEUE_GRAPHICS_BIT](../chapters/devsandqueues.md#VkQueueFlagBits) queue must support either:

    - the [`hostImageCopy`](../chapters/features.md#features-hostImageCopy) feature; or

    - an additional queue that supports [VK_QUEUE_TRANSFER_BIT](../chapters/devsandqueues.md#VkQueueFlagBits).

Differences Relative to `VK_KHR_push_descriptor`

: [VK_KHR_push_descriptor](extensions.md#VK_KHR_push_descriptor) did not include a feature bit, so a new feature bit has been added to [VkPhysicalDeviceVulkan14Features](../chapters/features.md#VkPhysicalDeviceVulkan14Features) to gate its functionality: [`pushDescriptor`](../chapters/features.md#features-pushDescriptor). Enabling this new feature has the same effect as enabling the extension.

Differences Relative to `VK_EXT_pipeline_protected_access`

: [VK_EXT_pipeline_protected_access](extensions.md#VK_EXT_pipeline_protected_access) is only useful when the [`protectedMemory`](../chapters/features.md#features-protectedMemory) feature is supported. As the [`protectedMemory`](../chapters/features.md#features-protectedMemory) feature is optional in core Vulkan, the [`pipelineProtectedAccess`](../chapters/features.md#features-pipelineProtectedAccess) feature is only required when the [`protectedMemory`](../chapters/features.md#features-protectedMemory) feature is supported.

Differences Relative to `VK_KHR_line_rasterization`

: The [`bresenhamLines`](../chapters/features.md#features-bresenhamLines) feature is required, rather than just any one of the line style features.

Differences Relative to `VK_KHR_shader_subgroup_rotate`

: The [`shaderSubgroupRotateClustered`](../chapters/features.md#features-shaderSubgroupRotateClustered) feature is required in addition to [`shaderSubgroupRotate`](../chapters/features.md#features-shaderSubgroupRotate).

Additional Vulkan 1.4 Feature Support

: In addition to the promoted extensions described above, Vulkan 1.4 added required support for:

  - All queues supporting [VK_QUEUE_GRAPHICS_BIT](../chapters/devsandqueues.md#VkQueueFlagBits) or [VK_QUEUE_COMPUTE_BIT](../chapters/devsandqueues.md#VkQueueFlagBits) **must** also advertise [VK_QUEUE_TRANSFER_BIT](../chapters/devsandqueues.md#VkQueueFlagBits).

  - Clustered subgroup operations **must** be advertised in Vulkan 1.4 via setting both [VK_SUBGROUP_FEATURE_CLUSTERED_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits) and [VK_SUBGROUP_FEATURE_ROTATE_CLUSTERED_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits) (as an interaction with the promoted [VK_KHR_shader_subgroup_rotate](extensions.md#VK_KHR_shader_subgroup_rotate) functionality) in [`supportedOperations`](../chapters/devsandqueues.md#limits-subgroupSupportedOperations).

  - The following features that were optional in earlier versions:

    - [`fullDrawIndexUint32`](../chapters/features.md#features-fullDrawIndexUint32)

    - [`imageCubeArray`](../chapters/features.md#features-imageCubeArray)

    - [`independentBlend`](../chapters/features.md#features-independentBlend)

    - [`sampleRateShading`](../chapters/features.md#features-sampleRateShading)

    - [`drawIndirectFirstInstance`](../chapters/features.md#features-drawIndirectFirstInstance)

    - [`depthClamp`](../chapters/features.md#features-depthClamp)

    - [`depthBiasClamp`](../chapters/features.md#features-depthBiasClamp)

    - [`samplerAnisotropy`](../chapters/features.md#features-samplerAnisotropy)

    - [`fragmentStoresAndAtomics`](../chapters/features.md#features-fragmentStoresAndAtomics)

    - [`shaderStorageImageExtendedFormats`](../chapters/features.md#features-shaderStorageImageExtendedFormats)

    - [`shaderUniformBufferArrayDynamicIndexing`](../chapters/features.md#features-shaderUniformBufferArrayDynamicIndexing)

    - [`shaderSampledImageArrayDynamicIndexing`](../chapters/features.md#features-shaderSampledImageArrayDynamicIndexing)

    - [`shaderStorageBufferArrayDynamicIndexing`](../chapters/features.md#features-shaderStorageBufferArrayDynamicIndexing)

    - [`shaderStorageImageArrayDynamicIndexing`](../chapters/features.md#features-shaderStorageImageArrayDynamicIndexing)

    - [`shaderImageGatherExtended`](../chapters/features.md#features-shaderImageGatherExtended)

    - [`shaderInt16`](../chapters/features.md#features-shaderInt16)

    - [`largePoints`](../chapters/features.md#features-largePoints)

    - [`samplerYcbcrConversion`](../chapters/features.md#features-samplerYcbcrConversion)

    - [`storageBuffer16BitAccess`](../chapters/features.md#features-storageBuffer16BitAccess)

    - [`variablePointers`](../chapters/features.md#features-variablePointers)

    - [`variablePointersStorageBuffer`](../chapters/features.md#features-variablePointersStorageBuffer)

    - [`samplerMirrorClampToEdge`](../chapters/features.md#features-samplerMirrorClampToEdge)

    - [`scalarBlockLayout`](../chapters/features.md#features-scalarBlockLayout)

    - [`shaderUniformTexelBufferArrayDynamicIndexing`](../chapters/features.md#features-shaderUniformTexelBufferArrayDynamicIndexing)

    - [`shaderStorageTexelBufferArrayDynamicIndexing`](../chapters/features.md#features-shaderStorageTexelBufferArrayDynamicIndexing)

    - [`shaderInt8`](../chapters/features.md#features-shaderInt8)

    - [`storageBuffer8BitAccess`](../chapters/features.md#features-storageBuffer8BitAccess)

Updated Vulkan 1.4 Limit Support

: Vulkan 1.4 also requires support for the following updated limits:

  - [`maxImageDimension1D`](../chapters/limits.md#limits-maxImageDimension1D) is increased from 4096 to 8192

  - [`maxImageDimension2D`](../chapters/limits.md#limits-maxImageDimension2D) is increased from 4096 to 8192

  - [`maxImageDimension3D`](../chapters/limits.md#limits-maxImageDimension3D) is increased from 256 to 512

  - [`maxImageDimensionCube`](../chapters/limits.md#limits-maxImageDimensionCube) is increased from 4096 to 8192

  - [`maxImageArrayLayers`](../chapters/limits.md#limits-maxImageArrayLayers) is increased from 256 to 2048

  - [`maxUniformBufferRange`](../chapters/limits.md#limits-maxUniformBufferRange) is increased from 16384 to 65536

  - [`maxPushConstantsSize`](../chapters/limits.md#limits-maxPushConstantsSize) is increased from 128 to 256

  - [`bufferImageGranularity`](../chapters/limits.md#limits-bufferImageGranularity) is decreased from 131072 to 4096

  - [`maxBoundDescriptorSets`](../chapters/limits.md#limits-maxBoundDescriptorSets) is increased from 4 to 7

  - [`maxPerStageDescriptorUniformBuffers`](../chapters/limits.md#limits-maxPerStageDescriptorUniformBuffers) is increased from 12 to 15

  - [`maxPerStageResources`](../chapters/limits.md#limits-maxPerStageResources) is increased from 128 to 200

  - [`maxDescriptorSetUniformBuffers`](../chapters/limits.md#limits-maxDescriptorSetUniformBuffers) is increased from 72 to 90

  - [`maxDescriptorSetStorageBuffers`](../chapters/limits.md#limits-maxDescriptorSetStorageBuffers) is increased from 24 to 96

  - [`maxDescriptorSetStorageImages`](../chapters/limits.md#limits-maxDescriptorSetStorageImages) is increased from 24 to 144

  - [`maxFragmentCombinedOutputResources`](../chapters/limits.md#limits-maxFragmentCombinedOutputResources) is increased from 4 to 16

  - [`maxComputeWorkGroupInvocations`](../chapters/limits.md#limits-maxComputeWorkGroupInvocations) is increased from 128 to 256

  - [`maxComputeWorkGroupSize`](../chapters/limits.md#limits-maxComputeWorkGroupSize) is increased from (128,128,64) to (256,256,64)

  - [`shaderSignedZeroInfNanPreserveFloat16`](../chapters/devsandqueues.md#limits-shaderSignedZeroInfNanPreserveFloat16) is changed from unspecified to [VK_TRUE](../chapters/fundamentals.md#VK_TRUE)

  - [`shaderSignedZeroInfNanPreserveFloat32`](../chapters/devsandqueues.md#limits-shaderSignedZeroInfNanPreserveFloat32) is changed from unspecified to [VK_TRUE](../chapters/fundamentals.md#VK_TRUE)

  - [`subTexelPrecisionBits`](../chapters/limits.md#limits-subTexelPrecisionBits) is increased from 4 to 8

  - [`mipmapPrecisionBits`](../chapters/limits.md#limits-mipmapPrecisionBits) is increased from 4 to 6

  - [`maxSamplerLodBias`](../chapters/limits.md#limits-maxSamplerLodBias) is increased from 2 to 14

  - [`maxViewportDimensions`](../chapters/limits.md#limits-maxViewportDimensions) is increased from (4096,4096) to (7680,7680)

  - [`viewportBoundsRange`](../chapters/limits.md#limits-viewportboundsrange) is increased from (-8192,8191) to (-15360,15359)

  - [`maxFramebufferWidth`](../chapters/limits.md#limits-maxFramebufferWidth) is increased from 4096 to 7680

  - [`maxFramebufferHeight`](../chapters/limits.md#limits-maxFramebufferHeight) is increased from 4096 to 7680

  - [`maxColorAttachments`](../chapters/limits.md#limits-maxColorAttachments) is increased from 7 to 8

  - [`timestampComputeAndGraphics`](../chapters/limits.md#limits-timestampComputeAndGraphics) is changed from unspecified to [VK_TRUE](../chapters/fundamentals.md#VK_TRUE)

  - [`pointSizeRange`](../chapters/limits.md#limits-pointSizeRange) is increased from (1.0,64.0 - ULP) to (1.0,256.0 - `pointSizeGranularity`)

  - [`pointSizeGranularity`](../chapters/limits.md#limits-pointSizeGranularity) is decreased from 1.0 to 0.125

  - [`lineWidthGranularity`](../chapters/limits.md#limits-lineWidthGranularity) is decreased from 1.0 to 0.5

  - [`standardSampleLocations`](../chapters/limits.md#limits-standardSampleLocations) is changed from unspecified to [VK_TRUE](../chapters/fundamentals.md#VK_TRUE)

### New Macros {#_new_macros}

- [VK_API_VERSION_1_4](../chapters/extensions.md#VK_API_VERSION_1_4)

### New Commands {#_new_commands}

- [vkCmdBindDescriptorSets2](../chapters/descriptorsets.md#vkCmdBindDescriptorSets2)

- [vkCmdBindIndexBuffer2](../chapters/drawing.md#vkCmdBindIndexBuffer2)

- [vkCmdPushConstants2](../chapters/descriptorsets.md#vkCmdPushConstants2)

- [vkCmdPushDescriptorSet](../chapters/descriptorsets.md#vkCmdPushDescriptorSet)

- [vkCmdPushDescriptorSet2](../chapters/descriptorsets.md#vkCmdPushDescriptorSet2)

- [vkCmdPushDescriptorSetWithTemplate](../chapters/descriptorsets.md#vkCmdPushDescriptorSetWithTemplate)

- [vkCmdPushDescriptorSetWithTemplate2](../chapters/descriptorsets.md#vkCmdPushDescriptorSetWithTemplate2)

- [vkCmdSetLineStipple](../chapters/primsrast.md#vkCmdSetLineStipple)

- [vkCmdSetRenderingAttachmentLocations](../chapters/interfaces.md#vkCmdSetRenderingAttachmentLocations)

- [vkCmdSetRenderingInputAttachmentIndices](../chapters/interfaces.md#vkCmdSetRenderingInputAttachmentIndices)

- [vkCopyImageToImage](../chapters/copies.md#vkCopyImageToImage)

- [vkCopyImageToMemory](../chapters/copies.md#vkCopyImageToMemory)

- [vkCopyMemoryToImage](../chapters/copies.md#vkCopyMemoryToImage)

- [vkGetDeviceImageSubresourceLayout](../chapters/resources.md#vkGetDeviceImageSubresourceLayout)

- [vkGetImageSubresourceLayout2](../chapters/resources.md#vkGetImageSubresourceLayout2)

- [vkGetRenderingAreaGranularity](../chapters/renderpass.md#vkGetRenderingAreaGranularity)

- [vkMapMemory2](../chapters/memory.md#vkMapMemory2)

- [vkTransitionImageLayout](../chapters/synchronization.md#vkTransitionImageLayout)

- [vkUnmapMemory2](../chapters/memory.md#vkUnmapMemory2)

### New Structures {#_new_structures}

- [VkBindDescriptorSetsInfo](../chapters/descriptorsets.md#VkBindDescriptorSetsInfo)

- [VkCopyImageToImageInfo](../chapters/copies.md#VkCopyImageToImageInfo)

- [VkCopyImageToMemoryInfo](../chapters/copies.md#VkCopyImageToMemoryInfo)

- [VkCopyMemoryToImageInfo](../chapters/copies.md#VkCopyMemoryToImageInfo)

- [VkDeviceImageSubresourceInfo](../chapters/resources.md#VkDeviceImageSubresourceInfo)

- [VkHostImageLayoutTransitionInfo](../chapters/synchronization.md#VkHostImageLayoutTransitionInfo)

- [VkImageSubresource2](../chapters/resources.md#VkImageSubresource2)

- [VkImageToMemoryCopy](../chapters/copies.md#VkImageToMemoryCopy)

- [VkMemoryMapInfo](../chapters/memory.md#VkMemoryMapInfo)

- [VkMemoryToImageCopy](../chapters/copies.md#VkMemoryToImageCopy)

- [VkMemoryUnmapInfo](../chapters/memory.md#VkMemoryUnmapInfo)

- [VkPushConstantsInfo](../chapters/descriptorsets.md#VkPushConstantsInfo)

- [VkPushDescriptorSetInfo](../chapters/descriptorsets.md#VkPushDescriptorSetInfo)

- [VkPushDescriptorSetWithTemplateInfo](../chapters/descriptorsets.md#VkPushDescriptorSetWithTemplateInfo)

- [VkRenderingAreaInfo](../chapters/renderpass.md#VkRenderingAreaInfo)

- [VkSubresourceLayout2](../chapters/resources.md#VkSubresourceLayout2)

- [VkVertexInputBindingDivisorDescription](../chapters/fxvertex.md#VkVertexInputBindingDivisorDescription)

- Extending [VkBindBufferMemoryInfo](../chapters/resources.md#VkBindBufferMemoryInfo), [VkBindImageMemoryInfo](../chapters/resources.md#VkBindImageMemoryInfo):

  - [VkBindMemoryStatus](../chapters/resources.md#VkBindMemoryStatus)

- Extending [VkBufferViewCreateInfo](../chapters/resources.md#VkBufferViewCreateInfo), [VkBufferCreateInfo](../chapters/resources.md#VkBufferCreateInfo), [VkPhysicalDeviceExternalBufferInfo](../chapters/capabilities.md#VkPhysicalDeviceExternalBufferInfo), [VkDescriptorBufferBindingInfoEXT](../chapters/descriptorbuffers.md#VkDescriptorBufferBindingInfoEXT):

  - [VkBufferUsageFlags2CreateInfo](../chapters/resources.md#VkBufferUsageFlags2CreateInfo)

- Extending [VkComputePipelineCreateInfo](../chapters/pipelines.md#VkComputePipelineCreateInfo), [VkGraphicsPipelineCreateInfo](../chapters/pipelines.md#VkGraphicsPipelineCreateInfo), [VkRayTracingPipelineCreateInfoNV](../chapters/pipelines.md#VkRayTracingPipelineCreateInfoNV), [VkRayTracingPipelineCreateInfoKHR](../chapters/pipelines.md#VkRayTracingPipelineCreateInfoKHR):

  - [VkPipelineCreateFlags2CreateInfo](../chapters/pipelines.md#VkPipelineCreateFlags2CreateInfo)

- Extending [VkDeviceQueueCreateInfo](../chapters/devsandqueues.md#VkDeviceQueueCreateInfo):

  - [VkDeviceQueueGlobalPriorityCreateInfo](../chapters/devsandqueues.md#VkDeviceQueueGlobalPriorityCreateInfo)

- Extending [VkGraphicsPipelineCreateInfo](../chapters/pipelines.md#VkGraphicsPipelineCreateInfo), [VkCommandBufferInheritanceInfo](../chapters/cmdbuffers.md#VkCommandBufferInheritanceInfo):

  - [VkRenderingAttachmentLocationInfo](../chapters/interfaces.md#VkRenderingAttachmentLocationInfo)

  - [VkRenderingInputAttachmentIndexInfo](../chapters/interfaces.md#VkRenderingInputAttachmentIndexInfo)

- Extending [VkGraphicsPipelineCreateInfo](../chapters/pipelines.md#VkGraphicsPipelineCreateInfo), [VkComputePipelineCreateInfo](../chapters/pipelines.md#VkComputePipelineCreateInfo), [VkPipelineShaderStageCreateInfo](../chapters/pipelines.md#VkPipelineShaderStageCreateInfo), [VkRayTracingPipelineCreateInfoKHR](../chapters/pipelines.md#VkRayTracingPipelineCreateInfoKHR):

  - [VkPipelineRobustnessCreateInfo](../chapters/pipelines.md#VkPipelineRobustnessCreateInfo)

- Extending [VkImageFormatProperties2](../chapters/capabilities.md#VkImageFormatProperties2):

  - [VkHostImageCopyDevicePerformanceQuery](../chapters/capabilities.md#VkHostImageCopyDevicePerformanceQuery)

- Extending [VkPhysicalDeviceFeatures2](../chapters/features.md#VkPhysicalDeviceFeatures2), [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo):

  - [VkPhysicalDeviceDynamicRenderingLocalReadFeatures](../chapters/features.md#VkPhysicalDeviceDynamicRenderingLocalReadFeatures)

  - [VkPhysicalDeviceGlobalPriorityQueryFeatures](../chapters/features.md#VkPhysicalDeviceGlobalPriorityQueryFeatures)

  - [VkPhysicalDeviceHostImageCopyFeatures](../chapters/features.md#VkPhysicalDeviceHostImageCopyFeatures)

  - [VkPhysicalDeviceIndexTypeUint8Features](../chapters/features.md#VkPhysicalDeviceIndexTypeUint8Features)

  - [VkPhysicalDeviceLineRasterizationFeatures](../chapters/features.md#VkPhysicalDeviceLineRasterizationFeatures)

  - [VkPhysicalDeviceMaintenance5Features](../chapters/features.md#VkPhysicalDeviceMaintenance5Features)

  - [VkPhysicalDeviceMaintenance6Features](../chapters/features.md#VkPhysicalDeviceMaintenance6Features)

  - [VkPhysicalDevicePipelineProtectedAccessFeatures](../chapters/features.md#VkPhysicalDevicePipelineProtectedAccessFeatures)

  - [VkPhysicalDevicePipelineRobustnessFeatures](../chapters/features.md#VkPhysicalDevicePipelineRobustnessFeatures)

  - [VkPhysicalDeviceShaderExpectAssumeFeatures](../chapters/features.md#VkPhysicalDeviceShaderExpectAssumeFeatures)

  - [VkPhysicalDeviceShaderFloatControls2Features](../chapters/features.md#VkPhysicalDeviceShaderFloatControls2Features)

  - [VkPhysicalDeviceShaderSubgroupRotateFeatures](../chapters/features.md#VkPhysicalDeviceShaderSubgroupRotateFeatures)

  - [VkPhysicalDeviceVertexAttributeDivisorFeatures](../chapters/features.md#VkPhysicalDeviceVertexAttributeDivisorFeatures)

  - [VkPhysicalDeviceVulkan14Features](../chapters/features.md#VkPhysicalDeviceVulkan14Features)

- Extending [VkPhysicalDeviceProperties2](../chapters/devsandqueues.md#VkPhysicalDeviceProperties2):

  - [VkPhysicalDeviceHostImageCopyProperties](../chapters/limits.md#VkPhysicalDeviceHostImageCopyProperties)

  - [VkPhysicalDeviceLineRasterizationProperties](../chapters/limits.md#VkPhysicalDeviceLineRasterizationProperties)

  - [VkPhysicalDeviceMaintenance5Properties](../chapters/limits.md#VkPhysicalDeviceMaintenance5Properties)

  - [VkPhysicalDeviceMaintenance6Properties](../chapters/limits.md#VkPhysicalDeviceMaintenance6Properties)

  - [VkPhysicalDevicePipelineRobustnessProperties](../chapters/limits.md#VkPhysicalDevicePipelineRobustnessProperties)

  - [VkPhysicalDevicePushDescriptorProperties](../chapters/limits.md#VkPhysicalDevicePushDescriptorProperties)

  - [VkPhysicalDeviceVertexAttributeDivisorProperties](../chapters/limits.md#VkPhysicalDeviceVertexAttributeDivisorProperties)

  - [VkPhysicalDeviceVulkan14Properties](../chapters/devsandqueues.md#VkPhysicalDeviceVulkan14Properties)

- Extending [VkPipelineRasterizationStateCreateInfo](../chapters/primsrast.md#VkPipelineRasterizationStateCreateInfo):

  - [VkPipelineRasterizationLineStateCreateInfo](../chapters/primsrast.md#VkPipelineRasterizationLineStateCreateInfo)

- Extending [VkPipelineVertexInputStateCreateInfo](../chapters/fxvertex.md#VkPipelineVertexInputStateCreateInfo):

  - [VkPipelineVertexInputDivisorStateCreateInfo](../chapters/fxvertex.md#VkPipelineVertexInputDivisorStateCreateInfo)

- Extending [VkQueueFamilyProperties2](../chapters/devsandqueues.md#VkQueueFamilyProperties2):

  - [VkQueueFamilyGlobalPriorityProperties](../chapters/devsandqueues.md#VkQueueFamilyGlobalPriorityProperties)

- Extending [VkSubresourceLayout2](../chapters/resources.md#VkSubresourceLayout2):

  - [VkSubresourceHostMemcpySize](../chapters/resources.md#VkSubresourceHostMemcpySize)

### New Enums {#_new_enums}

- [VkBufferUsageFlagBits2](../chapters/resources.md#VkBufferUsageFlagBits2)

- [VkHostImageCopyFlagBits](../chapters/copies.md#VkHostImageCopyFlagBits)

- [VkLineRasterizationMode](../chapters/primsrast.md#VkLineRasterizationMode)

- [VkMemoryUnmapFlagBits](../chapters/memory.md#VkMemoryUnmapFlagBits)

- [VkPipelineCreateFlagBits2](../chapters/pipelines.md#VkPipelineCreateFlagBits2)

- [VkPipelineRobustnessBufferBehavior](../chapters/pipelines.md#VkPipelineRobustnessBufferBehavior)

- [VkPipelineRobustnessImageBehavior](../chapters/pipelines.md#VkPipelineRobustnessImageBehavior)

- [VkQueueGlobalPriority](../chapters/devsandqueues.md#VkQueueGlobalPriority)

### New Bitmasks {#_new_bitmasks}

- [VkBufferUsageFlags2](../chapters/resources.md#VkBufferUsageFlags2)

- [VkHostImageCopyFlags](../chapters/copies.md#VkHostImageCopyFlags)

- [VkMemoryUnmapFlags](../chapters/memory.md#VkMemoryUnmapFlags)

- [VkPipelineCreateFlags2](../chapters/pipelines.md#VkPipelineCreateFlags2)

### New Enum Constants {#_new_enum_constants}

- [VK_MAX_GLOBAL_PRIORITY_SIZE](../chapters/devsandqueues.md#VK_MAX_GLOBAL_PRIORITY_SIZE)

- Extending [VkAttachmentLoadOp](../chapters/renderpass.md#VkAttachmentLoadOp):

  - [VK_ATTACHMENT_LOAD_OP_NONE](../chapters/renderpass.md#VkAttachmentLoadOp)

- Extending [VkBufferUsageFlagBits2](../chapters/resources.md#VkBufferUsageFlagBits2):

  - [VK_BUFFER_USAGE_2_SHADER_DEVICE_ADDRESS_BIT](../chapters/resources.md#VkBufferUsageFlagBits2KHR)

- Extending [VkDescriptorSetLayoutCreateFlagBits](../chapters/descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits):

  - [VK_DESCRIPTOR_SET_LAYOUT_CREATE_PUSH_DESCRIPTOR_BIT](../chapters/descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits)

- Extending [VkDescriptorUpdateTemplateType](../chapters/descriptorsets.md#VkDescriptorUpdateTemplateType):

  - [VK_DESCRIPTOR_UPDATE_TEMPLATE_TYPE_PUSH_DESCRIPTORS](../chapters/descriptorsets.md#VkDescriptorUpdateTemplateTypeKHR)

- Extending [VkDynamicState](../chapters/pipelines.md#VkDynamicState):

  - [VK_DYNAMIC_STATE_LINE_STIPPLE](../chapters/pipelines.md#VkDynamicState)

- Extending [VkFormat](../chapters/formats.md#VkFormat):

  - [VK_FORMAT_A1B5G5R5_UNORM_PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_A8_UNORM](../chapters/formats.md#VkFormat)

- Extending [VkFormatFeatureFlagBits2](../chapters/formats.md#VkFormatFeatureFlagBits2):

  - [VK_FORMAT_FEATURE_2_HOST_IMAGE_TRANSFER_BIT](../chapters/formats.md#VkFormatFeatureFlagBits2KHR)

- Extending [VkImageLayout](../chapters/resources.md#VkImageLayout):

  - [VK_IMAGE_LAYOUT_RENDERING_LOCAL_READ](../chapters/resources.md#VkImageLayout)

- Extending [VkImageUsageFlagBits](../chapters/resources.md#VkImageUsageFlagBits):

  - [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](../chapters/resources.md#VkImageUsageFlagBits)

- Extending [VkIndexType](../chapters/drawing.md#VkIndexType):

  - [VK_INDEX_TYPE_UINT8](../chapters/drawing.md#VkIndexType)

- Extending [VkPipelineCreateFlagBits](../chapters/pipelines.md#VkPipelineCreateFlagBits):

  - [VK_PIPELINE_CREATE_NO_PROTECTED_ACCESS_BIT](../chapters/pipelines.md#VkPipelineCreateFlagBits)

  - [VK_PIPELINE_CREATE_PROTECTED_ACCESS_ONLY_BIT](../chapters/pipelines.md#VkPipelineCreateFlagBits)

- Extending [VkResult](../chapters/fundamentals.md#VkResult):

  - [VK_ERROR_NOT_PERMITTED](../chapters/fundamentals.md#VkResult)

- Extending [VkStructureType](../chapters/fundamentals.md#VkStructureType):

  - [VK_STRUCTURE_TYPE_BIND_DESCRIPTOR_SETS_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BIND_MEMORY_STATUS](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BUFFER_USAGE_FLAGS_2_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_COPY_IMAGE_TO_IMAGE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_COPY_IMAGE_TO_MEMORY_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_COPY_MEMORY_TO_IMAGE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_IMAGE_SUBRESOURCE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_QUEUE_GLOBAL_PRIORITY_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_HOST_IMAGE_COPY_DEVICE_PERFORMANCE_QUERY](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_HOST_IMAGE_LAYOUT_TRANSITION_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_SUBRESOURCE_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_TO_MEMORY_COPY](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_MEMORY_MAP_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_MEMORY_TO_IMAGE_COPY](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_MEMORY_UNMAP_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DYNAMIC_RENDERING_LOCAL_READ_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_GLOBAL_PRIORITY_QUERY_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_HOST_IMAGE_COPY_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_HOST_IMAGE_COPY_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_INDEX_TYPE_UINT8_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_LINE_RASTERIZATION_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_LINE_RASTERIZATION_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_5_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_5_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_6_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_6_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_PROTECTED_ACCESS_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_ROBUSTNESS_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_ROBUSTNESS_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PUSH_DESCRIPTOR_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_EXPECT_ASSUME_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_FLOAT_CONTROLS_2_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_SUBGROUP_ROTATE_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VERTEX_ATTRIBUTE_DIVISOR_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VERTEX_ATTRIBUTE_DIVISOR_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_4_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_4_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PIPELINE_CREATE_FLAGS_2_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_LINE_STATE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PIPELINE_ROBUSTNESS_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_DIVISOR_STATE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PUSH_CONSTANTS_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PUSH_DESCRIPTOR_SET_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PUSH_DESCRIPTOR_SET_WITH_TEMPLATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_QUEUE_FAMILY_GLOBAL_PRIORITY_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RENDERING_AREA_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_LOCATION_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RENDERING_INPUT_ATTACHMENT_INDEX_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SUBRESOURCE_HOST_MEMCPY_SIZE](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SUBRESOURCE_LAYOUT_2](../chapters/fundamentals.md#VkStructureType)

- Extending [VkSubgroupFeatureFlagBits](../chapters/limits.md#VkSubgroupFeatureFlagBits):

  - [VK_SUBGROUP_FEATURE_ROTATE_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits)

  - [VK_SUBGROUP_FEATURE_ROTATE_CLUSTERED_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits)

## Vulkan Version 1.3 {#versions-1.3}

Vulkan Version 1.3 [promoted](../chapters/extensions.md#extendingvulkan-compatibility-promotion) a number of key extensions into the core API:

- [VK_KHR_copy_commands2](extensions.md#VK_KHR_copy_commands2)

- [VK_KHR_dynamic_rendering](extensions.md#VK_KHR_dynamic_rendering)

- [VK_KHR_format_feature_flags2](extensions.md#VK_KHR_format_feature_flags2)

- [VK_KHR_maintenance4](extensions.md#VK_KHR_maintenance4)

- [VK_KHR_shader_integer_dot_product](extensions.md#VK_KHR_shader_integer_dot_product)

- [VK_KHR_shader_non_semantic_info](extensions.md#VK_KHR_shader_non_semantic_info)

- [VK_KHR_shader_terminate_invocation](extensions.md#VK_KHR_shader_terminate_invocation)

- [VK_KHR_synchronization2](extensions.md#VK_KHR_synchronization2)

- [VK_KHR_zero_initialize_workgroup_memory](extensions.md#VK_KHR_zero_initialize_workgroup_memory)

- [VK_EXT_4444_formats](extensions.md#VK_EXT_4444_formats)

- [VK_EXT_extended_dynamic_state](extensions.md#VK_EXT_extended_dynamic_state)

- [VK_EXT_extended_dynamic_state2](extensions.md#VK_EXT_extended_dynamic_state2)

- [VK_EXT_image_robustness](extensions.md#VK_EXT_image_robustness)

- [VK_EXT_inline_uniform_block](extensions.md#VK_EXT_inline_uniform_block)

- [VK_EXT_pipeline_creation_cache_control](extensions.md#VK_EXT_pipeline_creation_cache_control)

- [VK_EXT_pipeline_creation_feedback](extensions.md#VK_EXT_pipeline_creation_feedback)

- [VK_EXT_private_data](extensions.md#VK_EXT_private_data)

- [VK_EXT_shader_demote_to_helper_invocation](extensions.md#VK_EXT_shader_demote_to_helper_invocation)

- [VK_EXT_subgroup_size_control](extensions.md#VK_EXT_subgroup_size_control)

- [VK_EXT_texel_buffer_alignment](extensions.md#VK_EXT_texel_buffer_alignment)

- [VK_EXT_texture_compression_astc_hdr](extensions.md#VK_EXT_texture_compression_astc_hdr)

- [VK_EXT_tooling_info](extensions.md#VK_EXT_tooling_info)

- [VK_EXT_ycbcr_2plane_444_formats](extensions.md#VK_EXT_ycbcr_2plane_444_formats)

All differences in behavior between these extensions and the corresponding Vulkan 1.3 functionality are summarized below.

Differences Relative to `VK_EXT_4444_formats`

: If the [`VK_EXT_4444_formats`](extensions.md#VK_EXT_4444_formats) extension is not supported, support for all formats defined by it are optional in Vulkan 1.3. There are no members in the [VkPhysicalDeviceVulkan13Features](../chapters/features.md#VkPhysicalDeviceVulkan13Features) structure corresponding to the `VkPhysicalDevice4444FormatsFeaturesEXT` structure.

Differences Relative to `VK_EXT_extended_dynamic_state`

: All dynamic state enumerants and commands defined by [`VK_EXT_extended_dynamic_state`](extensions.md#VK_EXT_extended_dynamic_state) are required in Vulkan 1.3. There are no members in the [VkPhysicalDeviceVulkan13Features](../chapters/features.md#VkPhysicalDeviceVulkan13Features) structure corresponding to the `VkPhysicalDeviceExtendedDynamicStateFeaturesEXT` structure.

Differences Relative to `VK_EXT_extended_dynamic_state2`

: The optional dynamic state enumerants and commands defined by [`VK_EXT_extended_dynamic_state2`](extensions.md#VK_EXT_extended_dynamic_state2) for patch control points and logic op are not promoted in Vulkan 1.3. There are no members in the [VkPhysicalDeviceVulkan13Features](../chapters/features.md#VkPhysicalDeviceVulkan13Features) structure corresponding to the `VkPhysicalDeviceExtendedDynamicState2FeaturesEXT` structure.

Differences Relative to `VK_EXT_texel_buffer_alignment`

: The more specific alignment requirements defined by [VkPhysicalDeviceTexelBufferAlignmentProperties](../chapters/limits.md#VkPhysicalDeviceTexelBufferAlignmentProperties) are required in Vulkan 1.3. There are no members in the [VkPhysicalDeviceVulkan13Features](../chapters/features.md#VkPhysicalDeviceVulkan13Features) structure corresponding to the `VkPhysicalDeviceTexelBufferAlignmentFeaturesEXT` structure. The `texelBufferAlignment` feature is enabled if using a Vulkan 1.3 instance.

Differences Relative to `VK_EXT_texture_compression_astc_hdr`

: If the [`VK_EXT_texture_compression_astc_hdr`](extensions.md#VK_EXT_texture_compression_astc_hdr) extension is not supported, support for all formats defined by it are optional in Vulkan 1.3. The [`textureCompressionASTC_HDR`](../chapters/features.md#features-textureCompressionASTC_HDR) member of [VkPhysicalDeviceVulkan13Features](../chapters/features.md#VkPhysicalDeviceVulkan13Features) indicates whether a Vulkan 1.3 implementation supports these formats.

Differences Relative to `VK_EXT_ycbcr_2plane_444_formats`

: If the [`VK_EXT_ycbcr_2plane_444_formats`](extensions.md#VK_EXT_ycbcr_2plane_444_formats) extension is not supported, support for all formats defined by it are optional in Vulkan 1.3. There are no members in the [VkPhysicalDeviceVulkan13Features](../chapters/features.md#VkPhysicalDeviceVulkan13Features) structure corresponding to the `VkPhysicalDeviceYcbcr2Plane444FormatsFeaturesEXT` structure.

Additional Vulkan 1.3 Feature Support

: In addition to the promoted extensions described above, Vulkan 1.3 added required support for:

  - SPIR-V version 1.6

    - SPIR-V 1.6 deprecates (but does not remove) the `WorkgroupSize` decoration.

  - The [`bufferDeviceAddress`](../chapters/features.md#features-bufferDeviceAddress) feature which indicates support for accessing memory in shaders as storage buffers via [vkGetBufferDeviceAddress](../chapters/resources.md#vkGetBufferDeviceAddress).

  - The [`vulkanMemoryModel`](../chapters/features.md#features-vulkanMemoryModel) and [`vulkanMemoryModelDeviceScope`](../chapters/features.md#features-vulkanMemoryModelDeviceScope) features, which indicate support for the corresponding Vulkan Memory Model capabilities.

  - The [`maxInlineUniformTotalSize`](../chapters/devsandqueues.md#limits-maxInlineUniformTotalSize) limit is added to provide the total size of all inline uniform block bindings in a pipeline layout.

### New Macros {#_new_macros_2}

- [VK_API_VERSION_1_3](../chapters/extensions.md#VK_API_VERSION_1_3)

### New Base Types {#_new_base_types}

- `VkFlags64`

### New Object Types {#_new_object_types}

- [VkPrivateDataSlot](../chapters/private_data.md#VkPrivateDataSlot)

### New Commands {#_new_commands_2}

- [vkCmdBeginRendering](../chapters/renderpass.md#vkCmdBeginRendering)

- [vkCmdBindVertexBuffers2](../chapters/fxvertex.md#vkCmdBindVertexBuffers2)

- [vkCmdBlitImage2](../chapters/copies.md#vkCmdBlitImage2)

- [vkCmdCopyBuffer2](../chapters/copies.md#vkCmdCopyBuffer2)

- [vkCmdCopyBufferToImage2](../chapters/copies.md#vkCmdCopyBufferToImage2)

- [vkCmdCopyImage2](../chapters/copies.md#vkCmdCopyImage2)

- [vkCmdCopyImageToBuffer2](../chapters/copies.md#vkCmdCopyImageToBuffer2)

- [vkCmdEndRendering](../chapters/renderpass.md#vkCmdEndRendering)

- [vkCmdPipelineBarrier2](../chapters/synchronization.md#vkCmdPipelineBarrier2)

- [vkCmdResetEvent2](../chapters/synchronization.md#vkCmdResetEvent2)

- [vkCmdResolveImage2](../chapters/copies.md#vkCmdResolveImage2)

- [vkCmdSetCullMode](../chapters/primsrast.md#vkCmdSetCullMode)

- [vkCmdSetDepthBiasEnable](../chapters/primsrast.md#vkCmdSetDepthBiasEnable)

- [vkCmdSetDepthBoundsTestEnable](../chapters/fragops.md#vkCmdSetDepthBoundsTestEnable)

- [vkCmdSetDepthCompareOp](../chapters/fragops.md#vkCmdSetDepthCompareOp)

- [vkCmdSetDepthTestEnable](../chapters/fragops.md#vkCmdSetDepthTestEnable)

- [vkCmdSetDepthWriteEnable](../chapters/fragops.md#vkCmdSetDepthWriteEnable)

- [vkCmdSetEvent2](../chapters/synchronization.md#vkCmdSetEvent2)

- [vkCmdSetFrontFace](../chapters/primsrast.md#vkCmdSetFrontFace)

- [vkCmdSetPrimitiveRestartEnable](../chapters/drawing.md#vkCmdSetPrimitiveRestartEnable)

- [vkCmdSetPrimitiveTopology](../chapters/drawing.md#vkCmdSetPrimitiveTopology)

- [vkCmdSetRasterizerDiscardEnable](../chapters/primsrast.md#vkCmdSetRasterizerDiscardEnable)

- [vkCmdSetScissorWithCount](../chapters/vertexpostproc.md#vkCmdSetScissorWithCount)

- [vkCmdSetStencilOp](../chapters/fragops.md#vkCmdSetStencilOp)

- [vkCmdSetStencilTestEnable](../chapters/fragops.md#vkCmdSetStencilTestEnable)

- [vkCmdSetViewportWithCount](../chapters/vertexpostproc.md#vkCmdSetViewportWithCount)

- [vkCmdWaitEvents2](../chapters/synchronization.md#vkCmdWaitEvents2)

- [vkCmdWriteTimestamp2](../chapters/queries.md#vkCmdWriteTimestamp2)

- [vkCreatePrivateDataSlot](../chapters/private_data.md#vkCreatePrivateDataSlot)

- [vkDestroyPrivateDataSlot](../chapters/private_data.md#vkDestroyPrivateDataSlot)

- [vkGetDeviceBufferMemoryRequirements](../chapters/resources.md#vkGetDeviceBufferMemoryRequirements)

- [vkGetDeviceImageMemoryRequirements](../chapters/resources.md#vkGetDeviceImageMemoryRequirements)

- [vkGetDeviceImageSparseMemoryRequirements](../chapters/sparsemem.md#vkGetDeviceImageSparseMemoryRequirements)

- [vkGetPhysicalDeviceToolProperties](../chapters/debugging.md#vkGetPhysicalDeviceToolProperties)

- [vkGetPrivateData](../chapters/private_data.md#vkGetPrivateData)

- [vkQueueSubmit2](../chapters/cmdbuffers.md#vkQueueSubmit2)

- [vkSetPrivateData](../chapters/private_data.md#vkSetPrivateData)

### New Structures {#_new_structures_2}

- [VkBlitImageInfo2](../chapters/copies.md#VkBlitImageInfo2)

- [VkBufferCopy2](../chapters/copies.md#VkBufferCopy2)

- [VkBufferImageCopy2](../chapters/copies.md#VkBufferImageCopy2)

- [VkBufferMemoryBarrier2](../chapters/synchronization.md#VkBufferMemoryBarrier2)

- [VkCommandBufferSubmitInfo](../chapters/cmdbuffers.md#VkCommandBufferSubmitInfo)

- [VkCopyBufferInfo2](../chapters/copies.md#VkCopyBufferInfo2)

- [VkCopyBufferToImageInfo2](../chapters/copies.md#VkCopyBufferToImageInfo2)

- [VkCopyImageInfo2](../chapters/copies.md#VkCopyImageInfo2)

- [VkCopyImageToBufferInfo2](../chapters/copies.md#VkCopyImageToBufferInfo2)

- [VkDependencyInfo](../chapters/synchronization.md#VkDependencyInfo)

- [VkDeviceBufferMemoryRequirements](../chapters/resources.md#VkDeviceBufferMemoryRequirements)

- [VkDeviceImageMemoryRequirements](../chapters/resources.md#VkDeviceImageMemoryRequirements)

- [VkImageBlit2](../chapters/copies.md#VkImageBlit2)

- [VkImageCopy2](../chapters/copies.md#VkImageCopy2)

- [VkImageMemoryBarrier2](../chapters/synchronization.md#VkImageMemoryBarrier2)

- [VkImageResolve2](../chapters/copies.md#VkImageResolve2)

- [VkPhysicalDeviceToolProperties](../chapters/debugging.md#VkPhysicalDeviceToolProperties)

- [VkPipelineCreationFeedback](../chapters/pipelines.md#VkPipelineCreationFeedback)

- [VkPrivateDataSlotCreateInfo](../chapters/private_data.md#VkPrivateDataSlotCreateInfo)

- [VkRenderingAttachmentInfo](../chapters/renderpass.md#VkRenderingAttachmentInfo)

- [VkRenderingInfo](../chapters/renderpass.md#VkRenderingInfo)

- [VkResolveImageInfo2](../chapters/copies.md#VkResolveImageInfo2)

- [VkSemaphoreSubmitInfo](../chapters/cmdbuffers.md#VkSemaphoreSubmitInfo)

- [VkSubmitInfo2](../chapters/cmdbuffers.md#VkSubmitInfo2)

- Extending [VkCommandBufferInheritanceInfo](../chapters/cmdbuffers.md#VkCommandBufferInheritanceInfo):

  - [VkCommandBufferInheritanceRenderingInfo](../chapters/cmdbuffers.md#VkCommandBufferInheritanceRenderingInfo)

- Extending [VkDescriptorPoolCreateInfo](../chapters/descriptorsets.md#VkDescriptorPoolCreateInfo):

  - [VkDescriptorPoolInlineUniformBlockCreateInfo](../chapters/descriptorsets.md#VkDescriptorPoolInlineUniformBlockCreateInfo)

- Extending [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo):

  - [VkDevicePrivateDataCreateInfo](../chapters/devsandqueues.md#VkDevicePrivateDataCreateInfo)

- Extending [VkFormatProperties2](../chapters/formats.md#VkFormatProperties2):

  - [VkFormatProperties3](../chapters/formats.md#VkFormatProperties3)

- Extending [VkGraphicsPipelineCreateInfo](../chapters/pipelines.md#VkGraphicsPipelineCreateInfo):

  - [VkPipelineRenderingCreateInfo](../chapters/pipelines.md#VkPipelineRenderingCreateInfo)

- Extending [VkGraphicsPipelineCreateInfo](../chapters/pipelines.md#VkGraphicsPipelineCreateInfo), [VkComputePipelineCreateInfo](../chapters/pipelines.md#VkComputePipelineCreateInfo), [VkRayTracingPipelineCreateInfoNV](../chapters/pipelines.md#VkRayTracingPipelineCreateInfoNV), [VkRayTracingPipelineCreateInfoKHR](../chapters/pipelines.md#VkRayTracingPipelineCreateInfoKHR), [VkExecutionGraphPipelineCreateInfoAMDX](../chapters/executiongraphs.md#VkExecutionGraphPipelineCreateInfoAMDX), [VkDataGraphPipelineCreateInfoARM](../chapters/VK_ARM_data_graph/graphs.md#VkDataGraphPipelineCreateInfoARM):

  - [VkPipelineCreationFeedbackCreateInfo](../chapters/pipelines.md#VkPipelineCreationFeedbackCreateInfo)

- Extending [VkPhysicalDeviceFeatures2](../chapters/features.md#VkPhysicalDeviceFeatures2), [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo):

  - [VkPhysicalDeviceDynamicRenderingFeatures](../chapters/features.md#VkPhysicalDeviceDynamicRenderingFeatures)

  - [VkPhysicalDeviceImageRobustnessFeatures](../chapters/features.md#VkPhysicalDeviceImageRobustnessFeatures)

  - [VkPhysicalDeviceInlineUniformBlockFeatures](../chapters/features.md#VkPhysicalDeviceInlineUniformBlockFeatures)

  - [VkPhysicalDeviceMaintenance4Features](../chapters/features.md#VkPhysicalDeviceMaintenance4Features)

  - [VkPhysicalDevicePipelineCreationCacheControlFeatures](../chapters/features.md#VkPhysicalDevicePipelineCreationCacheControlFeatures)

  - [VkPhysicalDevicePrivateDataFeatures](../chapters/features.md#VkPhysicalDevicePrivateDataFeatures)

  - [VkPhysicalDeviceShaderDemoteToHelperInvocationFeatures](../chapters/features.md#VkPhysicalDeviceShaderDemoteToHelperInvocationFeatures)

  - [VkPhysicalDeviceShaderIntegerDotProductFeatures](../chapters/features.md#VkPhysicalDeviceShaderIntegerDotProductFeatures)

  - [VkPhysicalDeviceShaderTerminateInvocationFeatures](../chapters/features.md#VkPhysicalDeviceShaderTerminateInvocationFeatures)

  - [VkPhysicalDeviceSubgroupSizeControlFeatures](../chapters/features.md#VkPhysicalDeviceSubgroupSizeControlFeatures)

  - [VkPhysicalDeviceSynchronization2Features](../chapters/features.md#VkPhysicalDeviceSynchronization2Features)

  - [VkPhysicalDeviceTextureCompressionASTCHDRFeatures](../chapters/features.md#VkPhysicalDeviceTextureCompressionASTCHDRFeatures)

  - [VkPhysicalDeviceVulkan13Features](../chapters/features.md#VkPhysicalDeviceVulkan13Features)

  - [VkPhysicalDeviceZeroInitializeWorkgroupMemoryFeatures](../chapters/features.md#VkPhysicalDeviceZeroInitializeWorkgroupMemoryFeatures)

- Extending [VkPhysicalDeviceProperties2](../chapters/devsandqueues.md#VkPhysicalDeviceProperties2):

  - [VkPhysicalDeviceInlineUniformBlockProperties](../chapters/limits.md#VkPhysicalDeviceInlineUniformBlockProperties)

  - [VkPhysicalDeviceMaintenance4Properties](../chapters/limits.md#VkPhysicalDeviceMaintenance4Properties)

  - [VkPhysicalDeviceShaderIntegerDotProductProperties](../chapters/devsandqueues.md#VkPhysicalDeviceShaderIntegerDotProductProperties)

  - [VkPhysicalDeviceSubgroupSizeControlProperties](../chapters/limits.md#VkPhysicalDeviceSubgroupSizeControlProperties)

  - [VkPhysicalDeviceTexelBufferAlignmentProperties](../chapters/limits.md#VkPhysicalDeviceTexelBufferAlignmentProperties)

  - [VkPhysicalDeviceVulkan13Properties](../chapters/devsandqueues.md#VkPhysicalDeviceVulkan13Properties)

- Extending [VkPipelineShaderStageCreateInfo](../chapters/pipelines.md#VkPipelineShaderStageCreateInfo), [VkShaderCreateInfoEXT](../chapters/shaders.md#VkShaderCreateInfoEXT):

  - [VkPipelineShaderStageRequiredSubgroupSizeCreateInfo](../chapters/pipelines.md#VkPipelineShaderStageRequiredSubgroupSizeCreateInfo)

- Extending [VkSubpassDependency2](../chapters/renderpass.md#VkSubpassDependency2):

  - [VkMemoryBarrier2](../chapters/synchronization.md#VkMemoryBarrier2)

- Extending [VkWriteDescriptorSet](../chapters/descriptorsets.md#VkWriteDescriptorSet):

  - [VkWriteDescriptorSetInlineUniformBlock](../chapters/descriptorsets.md#VkWriteDescriptorSetInlineUniformBlock)

### New Enums {#_new_enums_2}

- [VkAccessFlagBits2](../chapters/synchronization.md#VkAccessFlagBits2)

- [VkFormatFeatureFlagBits2](../chapters/formats.md#VkFormatFeatureFlagBits2)

- [VkPipelineCreationFeedbackFlagBits](../chapters/pipelines.md#VkPipelineCreationFeedbackFlagBits)

- [VkPipelineStageFlagBits2](../chapters/synchronization.md#VkPipelineStageFlagBits2)

- [VkPrivateDataSlotCreateFlagBits](../chapters/private_data.md#VkPrivateDataSlotCreateFlagBits)

- [VkRenderingFlagBits](../chapters/renderpass.md#VkRenderingFlagBits)

- [VkSubmitFlagBits](../chapters/cmdbuffers.md#VkSubmitFlagBits)

- [VkToolPurposeFlagBits](../chapters/debugging.md#VkToolPurposeFlagBits)

### New Bitmasks {#_new_bitmasks_2}

- [VkAccessFlags2](../chapters/synchronization.md#VkAccessFlags2)

- [VkFormatFeatureFlags2](../chapters/formats.md#VkFormatFeatureFlags2)

- [VkPipelineCreationFeedbackFlags](../chapters/pipelines.md#VkPipelineCreationFeedbackFlags)

- [VkPipelineStageFlags2](../chapters/synchronization.md#VkPipelineStageFlags2)

- [VkPrivateDataSlotCreateFlags](../chapters/private_data.md#VkPrivateDataSlotCreateFlags)

- [VkRenderingFlags](../chapters/renderpass.md#VkRenderingFlags)

- [VkSubmitFlags](../chapters/cmdbuffers.md#VkSubmitFlags)

- [VkToolPurposeFlags](../chapters/debugging.md#VkToolPurposeFlags)

### New Enum Constants {#_new_enum_constants_2}

- Extending [VkAccessFlagBits](../chapters/synchronization.md#VkAccessFlagBits):

  - [VK_ACCESS_NONE](../chapters/synchronization.md#VkAccessFlagBits)

- Extending [VkAttachmentStoreOp](../chapters/renderpass.md#VkAttachmentStoreOp):

  - [VK_ATTACHMENT_STORE_OP_NONE](../chapters/renderpass.md#VkAttachmentStoreOp)

- Extending [VkDescriptorType](../chapters/descriptors.md#VkDescriptorType):

  - [VK_DESCRIPTOR_TYPE_INLINE_UNIFORM_BLOCK](../chapters/descriptors.md#VkDescriptorType)

- Extending [VkDynamicState](../chapters/pipelines.md#VkDynamicState):

  - [VK_DYNAMIC_STATE_CULL_MODE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_DEPTH_BIAS_ENABLE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_DEPTH_BOUNDS_TEST_ENABLE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_DEPTH_COMPARE_OP](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_DEPTH_TEST_ENABLE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_DEPTH_WRITE_ENABLE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_FRONT_FACE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_PRIMITIVE_RESTART_ENABLE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_PRIMITIVE_TOPOLOGY](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_RASTERIZER_DISCARD_ENABLE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_SCISSOR_WITH_COUNT](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_STENCIL_OP](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_STENCIL_TEST_ENABLE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_VERTEX_INPUT_BINDING_STRIDE](../chapters/pipelines.md#VkDynamicState)

  - [VK_DYNAMIC_STATE_VIEWPORT_WITH_COUNT](../chapters/pipelines.md#VkDynamicState)

- Extending [VkEventCreateFlagBits](../chapters/synchronization.md#VkEventCreateFlagBits):

  - [VK_EVENT_CREATE_DEVICE_ONLY_BIT](../chapters/synchronization.md#VkEventCreateFlagBits)

- Extending [VkFormat](../chapters/formats.md#VkFormat):

  - [VK_FORMAT_A4B4G4R4_UNORM_PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_A4R4G4B4_UNORM_PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_10x10_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_10x5_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_10x6_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_10x8_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_12x10_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_12x12_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_4x4_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_5x4_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_5x5_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_6x5_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_6x6_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_8x5_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_8x6_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_ASTC_8x8_SFLOAT_BLOCK](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G10X6_B10X6R10X6_2PLANE_444_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G12X4_B12X4R12X4_2PLANE_444_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G16_B16R16_2PLANE_444_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G8_B8R8_2PLANE_444_UNORM](../chapters/formats.md#VkFormat)

- Extending [VkFormatFeatureFlagBits2](../chapters/formats.md#VkFormatFeatureFlagBits2):

  - [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_FILTER_CUBIC_BIT](../chapters/formats.md#VkFormatFeatureFlagBits2KHR)

- Extending [VkImageAspectFlagBits](../chapters/resources.md#VkImageAspectFlagBits):

  - [VK_IMAGE_ASPECT_NONE](../chapters/resources.md#VkImageAspectFlagBits)

- Extending [VkImageLayout](../chapters/resources.md#VkImageLayout):

  - [VK_IMAGE_LAYOUT_ATTACHMENT_OPTIMAL](../chapters/resources.md#VkImageLayout)

  - [VK_IMAGE_LAYOUT_READ_ONLY_OPTIMAL](../chapters/resources.md#VkImageLayout)

- Extending [VkObjectType](../chapters/debugging.md#VkObjectType):

  - [VK_OBJECT_TYPE_PRIVATE_DATA_SLOT](../chapters/debugging.md#VkObjectType)

- Extending [VkPipelineCacheCreateFlagBits](../chapters/pipelines.md#VkPipelineCacheCreateFlagBits):

  - [VK_PIPELINE_CACHE_CREATE_EXTERNALLY_SYNCHRONIZED_BIT](../chapters/pipelines.md#VkPipelineCacheCreateFlagBits)

- Extending [VkPipelineCreateFlagBits](../chapters/pipelines.md#VkPipelineCreateFlagBits):

  - [VK_PIPELINE_CREATE_EARLY_RETURN_ON_FAILURE_BIT](../chapters/pipelines.md#VkPipelineCreateFlagBits)

  - [VK_PIPELINE_CREATE_FAIL_ON_PIPELINE_COMPILE_REQUIRED_BIT](../chapters/pipelines.md#VkPipelineCreateFlagBits)

- Extending [VkPipelineShaderStageCreateFlagBits](../chapters/pipelines.md#VkPipelineShaderStageCreateFlagBits):

  - [VK_PIPELINE_SHADER_STAGE_CREATE_ALLOW_VARYING_SUBGROUP_SIZE_BIT](../chapters/pipelines.md#VkPipelineShaderStageCreateFlagBits)

  - [VK_PIPELINE_SHADER_STAGE_CREATE_REQUIRE_FULL_SUBGROUPS_BIT](../chapters/pipelines.md#VkPipelineShaderStageCreateFlagBits)

- Extending [VkPipelineStageFlagBits](../chapters/synchronization.md#VkPipelineStageFlagBits):

  - [VK_PIPELINE_STAGE_NONE](../chapters/synchronization.md#VkPipelineStageFlagBits)

- Extending [VkResult](../chapters/fundamentals.md#VkResult):

  - [VK_PIPELINE_COMPILE_REQUIRED](../chapters/fundamentals.md#VkResult)

- Extending [VkStructureType](../chapters/fundamentals.md#VkStructureType):

  - [VK_STRUCTURE_TYPE_BLIT_IMAGE_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BUFFER_COPY_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BUFFER_IMAGE_COPY_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_COMMAND_BUFFER_INHERITANCE_RENDERING_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_COMMAND_BUFFER_SUBMIT_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_COPY_BUFFER_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_COPY_BUFFER_TO_IMAGE_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_COPY_IMAGE_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_COPY_IMAGE_TO_BUFFER_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEPENDENCY_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_INLINE_UNIFORM_BLOCK_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_BUFFER_MEMORY_REQUIREMENTS](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_IMAGE_MEMORY_REQUIREMENTS](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_PRIVATE_DATA_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_FORMAT_PROPERTIES_3](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_BLIT_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_COPY_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_RESOLVE_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_MEMORY_BARRIER_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DYNAMIC_RENDERING_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_IMAGE_ROBUSTNESS_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_INLINE_UNIFORM_BLOCK_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_INLINE_UNIFORM_BLOCK_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_4_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_4_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PIPELINE_CREATION_CACHE_CONTROL_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRIVATE_DATA_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_DEMOTE_TO_HELPER_INVOCATION_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_INTEGER_DOT_PRODUCT_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_INTEGER_DOT_PRODUCT_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_TERMINATE_INVOCATION_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SUBGROUP_SIZE_CONTROL_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SYNCHRONIZATION_2_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TEXEL_BUFFER_ALIGNMENT_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TEXTURE_COMPRESSION_ASTC_HDR_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TOOL_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ZERO_INITIALIZE_WORKGROUP_MEMORY_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PIPELINE_CREATION_FEEDBACK_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_REQUIRED_SUBGROUP_SIZE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PRIVATE_DATA_SLOT_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RENDERING_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RESOLVE_IMAGE_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SEMAPHORE_SUBMIT_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SUBMIT_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET_INLINE_UNIFORM_BLOCK](../chapters/fundamentals.md#VkStructureType)

## Vulkan Version 1.2 {#versions-1.2}

Vulkan Version 1.2 [promoted](../chapters/extensions.md#extendingvulkan-compatibility-promotion) a number of key extensions into the core API:

- [VK_KHR_8bit_storage](extensions.md#VK_KHR_8bit_storage)

- [VK_KHR_buffer_device_address](extensions.md#VK_KHR_buffer_device_address)

- [VK_KHR_create_renderpass2](extensions.md#VK_KHR_create_renderpass2)

- [VK_KHR_depth_stencil_resolve](extensions.md#VK_KHR_depth_stencil_resolve)

- [VK_KHR_draw_indirect_count](extensions.md#VK_KHR_draw_indirect_count)

- [VK_KHR_driver_properties](extensions.md#VK_KHR_driver_properties)

- [VK_KHR_image_format_list](extensions.md#VK_KHR_image_format_list)

- [VK_KHR_imageless_framebuffer](extensions.md#VK_KHR_imageless_framebuffer)

- [VK_KHR_sampler_mirror_clamp_to_edge](extensions.md#VK_KHR_sampler_mirror_clamp_to_edge)

- [VK_KHR_separate_depth_stencil_layouts](extensions.md#VK_KHR_separate_depth_stencil_layouts)

- [VK_KHR_shader_atomic_int64](extensions.md#VK_KHR_shader_atomic_int64)

- [VK_KHR_shader_float16_int8](extensions.md#VK_KHR_shader_float16_int8)

- [VK_KHR_shader_float_controls](extensions.md#VK_KHR_shader_float_controls)

- [VK_KHR_shader_subgroup_extended_types](extensions.md#VK_KHR_shader_subgroup_extended_types)

- [VK_KHR_spirv_1_4](extensions.md#VK_KHR_spirv_1_4)

- [VK_KHR_timeline_semaphore](extensions.md#VK_KHR_timeline_semaphore)

- [VK_KHR_uniform_buffer_standard_layout](extensions.md#VK_KHR_uniform_buffer_standard_layout)

- [VK_KHR_vulkan_memory_model](extensions.md#VK_KHR_vulkan_memory_model)

- [VK_EXT_descriptor_indexing](extensions.md#VK_EXT_descriptor_indexing)

- [VK_EXT_host_query_reset](extensions.md#VK_EXT_host_query_reset)

- [VK_EXT_sampler_filter_minmax](extensions.md#VK_EXT_sampler_filter_minmax)

- [VK_EXT_scalar_block_layout](extensions.md#VK_EXT_scalar_block_layout)

- [VK_EXT_separate_stencil_usage](extensions.md#VK_EXT_separate_stencil_usage)

- [VK_EXT_shader_viewport_index_layer](extensions.md#VK_EXT_shader_viewport_index_layer)

All differences in behavior between these extensions and the corresponding Vulkan 1.2 functionality are summarized below.

Differences Relative to `VK_KHR_8bit_storage`

: If the [`VK_KHR_8bit_storage`](extensions.md#VK_KHR_8bit_storage) extension is not supported, support for the SPIR-V [`storageBuffer8BitAccess`](../chapters/features.md#features-storageBuffer8BitAccess) capability in shader modules is optional. Support for this feature is defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`storageBuffer8BitAccess` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_KHR_draw_indirect_count`

: If the [`VK_KHR_draw_indirect_count`](extensions.md#VK_KHR_draw_indirect_count) extension is not supported, support for the commands [vkCmdDrawIndirectCount](../chapters/drawing.md#vkCmdDrawIndirectCount) and [vkCmdDrawIndexedIndirectCount](../chapters/drawing.md#vkCmdDrawIndexedIndirectCount) is optional. Support for this feature is defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`drawIndirectCount` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_KHR_sampler_mirror_clamp_to_edge`

: If the [`VK_KHR_sampler_mirror_clamp_to_edge`](extensions.md#VK_KHR_sampler_mirror_clamp_to_edge) extension is not supported, support for the [VkSamplerAddressMode](../chapters/samplers.md#VkSamplerAddressMode) [VK_SAMPLER_ADDRESS_MODE_MIRROR_CLAMP_TO_EDGE](../chapters/samplers.md#VkSamplerAddressMode) is optional. Support for this feature is defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`samplerMirrorClampToEdge` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_EXT_descriptor_indexing`

: If the [`VK_EXT_descriptor_indexing`](extensions.md#VK_EXT_descriptor_indexing) extension is not supported, support for the [`descriptorIndexing`](../chapters/features.md#features-descriptorIndexing) feature is optional. Support for this feature is defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`descriptorIndexing` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_EXT_scalar_block_layout`

: If the [`VK_EXT_scalar_block_layout`](extensions.md#VK_EXT_scalar_block_layout) extension is not supported, support for the [`scalarBlockLayout`](../chapters/features.md#features-scalarBlockLayout) feature is optional. Support for this feature is defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`scalarBlockLayout` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_EXT_shader_viewport_index_layer`

: The `ShaderViewportIndexLayerEXT` SPIR-V capability was replaced with the `ShaderViewportIndex` and `ShaderLayer` capabilities. Declaring both is equivalent to declaring `ShaderViewportIndexLayerEXT`. If the [`VK_EXT_shader_viewport_index_layer`](extensions.md#VK_EXT_shader_viewport_index_layer) extension is not supported, support for the `ShaderViewportIndexLayerEXT` SPIR-V capability is optional. Support for this feature is defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`shaderOutputViewportIndex` and [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`shaderOutputLayer` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_KHR_buffer_device_address`

: If the [`VK_KHR_buffer_device_address`](extensions.md#VK_KHR_buffer_device_address) extension is not supported, support for the [`bufferDeviceAddress`](../chapters/features.md#features-bufferDeviceAddress) feature is optional. Support for this feature is defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`bufferDeviceAddress` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_KHR_shader_atomic_int64`

: If the [`VK_KHR_shader_atomic_int64`](extensions.md#VK_KHR_shader_atomic_int64) extension is not supported, support for the [`shaderBufferInt64Atomics`](../chapters/features.md#features-shaderBufferInt64Atomics) feature is optional. Support for this feature is defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`shaderBufferInt64Atomics` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_KHR_shader_float16_int8`

: If the [`VK_KHR_shader_float16_int8`](extensions.md#VK_KHR_shader_float16_int8) extension is not supported, support for the [`shaderFloat16`](../chapters/features.md#features-shaderFloat16) and [`shaderInt8`](../chapters/features.md#features-shaderInt8) features is optional. Support for these features are defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`shaderFloat16` and [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`shaderInt8` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_KHR_vulkan_memory_model`

: If the [`VK_KHR_vulkan_memory_model`](extensions.md#VK_KHR_vulkan_memory_model) extension is not supported, support for the [`vulkanMemoryModel`](../chapters/features.md#features-vulkanMemoryModel) feature is optional. Support for this feature is defined by [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)::`vulkanMemoryModel` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Additional Vulkan 1.2 Feature Support

: In addition to the promoted extensions described above, Vulkan 1.2 added support for:

  - SPIR-V version 1.4.

  - SPIR-V version 1.5.

  - The [`samplerMirrorClampToEdge`](../chapters/features.md#features-samplerMirrorClampToEdge) feature which indicates whether the implementation supports the [VK_SAMPLER_ADDRESS_MODE_MIRROR_CLAMP_TO_EDGE](../chapters/samplers.md#VkSamplerAddressMode) sampler address mode.

  - The [`ShaderNonUniform`](spirvenv.md#spirvenv-capabilities-table-ShaderNonUniform) capability in SPIR-V version 1.5.

  - The [`shaderOutputViewportIndex`](../chapters/features.md#features-shaderOutputViewportIndex) feature which indicates that the [`ShaderViewportIndex`](spirvenv.md#spirvenv-capabilities-table-ShaderViewportIndex) capability can be used.

  - The [`shaderOutputLayer`](../chapters/features.md#features-shaderOutputLayer) feature which indicates that the [`ShaderLayer`](spirvenv.md#spirvenv-capabilities-table-ShaderLayer) capability can be used.

  - The [`subgroupBroadcastDynamicId`](../chapters/features.md#features-subgroupBroadcastDynamicId) feature which allows the "Id" operand of `OpGroupNonUniformBroadcast` to be dynamically uniform within a subgroup, and the "Index" operand of `OpGroupNonUniformQuadBroadcast` to be dynamically uniform within a derivative group, in shader modules of version 1.5 or higher.

  - The [`drawIndirectCount`](../chapters/features.md#features-drawIndirectCount) feature which indicates whether the [vkCmdDrawIndirectCount](../chapters/drawing.md#vkCmdDrawIndirectCount) and [vkCmdDrawIndexedIndirectCount](../chapters/drawing.md#vkCmdDrawIndexedIndirectCount) functions can be used.

  - The [`descriptorIndexing`](../chapters/features.md#features-descriptorIndexing) feature which indicates the implementation supports the minimum number of descriptor indexing features as defined in the [Feature Requirements](../chapters/features.md#features-requirements) section.

  - The [`samplerFilterMinmax`](../chapters/features.md#features-samplerFilterMinmax) feature which indicates whether the implementation supports the minimum number of image formats that support the [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](../chapters/formats.md#VkFormatFeatureFlagBits) feature bit as defined by the [`filterMinmaxSingleComponentFormats`](../chapters/limits.md#limits-filterMinmaxSingleComponentFormats-minimum-requirements) property minimum requirements.

  - The [`framebufferIntegerColorSampleCounts`](../chapters/devsandqueues.md#limits-framebufferIntegerColorSampleCounts) limit which indicates the color sample counts that are supported for all framebuffer color attachments with integer formats.

### New Macros {#_new_macros_3}

- [VK_API_VERSION_1_2](../chapters/extensions.md#VK_API_VERSION_1_2)

### New Commands {#_new_commands_3}

- [vkCmdBeginRenderPass2](../chapters/renderpass.md#vkCmdBeginRenderPass2)

- [vkCmdDrawIndexedIndirectCount](../chapters/drawing.md#vkCmdDrawIndexedIndirectCount)

- [vkCmdDrawIndirectCount](../chapters/drawing.md#vkCmdDrawIndirectCount)

- [vkCmdEndRenderPass2](../chapters/renderpass.md#vkCmdEndRenderPass2)

- [vkCmdNextSubpass2](../chapters/renderpass.md#vkCmdNextSubpass2)

- [vkCreateRenderPass2](../chapters/renderpass.md#vkCreateRenderPass2)

- [vkGetBufferDeviceAddress](../chapters/resources.md#vkGetBufferDeviceAddress)

- [vkGetBufferOpaqueCaptureAddress](../chapters/resources.md#vkGetBufferOpaqueCaptureAddress)

- [vkGetDeviceMemoryOpaqueCaptureAddress](../chapters/memory.md#vkGetDeviceMemoryOpaqueCaptureAddress)

- [vkGetSemaphoreCounterValue](../chapters/synchronization.md#vkGetSemaphoreCounterValue)

- [vkResetQueryPool](../chapters/queries.md#vkResetQueryPool)

- [vkSignalSemaphore](../chapters/synchronization.md#vkSignalSemaphore)

- [vkWaitSemaphores](../chapters/synchronization.md#vkWaitSemaphores)

### New Structures {#_new_structures_3}

- [VkAttachmentDescription2](../chapters/renderpass.md#VkAttachmentDescription2)

- [VkAttachmentReference2](../chapters/renderpass.md#VkAttachmentReference2)

- [VkBufferDeviceAddressInfo](../chapters/resources.md#VkBufferDeviceAddressInfo)

- [VkConformanceVersion](../chapters/devsandqueues.md#VkConformanceVersion)

- [VkDeviceMemoryOpaqueCaptureAddressInfo](../chapters/memory.md#VkDeviceMemoryOpaqueCaptureAddressInfo)

- [VkFramebufferAttachmentImageInfo](../chapters/renderpass.md#VkFramebufferAttachmentImageInfo)

- [VkRenderPassCreateInfo2](../chapters/renderpass.md#VkRenderPassCreateInfo2)

- [VkSemaphoreSignalInfo](../chapters/synchronization.md#VkSemaphoreSignalInfo)

- [VkSemaphoreWaitInfo](../chapters/synchronization.md#VkSemaphoreWaitInfo)

- [VkSubpassBeginInfo](../chapters/renderpass.md#VkSubpassBeginInfo)

- [VkSubpassDependency2](../chapters/renderpass.md#VkSubpassDependency2)

- [VkSubpassDescription2](../chapters/renderpass.md#VkSubpassDescription2)

- [VkSubpassEndInfo](../chapters/renderpass.md#VkSubpassEndInfo)

- Extending [VkAttachmentDescription2](../chapters/renderpass.md#VkAttachmentDescription2):

  - [VkAttachmentDescriptionStencilLayout](../chapters/renderpass.md#VkAttachmentDescriptionStencilLayout)

- Extending [VkAttachmentReference2](../chapters/renderpass.md#VkAttachmentReference2):

  - [VkAttachmentReferenceStencilLayout](../chapters/renderpass.md#VkAttachmentReferenceStencilLayout)

- Extending [VkBufferCreateInfo](../chapters/resources.md#VkBufferCreateInfo):

  - [VkBufferOpaqueCaptureAddressCreateInfo](../chapters/resources.md#VkBufferOpaqueCaptureAddressCreateInfo)

- Extending [VkDescriptorSetAllocateInfo](../chapters/descriptorsets.md#VkDescriptorSetAllocateInfo):

  - [VkDescriptorSetVariableDescriptorCountAllocateInfo](../chapters/descriptorsets.md#VkDescriptorSetVariableDescriptorCountAllocateInfo)

- Extending [VkDescriptorSetLayoutCreateInfo](../chapters/descriptorsets.md#VkDescriptorSetLayoutCreateInfo):

  - [VkDescriptorSetLayoutBindingFlagsCreateInfo](../chapters/descriptorsets.md#VkDescriptorSetLayoutBindingFlagsCreateInfo)

- Extending [VkDescriptorSetLayoutSupport](../chapters/descriptorsets.md#VkDescriptorSetLayoutSupport):

  - [VkDescriptorSetVariableDescriptorCountLayoutSupport](../chapters/descriptorsets.md#VkDescriptorSetVariableDescriptorCountLayoutSupport)

- Extending [VkFramebufferCreateInfo](../chapters/renderpass.md#VkFramebufferCreateInfo):

  - [VkFramebufferAttachmentsCreateInfo](../chapters/renderpass.md#VkFramebufferAttachmentsCreateInfo)

- Extending [VkImageCreateInfo](../chapters/resources.md#VkImageCreateInfo), [VkPhysicalDeviceImageFormatInfo2](../chapters/capabilities.md#VkPhysicalDeviceImageFormatInfo2):

  - [VkImageStencilUsageCreateInfo](../chapters/resources.md#VkImageStencilUsageCreateInfo)

- Extending [VkImageCreateInfo](../chapters/resources.md#VkImageCreateInfo), [VkSwapchainCreateInfoKHR](../chapters/VK_KHR_surface/wsi.md#VkSwapchainCreateInfoKHR), [VkPhysicalDeviceImageFormatInfo2](../chapters/capabilities.md#VkPhysicalDeviceImageFormatInfo2):

  - [VkImageFormatListCreateInfo](../chapters/resources.md#VkImageFormatListCreateInfo)

- Extending [VkMemoryAllocateInfo](../chapters/memory.md#VkMemoryAllocateInfo):

  - [VkMemoryOpaqueCaptureAddressAllocateInfo](../chapters/memory.md#VkMemoryOpaqueCaptureAddressAllocateInfo)

- Extending [VkPhysicalDeviceFeatures2](../chapters/features.md#VkPhysicalDeviceFeatures2), [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo):

  - [VkPhysicalDevice8BitStorageFeatures](../chapters/features.md#VkPhysicalDevice8BitStorageFeatures)

  - [VkPhysicalDeviceBufferDeviceAddressFeatures](../chapters/features.md#VkPhysicalDeviceBufferDeviceAddressFeatures)

  - [VkPhysicalDeviceDescriptorIndexingFeatures](../chapters/features.md#VkPhysicalDeviceDescriptorIndexingFeatures)

  - [VkPhysicalDeviceHostQueryResetFeatures](../chapters/features.md#VkPhysicalDeviceHostQueryResetFeatures)

  - [VkPhysicalDeviceImagelessFramebufferFeatures](../chapters/features.md#VkPhysicalDeviceImagelessFramebufferFeatures)

  - [VkPhysicalDeviceScalarBlockLayoutFeatures](../chapters/features.md#VkPhysicalDeviceScalarBlockLayoutFeatures)

  - [VkPhysicalDeviceSeparateDepthStencilLayoutsFeatures](../chapters/features.md#VkPhysicalDeviceSeparateDepthStencilLayoutsFeatures)

  - [VkPhysicalDeviceShaderAtomicInt64Features](../chapters/features.md#VkPhysicalDeviceShaderAtomicInt64Features)

  - [VkPhysicalDeviceShaderFloat16Int8Features](../chapters/features.md#VkPhysicalDeviceShaderFloat16Int8Features)

  - [VkPhysicalDeviceShaderSubgroupExtendedTypesFeatures](../chapters/features.md#VkPhysicalDeviceShaderSubgroupExtendedTypesFeatures)

  - [VkPhysicalDeviceTimelineSemaphoreFeatures](../chapters/features.md#VkPhysicalDeviceTimelineSemaphoreFeatures)

  - [VkPhysicalDeviceUniformBufferStandardLayoutFeatures](../chapters/features.md#VkPhysicalDeviceUniformBufferStandardLayoutFeatures)

  - [VkPhysicalDeviceVulkan11Features](../chapters/features.md#VkPhysicalDeviceVulkan11Features)

  - [VkPhysicalDeviceVulkan12Features](../chapters/features.md#VkPhysicalDeviceVulkan12Features)

  - [VkPhysicalDeviceVulkanMemoryModelFeatures](../chapters/features.md#VkPhysicalDeviceVulkanMemoryModelFeatures)

- Extending [VkPhysicalDeviceProperties2](../chapters/devsandqueues.md#VkPhysicalDeviceProperties2):

  - [VkPhysicalDeviceDepthStencilResolveProperties](../chapters/limits.md#VkPhysicalDeviceDepthStencilResolveProperties)

  - [VkPhysicalDeviceDescriptorIndexingProperties](../chapters/limits.md#VkPhysicalDeviceDescriptorIndexingProperties)

  - [VkPhysicalDeviceDriverProperties](../chapters/devsandqueues.md#VkPhysicalDeviceDriverProperties)

  - [VkPhysicalDeviceFloatControlsProperties](../chapters/limits.md#VkPhysicalDeviceFloatControlsProperties)

  - [VkPhysicalDeviceSamplerFilterMinmaxProperties](../chapters/limits.md#VkPhysicalDeviceSamplerFilterMinmaxProperties)

  - [VkPhysicalDeviceTimelineSemaphoreProperties](../chapters/limits.md#VkPhysicalDeviceTimelineSemaphoreProperties)

  - [VkPhysicalDeviceVulkan11Properties](../chapters/devsandqueues.md#VkPhysicalDeviceVulkan11Properties)

  - [VkPhysicalDeviceVulkan12Properties](../chapters/devsandqueues.md#VkPhysicalDeviceVulkan12Properties)

- Extending [VkRenderPassBeginInfo](../chapters/renderpass.md#VkRenderPassBeginInfo):

  - [VkRenderPassAttachmentBeginInfo](../chapters/renderpass.md#VkRenderPassAttachmentBeginInfo)

- Extending [VkSamplerCreateInfo](../chapters/samplers.md#VkSamplerCreateInfo):

  - [VkSamplerReductionModeCreateInfo](../chapters/samplers.md#VkSamplerReductionModeCreateInfo)

- Extending [VkSemaphoreCreateInfo](../chapters/synchronization.md#VkSemaphoreCreateInfo), [VkPhysicalDeviceExternalSemaphoreInfo](../chapters/capabilities.md#VkPhysicalDeviceExternalSemaphoreInfo):

  - [VkSemaphoreTypeCreateInfo](../chapters/synchronization.md#VkSemaphoreTypeCreateInfo)

- Extending [VkSubmitInfo](../chapters/cmdbuffers.md#VkSubmitInfo), [VkBindSparseInfo](../chapters/sparsemem.md#VkBindSparseInfo):

  - [VkTimelineSemaphoreSubmitInfo](../chapters/cmdbuffers.md#VkTimelineSemaphoreSubmitInfo)

- Extending [VkSubpassDescription2](../chapters/renderpass.md#VkSubpassDescription2):

  - [VkSubpassDescriptionDepthStencilResolve](../chapters/renderpass.md#VkSubpassDescriptionDepthStencilResolve)

### New Enums {#_new_enums_3}

- [VkDescriptorBindingFlagBits](../chapters/descriptorsets.md#VkDescriptorBindingFlagBits)

- [VkDriverId](../chapters/devsandqueues.md#VkDriverId)

- [VkResolveModeFlagBits](../chapters/renderpass.md#VkResolveModeFlagBits)

- [VkSamplerReductionMode](../chapters/samplers.md#VkSamplerReductionMode)

- [VkSemaphoreType](../chapters/synchronization.md#VkSemaphoreType)

- [VkSemaphoreWaitFlagBits](../chapters/synchronization.md#VkSemaphoreWaitFlagBits)

- [VkShaderFloatControlsIndependence](../chapters/limits.md#VkShaderFloatControlsIndependence)

### New Bitmasks {#_new_bitmasks_3}

- [VkDescriptorBindingFlags](../chapters/descriptorsets.md#VkDescriptorBindingFlags)

- [VkResolveModeFlags](../chapters/renderpass.md#VkResolveModeFlags)

- [VkSemaphoreWaitFlags](../chapters/synchronization.md#VkSemaphoreWaitFlags)

### New Enum Constants {#_new_enum_constants_3}

- [VK_MAX_DRIVER_INFO_SIZE](../chapters/devsandqueues.md#VK_MAX_DRIVER_INFO_SIZE)

- [VK_MAX_DRIVER_NAME_SIZE](../chapters/devsandqueues.md#VK_MAX_DRIVER_NAME_SIZE)

- Extending [VkBufferCreateFlagBits](../chapters/resources.md#VkBufferCreateFlagBits):

  - [VK_BUFFER_CREATE_DEVICE_ADDRESS_CAPTURE_REPLAY_BIT](../chapters/resources.md#VkBufferCreateFlagBits)

- Extending [VkBufferUsageFlagBits](../chapters/resources.md#VkBufferUsageFlagBits):

  - [VK_BUFFER_USAGE_SHADER_DEVICE_ADDRESS_BIT](../chapters/resources.md#VkBufferUsageFlagBits)

- Extending [VkDescriptorPoolCreateFlagBits](../chapters/descriptorsets.md#VkDescriptorPoolCreateFlagBits):

  - [VK_DESCRIPTOR_POOL_CREATE_UPDATE_AFTER_BIND_BIT](../chapters/descriptorsets.md#VkDescriptorPoolCreateFlagBits)

- Extending [VkDescriptorSetLayoutCreateFlagBits](../chapters/descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits):

  - [VK_DESCRIPTOR_SET_LAYOUT_CREATE_UPDATE_AFTER_BIND_POOL_BIT](../chapters/descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits)

- Extending [VkFormatFeatureFlagBits](../chapters/formats.md#VkFormatFeatureFlagBits):

  - [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

- Extending [VkFramebufferCreateFlagBits](../chapters/renderpass.md#VkFramebufferCreateFlagBits):

  - [VK_FRAMEBUFFER_CREATE_IMAGELESS_BIT](../chapters/renderpass.md#VkFramebufferCreateFlagBits)

- Extending [VkImageLayout](../chapters/resources.md#VkImageLayout):

  - [VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL](../chapters/resources.md#VkImageLayout)

  - [VK_IMAGE_LAYOUT_DEPTH_READ_ONLY_OPTIMAL](../chapters/resources.md#VkImageLayout)

  - [VK_IMAGE_LAYOUT_STENCIL_ATTACHMENT_OPTIMAL](../chapters/resources.md#VkImageLayout)

  - [VK_IMAGE_LAYOUT_STENCIL_READ_ONLY_OPTIMAL](../chapters/resources.md#VkImageLayout)

- Extending [VkMemoryAllocateFlagBits](../chapters/memory.md#VkMemoryAllocateFlagBits):

  - [VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_BIT](../chapters/memory.md#VkMemoryAllocateFlagBitsKHR)

  - [VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_CAPTURE_REPLAY_BIT](../chapters/memory.md#VkMemoryAllocateFlagBitsKHR)

- Extending [VkResult](../chapters/fundamentals.md#VkResult):

  - [VK_ERROR_FRAGMENTATION](../chapters/fundamentals.md#VkResult)

  - [VK_ERROR_INVALID_OPAQUE_CAPTURE_ADDRESS](../chapters/fundamentals.md#VkResult)

- Extending [VkSamplerAddressMode](../chapters/samplers.md#VkSamplerAddressMode):

  - [VK_SAMPLER_ADDRESS_MODE_MIRROR_CLAMP_TO_EDGE](../chapters/samplers.md#VkSamplerAddressMode)

- Extending [VkStructureType](../chapters/fundamentals.md#VkStructureType):

  - [VK_STRUCTURE_TYPE_ATTACHMENT_DESCRIPTION_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_ATTACHMENT_DESCRIPTION_STENCIL_LAYOUT](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_ATTACHMENT_REFERENCE_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_ATTACHMENT_REFERENCE_STENCIL_LAYOUT](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BUFFER_DEVICE_ADDRESS_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BUFFER_OPAQUE_CAPTURE_ADDRESS_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_BINDING_FLAGS_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DESCRIPTOR_SET_VARIABLE_DESCRIPTOR_COUNT_ALLOCATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DESCRIPTOR_SET_VARIABLE_DESCRIPTOR_COUNT_LAYOUT_SUPPORT](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_MEMORY_OPAQUE_CAPTURE_ADDRESS_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_FRAMEBUFFER_ATTACHMENTS_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_FRAMEBUFFER_ATTACHMENT_IMAGE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_FORMAT_LIST_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_STENCIL_USAGE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_MEMORY_OPAQUE_CAPTURE_ADDRESS_ALLOCATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_8BIT_STORAGE_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_BUFFER_DEVICE_ADDRESS_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DEPTH_STENCIL_RESOLVE_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DESCRIPTOR_INDEXING_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DESCRIPTOR_INDEXING_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DRIVER_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FLOAT_CONTROLS_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_HOST_QUERY_RESET_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_IMAGELESS_FRAMEBUFFER_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SAMPLER_FILTER_MINMAX_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SCALAR_BLOCK_LAYOUT_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SEPARATE_DEPTH_STENCIL_LAYOUTS_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_ATOMIC_INT64_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_FLOAT16_INT8_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_SUBGROUP_EXTENDED_TYPES_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_TIMELINE_SEMAPHORE_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_UNIFORM_BUFFER_STANDARD_LAYOUT_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_1_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_1_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_MEMORY_MODEL_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RENDER_PASS_ATTACHMENT_BEGIN_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SAMPLER_REDUCTION_MODE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SEMAPHORE_SIGNAL_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SEMAPHORE_TYPE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SEMAPHORE_WAIT_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SUBPASS_BEGIN_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SUBPASS_DEPENDENCY_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SUBPASS_DESCRIPTION_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SUBPASS_DESCRIPTION_DEPTH_STENCIL_RESOLVE](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SUBPASS_END_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_TIMELINE_SEMAPHORE_SUBMIT_INFO](../chapters/fundamentals.md#VkStructureType)

## Vulkan Version 1.1 {#versions-1.1}

Vulkan Version 1.1 [promoted](../chapters/extensions.md#extendingvulkan-compatibility-promotion) a number of key extensions into the core API:

- [VK_KHR_16bit_storage](extensions.md#VK_KHR_16bit_storage)

- [VK_KHR_bind_memory2](extensions.md#VK_KHR_bind_memory2)

- [VK_KHR_dedicated_allocation](extensions.md#VK_KHR_dedicated_allocation)

- [VK_KHR_descriptor_update_template](extensions.md#VK_KHR_descriptor_update_template)

- [VK_KHR_device_group](extensions.md#VK_KHR_device_group)

- [VK_KHR_device_group_creation](extensions.md#VK_KHR_device_group_creation)

- [VK_KHR_external_fence](extensions.md#VK_KHR_external_fence)

- [VK_KHR_external_fence_capabilities](extensions.md#VK_KHR_external_fence_capabilities)

- [VK_KHR_external_memory](extensions.md#VK_KHR_external_memory)

- [VK_KHR_external_memory_capabilities](extensions.md#VK_KHR_external_memory_capabilities)

- [VK_KHR_external_semaphore](extensions.md#VK_KHR_external_semaphore)

- [VK_KHR_external_semaphore_capabilities](extensions.md#VK_KHR_external_semaphore_capabilities)

- [VK_KHR_get_memory_requirements2](extensions.md#VK_KHR_get_memory_requirements2)

- [VK_KHR_get_physical_device_properties2](extensions.md#VK_KHR_get_physical_device_properties2)

- [VK_KHR_maintenance1](extensions.md#VK_KHR_maintenance1)

- [VK_KHR_maintenance2](extensions.md#VK_KHR_maintenance2)

- [VK_KHR_maintenance3](extensions.md#VK_KHR_maintenance3)

- [VK_KHR_multiview](extensions.md#VK_KHR_multiview)

- [VK_KHR_relaxed_block_layout](extensions.md#VK_KHR_relaxed_block_layout)

- [VK_KHR_sampler_ycbcr_conversion](extensions.md#VK_KHR_sampler_ycbcr_conversion)

- [VK_KHR_shader_draw_parameters](extensions.md#VK_KHR_shader_draw_parameters)

- [VK_KHR_storage_buffer_storage_class](extensions.md#VK_KHR_storage_buffer_storage_class)

- [VK_KHR_variable_pointers](extensions.md#VK_KHR_variable_pointers)

All differences in behavior between these extensions and the corresponding Vulkan 1.1 functionality are summarized below.

Differences Relative to `VK_KHR_16bit_storage`

: If the [`VK_KHR_16bit_storage`](extensions.md#VK_KHR_16bit_storage) extension is not supported, support for the [`storageBuffer16BitAccess`](../chapters/features.md#features-storageBuffer16BitAccess) feature is optional. Support for this feature is defined by [VkPhysicalDevice16BitStorageFeatures](../chapters/features.md#VkPhysicalDevice16BitStorageFeatures)::`storageBuffer16BitAccess` or [VkPhysicalDeviceVulkan11Features](../chapters/features.md#VkPhysicalDeviceVulkan11Features)::`storageBuffer16BitAccess` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_KHR_sampler_ycbcr_conversion`

: If the [`VK_KHR_sampler_ycbcr_conversion`](extensions.md#VK_KHR_sampler_ycbcr_conversion) extension is not supported, support for the [`samplerYcbcrConversion`](../chapters/features.md#features-samplerYcbcrConversion) feature is optional. Support for this feature is defined by [VkPhysicalDeviceSamplerYcbcrConversionFeatures](../chapters/features.md#VkPhysicalDeviceSamplerYcbcrConversionFeatures)::`samplerYcbcrConversion` or [VkPhysicalDeviceVulkan11Features](../chapters/features.md#VkPhysicalDeviceVulkan11Features)::`samplerYcbcrConversion` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_KHR_shader_draw_parameters`

: If the [`VK_KHR_shader_draw_parameters`](extensions.md#VK_KHR_shader_draw_parameters) extension is not supported, support for the [`SPV_KHR_shader_draw_parameters`](https://github.khronos.org/SPIRV-Registry/extensions/KHR/SPV_KHR_shader_draw_parameters.html) SPIR-V extension is optional. Support for this feature is defined by [VkPhysicalDeviceShaderDrawParametersFeatures](../chapters/features.md#VkPhysicalDeviceShaderDrawParametersFeatures)::`shaderDrawParameters` or [VkPhysicalDeviceVulkan11Features](../chapters/features.md#VkPhysicalDeviceVulkan11Features)::`shaderDrawParameters` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Differences Relative to `VK_KHR_variable_pointers`

: If the [`VK_KHR_variable_pointers`](extensions.md#VK_KHR_variable_pointers) extension is not supported, support for the [`variablePointersStorageBuffer`](../chapters/features.md#features-variablePointersStorageBuffer) feature is optional. Support for this feature is defined by [VkPhysicalDeviceVariablePointersFeatures](../chapters/features.md#VkPhysicalDeviceVariablePointersFeatures)::`variablePointersStorageBuffer` or [VkPhysicalDeviceVulkan11Features](../chapters/features.md#VkPhysicalDeviceVulkan11Features)::`variablePointersStorageBuffer` when queried via [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2).

Additional Vulkan 1.1 Feature Support

: In addition to the promoted extensions described above, Vulkan 1.1 added support for:

  - SPIR-V version 1.1

  - SPIR-V version 1.2

  - SPIR-V version 1.3

  - The [group operations](../chapters/shaders.md#shaders-group-operations) and [subgroup scope](../chapters/shaders.md#shaders-scope-subgroup).

  - The [protected memory](../chapters/memory.md#memory-protected-memory) feature.

  - A new command to enumerate the instance version: [vkEnumerateInstanceVersion](../chapters/initialization.md#vkEnumerateInstanceVersion).

  - The [VkPhysicalDeviceShaderDrawParametersFeatures](../chapters/features.md#VkPhysicalDeviceShaderDrawParametersFeatures) feature query structure (where the [`VK_KHR_shader_draw_parameters`](extensions.md#VK_KHR_shader_draw_parameters) extension did not have one).

### New Macros {#_new_macros_4}

- [VK_API_VERSION_1_1](../chapters/extensions.md#VK_API_VERSION_1_1)

### New Object Types {#_new_object_types_2}

- [VkDescriptorUpdateTemplate](../chapters/descriptorsets.md#VkDescriptorUpdateTemplate)

- [VkSamplerYcbcrConversion](../chapters/samplers.md#VkSamplerYcbcrConversion)

### New Commands {#_new_commands_4}

- [vkBindBufferMemory2](../chapters/resources.md#vkBindBufferMemory2)

- [vkBindImageMemory2](../chapters/resources.md#vkBindImageMemory2)

- [vkCmdDispatchBase](../chapters/dispatch.md#vkCmdDispatchBase)

- [vkCmdSetDeviceMask](../chapters/cmdbuffers.md#vkCmdSetDeviceMask)

- [vkCreateDescriptorUpdateTemplate](../chapters/descriptorsets.md#vkCreateDescriptorUpdateTemplate)

- [vkCreateSamplerYcbcrConversion](../chapters/samplers.md#vkCreateSamplerYcbcrConversion)

- [vkDestroyDescriptorUpdateTemplate](../chapters/descriptorsets.md#vkDestroyDescriptorUpdateTemplate)

- [vkDestroySamplerYcbcrConversion](../chapters/samplers.md#vkDestroySamplerYcbcrConversion)

- [vkEnumerateInstanceVersion](../chapters/initialization.md#vkEnumerateInstanceVersion)

- [vkEnumeratePhysicalDeviceGroups](../chapters/devsandqueues.md#vkEnumeratePhysicalDeviceGroups)

- [vkGetBufferMemoryRequirements2](../chapters/resources.md#vkGetBufferMemoryRequirements2)

- [vkGetDescriptorSetLayoutSupport](../chapters/descriptorsets.md#vkGetDescriptorSetLayoutSupport)

- [vkGetDeviceGroupPeerMemoryFeatures](../chapters/memory.md#vkGetDeviceGroupPeerMemoryFeatures)

- [vkGetDeviceQueue2](../chapters/devsandqueues.md#vkGetDeviceQueue2)

- [vkGetImageMemoryRequirements2](../chapters/resources.md#vkGetImageMemoryRequirements2)

- [vkGetImageSparseMemoryRequirements2](../chapters/sparsemem.md#vkGetImageSparseMemoryRequirements2)

- [vkGetPhysicalDeviceExternalBufferProperties](../chapters/capabilities.md#vkGetPhysicalDeviceExternalBufferProperties)

- [vkGetPhysicalDeviceExternalFenceProperties](../chapters/capabilities.md#vkGetPhysicalDeviceExternalFenceProperties)

- [vkGetPhysicalDeviceExternalSemaphoreProperties](../chapters/capabilities.md#vkGetPhysicalDeviceExternalSemaphoreProperties)

- [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2)

- [vkGetPhysicalDeviceFormatProperties2](../chapters/formats.md#vkGetPhysicalDeviceFormatProperties2)

- [vkGetPhysicalDeviceImageFormatProperties2](../chapters/capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- [vkGetPhysicalDeviceMemoryProperties2](../chapters/memory.md#vkGetPhysicalDeviceMemoryProperties2)

- [vkGetPhysicalDeviceProperties2](../chapters/devsandqueues.md#vkGetPhysicalDeviceProperties2)

- [vkGetPhysicalDeviceQueueFamilyProperties2](../chapters/devsandqueues.md#vkGetPhysicalDeviceQueueFamilyProperties2)

- [vkGetPhysicalDeviceSparseImageFormatProperties2](../chapters/sparsemem.md#vkGetPhysicalDeviceSparseImageFormatProperties2)

- [vkTrimCommandPool](../chapters/cmdbuffers.md#vkTrimCommandPool)

- [vkUpdateDescriptorSetWithTemplate](../chapters/descriptorsets.md#vkUpdateDescriptorSetWithTemplate)

### New Structures {#_new_structures_4}

- [VkBindBufferMemoryInfo](../chapters/resources.md#VkBindBufferMemoryInfo)

- [VkBindImageMemoryInfo](../chapters/resources.md#VkBindImageMemoryInfo)

- [VkBufferMemoryRequirementsInfo2](../chapters/resources.md#VkBufferMemoryRequirementsInfo2)

- [VkDescriptorSetLayoutSupport](../chapters/descriptorsets.md#VkDescriptorSetLayoutSupport)

- [VkDescriptorUpdateTemplateCreateInfo](../chapters/descriptorsets.md#VkDescriptorUpdateTemplateCreateInfo)

- [VkDescriptorUpdateTemplateEntry](../chapters/descriptorsets.md#VkDescriptorUpdateTemplateEntry)

- [VkDeviceQueueInfo2](../chapters/devsandqueues.md#VkDeviceQueueInfo2)

- [VkExternalBufferProperties](../chapters/capabilities.md#VkExternalBufferProperties)

- [VkExternalFenceProperties](../chapters/capabilities.md#VkExternalFenceProperties)

- [VkExternalMemoryProperties](../chapters/capabilities.md#VkExternalMemoryProperties)

- [VkExternalSemaphoreProperties](../chapters/capabilities.md#VkExternalSemaphoreProperties)

- [VkFormatProperties2](../chapters/formats.md#VkFormatProperties2)

- [VkImageFormatProperties2](../chapters/capabilities.md#VkImageFormatProperties2)

- [VkImageMemoryRequirementsInfo2](../chapters/resources.md#VkImageMemoryRequirementsInfo2)

- [VkImageSparseMemoryRequirementsInfo2](../chapters/sparsemem.md#VkImageSparseMemoryRequirementsInfo2)

- [VkInputAttachmentAspectReference](../chapters/renderpass.md#VkInputAttachmentAspectReference)

- [VkMemoryRequirements2](../chapters/resources.md#VkMemoryRequirements2)

- [VkPhysicalDeviceExternalBufferInfo](../chapters/capabilities.md#VkPhysicalDeviceExternalBufferInfo)

- [VkPhysicalDeviceExternalFenceInfo](../chapters/capabilities.md#VkPhysicalDeviceExternalFenceInfo)

- [VkPhysicalDeviceExternalSemaphoreInfo](../chapters/capabilities.md#VkPhysicalDeviceExternalSemaphoreInfo)

- [VkPhysicalDeviceGroupProperties](../chapters/devsandqueues.md#VkPhysicalDeviceGroupProperties)

- [VkPhysicalDeviceImageFormatInfo2](../chapters/capabilities.md#VkPhysicalDeviceImageFormatInfo2)

- [VkPhysicalDeviceMemoryProperties2](../chapters/memory.md#VkPhysicalDeviceMemoryProperties2)

- [VkPhysicalDeviceProperties2](../chapters/devsandqueues.md#VkPhysicalDeviceProperties2)

- [VkPhysicalDeviceSparseImageFormatInfo2](../chapters/sparsemem.md#VkPhysicalDeviceSparseImageFormatInfo2)

- [VkQueueFamilyProperties2](../chapters/devsandqueues.md#VkQueueFamilyProperties2)

- [VkSamplerYcbcrConversionCreateInfo](../chapters/samplers.md#VkSamplerYcbcrConversionCreateInfo)

- [VkSparseImageFormatProperties2](../chapters/sparsemem.md#VkSparseImageFormatProperties2)

- [VkSparseImageMemoryRequirements2](../chapters/sparsemem.md#VkSparseImageMemoryRequirements2)

- Extending [VkBindBufferMemoryInfo](../chapters/resources.md#VkBindBufferMemoryInfo):

  - [VkBindBufferMemoryDeviceGroupInfo](../chapters/resources.md#VkBindBufferMemoryDeviceGroupInfo)

- Extending [VkBindImageMemoryInfo](../chapters/resources.md#VkBindImageMemoryInfo):

  - [VkBindImageMemoryDeviceGroupInfo](../chapters/resources.md#VkBindImageMemoryDeviceGroupInfo)

  - [VkBindImagePlaneMemoryInfo](../chapters/resources.md#VkBindImagePlaneMemoryInfo)

- Extending [VkBindSparseInfo](../chapters/sparsemem.md#VkBindSparseInfo):

  - [VkDeviceGroupBindSparseInfo](../chapters/sparsemem.md#VkDeviceGroupBindSparseInfo)

- Extending [VkBufferCreateInfo](../chapters/resources.md#VkBufferCreateInfo):

  - [VkExternalMemoryBufferCreateInfo](../chapters/resources.md#VkExternalMemoryBufferCreateInfo)

- Extending [VkCommandBufferBeginInfo](../chapters/cmdbuffers.md#VkCommandBufferBeginInfo):

  - [VkDeviceGroupCommandBufferBeginInfo](../chapters/cmdbuffers.md#VkDeviceGroupCommandBufferBeginInfo)

- Extending [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo):

  - [VkDeviceGroupDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceGroupDeviceCreateInfo)

  - [VkPhysicalDeviceFeatures2](../chapters/features.md#VkPhysicalDeviceFeatures2)

- Extending [VkFenceCreateInfo](../chapters/synchronization.md#VkFenceCreateInfo):

  - [VkExportFenceCreateInfo](../chapters/synchronization.md#VkExportFenceCreateInfo)

- Extending [VkImageCreateInfo](../chapters/resources.md#VkImageCreateInfo):

  - [VkExternalMemoryImageCreateInfo](../chapters/resources.md#VkExternalMemoryImageCreateInfo)

- Extending [VkImageFormatProperties2](../chapters/capabilities.md#VkImageFormatProperties2):

  - [VkExternalImageFormatProperties](../chapters/capabilities.md#VkExternalImageFormatProperties)

  - [VkSamplerYcbcrConversionImageFormatProperties](../chapters/capabilities.md#VkSamplerYcbcrConversionImageFormatProperties)

- Extending [VkImageMemoryRequirementsInfo2](../chapters/resources.md#VkImageMemoryRequirementsInfo2):

  - [VkImagePlaneMemoryRequirementsInfo](../chapters/resources.md#VkImagePlaneMemoryRequirementsInfo)

- Extending [VkImageViewCreateInfo](../chapters/resources.md#VkImageViewCreateInfo):

  - [VkImageViewUsageCreateInfo](../chapters/resources.md#VkImageViewUsageCreateInfo)

- Extending [VkMemoryAllocateInfo](../chapters/memory.md#VkMemoryAllocateInfo):

  - [VkExportMemoryAllocateInfo](../chapters/memory.md#VkExportMemoryAllocateInfo)

  - [VkMemoryAllocateFlagsInfo](../chapters/memory.md#VkMemoryAllocateFlagsInfo)

  - [VkMemoryDedicatedAllocateInfo](../chapters/memory.md#VkMemoryDedicatedAllocateInfo)

- Extending [VkMemoryRequirements2](../chapters/resources.md#VkMemoryRequirements2):

  - [VkMemoryDedicatedRequirements](../chapters/resources.md#VkMemoryDedicatedRequirements)

- Extending [VkPhysicalDeviceFeatures2](../chapters/features.md#VkPhysicalDeviceFeatures2), [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo):

  - [VkPhysicalDevice16BitStorageFeatures](../chapters/features.md#VkPhysicalDevice16BitStorageFeatures)

  - [VkPhysicalDeviceMultiviewFeatures](../chapters/features.md#VkPhysicalDeviceMultiviewFeatures)

  - [VkPhysicalDeviceProtectedMemoryFeatures](../chapters/features.md#VkPhysicalDeviceProtectedMemoryFeatures)

  - [VkPhysicalDeviceSamplerYcbcrConversionFeatures](../chapters/features.md#VkPhysicalDeviceSamplerYcbcrConversionFeatures)

  - [VkPhysicalDeviceShaderDrawParameterFeatures](../chapters/features.md#VkPhysicalDeviceShaderDrawParameterFeatures)

  - [VkPhysicalDeviceShaderDrawParametersFeatures](../chapters/features.md#VkPhysicalDeviceShaderDrawParametersFeatures)

  - [VkPhysicalDeviceVariablePointerFeatures](../chapters/features.md#VkPhysicalDeviceVariablePointerFeatures)

  - [VkPhysicalDeviceVariablePointersFeatures](../chapters/features.md#VkPhysicalDeviceVariablePointersFeatures)

- Extending [VkPhysicalDeviceImageFormatInfo2](../chapters/capabilities.md#VkPhysicalDeviceImageFormatInfo2):

  - [VkPhysicalDeviceExternalImageFormatInfo](../chapters/capabilities.md#VkPhysicalDeviceExternalImageFormatInfo)

- Extending [VkPhysicalDeviceProperties2](../chapters/devsandqueues.md#VkPhysicalDeviceProperties2):

  - [VkPhysicalDeviceIDProperties](../chapters/devsandqueues.md#VkPhysicalDeviceIDProperties)

  - [VkPhysicalDeviceMaintenance3Properties](../chapters/limits.md#VkPhysicalDeviceMaintenance3Properties)

  - [VkPhysicalDeviceMultiviewProperties](../chapters/limits.md#VkPhysicalDeviceMultiviewProperties)

  - [VkPhysicalDevicePointClippingProperties](../chapters/limits.md#VkPhysicalDevicePointClippingProperties)

  - [VkPhysicalDeviceProtectedMemoryProperties](../chapters/limits.md#VkPhysicalDeviceProtectedMemoryProperties)

  - [VkPhysicalDeviceSubgroupProperties](../chapters/limits.md#VkPhysicalDeviceSubgroupProperties)

- Extending [VkPipelineTessellationStateCreateInfo](../chapters/tessellation.md#VkPipelineTessellationStateCreateInfo):

  - [VkPipelineTessellationDomainOriginStateCreateInfo](../chapters/tessellation.md#VkPipelineTessellationDomainOriginStateCreateInfo)

- Extending [VkRenderPassBeginInfo](../chapters/renderpass.md#VkRenderPassBeginInfo), [VkRenderingInfo](../chapters/renderpass.md#VkRenderingInfo):

  - [VkDeviceGroupRenderPassBeginInfo](../chapters/renderpass.md#VkDeviceGroupRenderPassBeginInfo)

- Extending [VkRenderPassCreateInfo](../chapters/renderpass.md#VkRenderPassCreateInfo):

  - [VkRenderPassInputAttachmentAspectCreateInfo](../chapters/renderpass.md#VkRenderPassInputAttachmentAspectCreateInfo)

  - [VkRenderPassMultiviewCreateInfo](../chapters/renderpass.md#VkRenderPassMultiviewCreateInfo)

- Extending [VkSamplerCreateInfo](../chapters/samplers.md#VkSamplerCreateInfo), [VkImageViewCreateInfo](../chapters/resources.md#VkImageViewCreateInfo):

  - [VkSamplerYcbcrConversionInfo](../chapters/samplers.md#VkSamplerYcbcrConversionInfo)

- Extending [VkSemaphoreCreateInfo](../chapters/synchronization.md#VkSemaphoreCreateInfo):

  - [VkExportSemaphoreCreateInfo](../chapters/synchronization.md#VkExportSemaphoreCreateInfo)

- Extending [VkSubmitInfo](../chapters/cmdbuffers.md#VkSubmitInfo):

  - [VkDeviceGroupSubmitInfo](../chapters/cmdbuffers.md#VkDeviceGroupSubmitInfo)

  - [VkProtectedSubmitInfo](../chapters/cmdbuffers.md#VkProtectedSubmitInfo)

### New Enums {#_new_enums_4}

- [VkChromaLocation](../chapters/samplers.md#VkChromaLocation)

- [VkDescriptorUpdateTemplateType](../chapters/descriptorsets.md#VkDescriptorUpdateTemplateType)

- [VkDeviceQueueCreateFlagBits](../chapters/devsandqueues.md#VkDeviceQueueCreateFlagBits)

- [VkExternalFenceFeatureFlagBits](../chapters/capabilities.md#VkExternalFenceFeatureFlagBits)

- [VkExternalFenceHandleTypeFlagBits](../chapters/capabilities.md#VkExternalFenceHandleTypeFlagBits)

- [VkExternalMemoryFeatureFlagBits](../chapters/capabilities.md#VkExternalMemoryFeatureFlagBits)

- [VkExternalMemoryHandleTypeFlagBits](../chapters/capabilities.md#VkExternalMemoryHandleTypeFlagBits)

- [VkExternalSemaphoreFeatureFlagBits](../chapters/capabilities.md#VkExternalSemaphoreFeatureFlagBits)

- [VkExternalSemaphoreHandleTypeFlagBits](../chapters/capabilities.md#VkExternalSemaphoreHandleTypeFlagBits)

- [VkFenceImportFlagBits](../chapters/synchronization.md#VkFenceImportFlagBits)

- [VkMemoryAllocateFlagBits](../chapters/memory.md#VkMemoryAllocateFlagBits)

- [VkPeerMemoryFeatureFlagBits](../chapters/memory.md#VkPeerMemoryFeatureFlagBits)

- [VkPointClippingBehavior](../chapters/vertexpostproc.md#VkPointClippingBehavior)

- [VkSamplerYcbcrModelConversion](../chapters/samplers.md#VkSamplerYcbcrModelConversion)

- [VkSamplerYcbcrRange](../chapters/samplers.md#VkSamplerYcbcrRange)

- [VkSemaphoreImportFlagBits](../chapters/synchronization.md#VkSemaphoreImportFlagBits)

- [VkSubgroupFeatureFlagBits](../chapters/limits.md#VkSubgroupFeatureFlagBits)

- [VkTessellationDomainOrigin](../chapters/tessellation.md#VkTessellationDomainOrigin)

### New Bitmasks {#_new_bitmasks_4}

- [VkCommandPoolTrimFlags](../chapters/cmdbuffers.md#VkCommandPoolTrimFlags)

- [VkDescriptorUpdateTemplateCreateFlags](../chapters/descriptorsets.md#VkDescriptorUpdateTemplateCreateFlags)

- [VkExternalFenceFeatureFlags](../chapters/capabilities.md#VkExternalFenceFeatureFlags)

- [VkExternalFenceHandleTypeFlags](../chapters/capabilities.md#VkExternalFenceHandleTypeFlags)

- [VkExternalMemoryFeatureFlags](../chapters/capabilities.md#VkExternalMemoryFeatureFlags)

- [VkExternalMemoryHandleTypeFlags](../chapters/capabilities.md#VkExternalMemoryHandleTypeFlags)

- [VkExternalSemaphoreFeatureFlags](../chapters/capabilities.md#VkExternalSemaphoreFeatureFlags)

- [VkExternalSemaphoreHandleTypeFlags](../chapters/capabilities.md#VkExternalSemaphoreHandleTypeFlags)

- [VkFenceImportFlags](../chapters/synchronization.md#VkFenceImportFlags)

- [VkMemoryAllocateFlags](../chapters/memory.md#VkMemoryAllocateFlags)

- [VkPeerMemoryFeatureFlags](../chapters/memory.md#VkPeerMemoryFeatureFlags)

- [VkSemaphoreImportFlags](../chapters/synchronization.md#VkSemaphoreImportFlags)

- [VkSubgroupFeatureFlags](../chapters/limits.md#VkSubgroupFeatureFlags)

### New Enum Constants {#_new_enum_constants_4}

- [VK_LUID_SIZE](../chapters/devsandqueues.md#VK_LUID_SIZE)

- [VK_MAX_DEVICE_GROUP_SIZE](../chapters/devsandqueues.md#VK_MAX_DEVICE_GROUP_SIZE)

- [VK_QUEUE_FAMILY_EXTERNAL](../chapters/synchronization.md#VK_QUEUE_FAMILY_EXTERNAL)

- Extending [VkBufferCreateFlagBits](../chapters/resources.md#VkBufferCreateFlagBits):

  - [VK_BUFFER_CREATE_PROTECTED_BIT](../chapters/resources.md#VkBufferCreateFlagBits)

- Extending [VkCommandPoolCreateFlagBits](../chapters/cmdbuffers.md#VkCommandPoolCreateFlagBits):

  - [VK_COMMAND_POOL_CREATE_PROTECTED_BIT](../chapters/cmdbuffers.md#VkCommandPoolCreateFlagBits)

- Extending [VkDependencyFlagBits](../chapters/synchronization.md#VkDependencyFlagBits):

  - [VK_DEPENDENCY_DEVICE_GROUP_BIT](../chapters/synchronization.md#VkDependencyFlagBits)

  - [VK_DEPENDENCY_VIEW_LOCAL_BIT](../chapters/synchronization.md#VkDependencyFlagBits)

- Extending [VkDeviceQueueCreateFlagBits](../chapters/devsandqueues.md#VkDeviceQueueCreateFlagBits):

  - [VK_DEVICE_QUEUE_CREATE_PROTECTED_BIT](../chapters/devsandqueues.md#VkDeviceQueueCreateFlagBits)

- Extending [VkFormat](../chapters/formats.md#VkFormat):

  - [VK_FORMAT_B10X6G10X6R10X6G10X6_422_UNORM_4PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_B12X4G12X4R12X4G12X4_422_UNORM_4PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_B16G16R16G16_422_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_B8G8R8G8_422_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G10X6B10X6G10X6R10X6_422_UNORM_4PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G10X6_B10X6R10X6_2PLANE_420_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G10X6_B10X6R10X6_2PLANE_422_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G10X6_B10X6_R10X6_3PLANE_420_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G10X6_B10X6_R10X6_3PLANE_422_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G10X6_B10X6_R10X6_3PLANE_444_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G12X4B12X4G12X4R12X4_422_UNORM_4PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G12X4_B12X4R12X4_2PLANE_420_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G12X4_B12X4R12X4_2PLANE_422_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G12X4_B12X4_R12X4_3PLANE_420_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G12X4_B12X4_R12X4_3PLANE_422_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G12X4_B12X4_R12X4_3PLANE_444_UNORM_3PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G16B16G16R16_422_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G16_B16R16_2PLANE_420_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G16_B16R16_2PLANE_422_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G16_B16_R16_3PLANE_420_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G16_B16_R16_3PLANE_422_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G16_B16_R16_3PLANE_444_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G8B8G8R8_422_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G8_B8R8_2PLANE_420_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G8_B8R8_2PLANE_422_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G8_B8_R8_3PLANE_420_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G8_B8_R8_3PLANE_422_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_G8_B8_R8_3PLANE_444_UNORM](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_R10X6G10X6B10X6A10X6_UNORM_4PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_R10X6G10X6_UNORM_2PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_R10X6_UNORM_PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_R12X4G12X4B12X4A12X4_UNORM_4PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_R12X4G12X4_UNORM_2PACK16](../chapters/formats.md#VkFormat)

  - [VK_FORMAT_R12X4_UNORM_PACK16](../chapters/formats.md#VkFormat)

- Extending [VkFormatFeatureFlagBits](../chapters/formats.md#VkFormatFeatureFlagBits):

  - [VK_FORMAT_FEATURE_COSITED_CHROMA_SAMPLES_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

  - [VK_FORMAT_FEATURE_DISJOINT_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

  - [VK_FORMAT_FEATURE_MIDPOINT_CHROMA_SAMPLES_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

  - [VK_FORMAT_FEATURE_SAMPLED_IMAGE_YCBCR_CONVERSION_CHROMA_RECONSTRUCTION_EXPLICIT_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

  - [VK_FORMAT_FEATURE_SAMPLED_IMAGE_YCBCR_CONVERSION_CHROMA_RECONSTRUCTION_EXPLICIT_FORCEABLE_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

  - [VK_FORMAT_FEATURE_SAMPLED_IMAGE_YCBCR_CONVERSION_LINEAR_FILTER_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

  - [VK_FORMAT_FEATURE_SAMPLED_IMAGE_YCBCR_CONVERSION_SEPARATE_RECONSTRUCTION_FILTER_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

  - [VK_FORMAT_FEATURE_TRANSFER_DST_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

  - [VK_FORMAT_FEATURE_TRANSFER_SRC_BIT](../chapters/formats.md#VkFormatFeatureFlagBits)

- Extending [VkImageAspectFlagBits](../chapters/resources.md#VkImageAspectFlagBits):

  - [VK_IMAGE_ASPECT_PLANE_0_BIT](../chapters/resources.md#VkImageAspectFlagBits)

  - [VK_IMAGE_ASPECT_PLANE_1_BIT](../chapters/resources.md#VkImageAspectFlagBits)

  - [VK_IMAGE_ASPECT_PLANE_2_BIT](../chapters/resources.md#VkImageAspectFlagBits)

- Extending [VkImageCreateFlagBits](../chapters/resources.md#VkImageCreateFlagBits):

  - [VK_IMAGE_CREATE_2D_ARRAY_COMPATIBLE_BIT](../chapters/resources.md#VkImageCreateFlagBits)

  - [VK_IMAGE_CREATE_ALIAS_BIT](../chapters/resources.md#VkImageCreateFlagBits)

  - [VK_IMAGE_CREATE_BLOCK_TEXEL_VIEW_COMPATIBLE_BIT](../chapters/resources.md#VkImageCreateFlagBits)

  - [VK_IMAGE_CREATE_DISJOINT_BIT](../chapters/resources.md#VkImageCreateFlagBits)

  - [VK_IMAGE_CREATE_EXTENDED_USAGE_BIT](../chapters/resources.md#VkImageCreateFlagBits)

  - [VK_IMAGE_CREATE_PROTECTED_BIT](../chapters/resources.md#VkImageCreateFlagBits)

  - [VK_IMAGE_CREATE_SPLIT_INSTANCE_BIND_REGIONS_BIT](../chapters/resources.md#VkImageCreateFlagBits)

- Extending [VkImageLayout](../chapters/resources.md#VkImageLayout):

  - [VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_STENCIL_READ_ONLY_OPTIMAL](../chapters/resources.md#VkImageLayout)

  - [VK_IMAGE_LAYOUT_DEPTH_READ_ONLY_STENCIL_ATTACHMENT_OPTIMAL](../chapters/resources.md#VkImageLayout)

- Extending [VkMemoryHeapFlagBits](../chapters/memory.md#VkMemoryHeapFlagBits):

  - [VK_MEMORY_HEAP_MULTI_INSTANCE_BIT](../chapters/memory.md#VkMemoryHeapFlagBits)

- Extending [VkMemoryPropertyFlagBits](../chapters/memory.md#VkMemoryPropertyFlagBits):

  - [VK_MEMORY_PROPERTY_PROTECTED_BIT](../chapters/memory.md#VkMemoryPropertyFlagBits)

- Extending [VkObjectType](../chapters/debugging.md#VkObjectType):

  - [VK_OBJECT_TYPE_DESCRIPTOR_UPDATE_TEMPLATE](../chapters/debugging.md#VkObjectType)

  - [VK_OBJECT_TYPE_SAMPLER_YCBCR_CONVERSION](../chapters/debugging.md#VkObjectType)

- Extending [VkPipelineCreateFlagBits](../chapters/pipelines.md#VkPipelineCreateFlagBits):

  - [VK_PIPELINE_CREATE_DISPATCH_BASE](../chapters/pipelines.md#VkPipelineCreateFlagBits)

  - [VK_PIPELINE_CREATE_DISPATCH_BASE_BIT](../chapters/pipelines.md#VkPipelineCreateFlagBits)

  - [VK_PIPELINE_CREATE_VIEW_INDEX_FROM_DEVICE_INDEX_BIT](../chapters/pipelines.md#VkPipelineCreateFlagBits)

- Extending [VkQueueFlagBits](../chapters/devsandqueues.md#VkQueueFlagBits):

  - [VK_QUEUE_PROTECTED_BIT](../chapters/devsandqueues.md#VkQueueFlagBits)

- Extending [VkResult](../chapters/fundamentals.md#VkResult):

  - [VK_ERROR_INVALID_EXTERNAL_HANDLE](../chapters/fundamentals.md#VkResult)

  - [VK_ERROR_OUT_OF_POOL_MEMORY](../chapters/fundamentals.md#VkResult)

- Extending [VkStructureType](../chapters/fundamentals.md#VkStructureType):

  - [VK_STRUCTURE_TYPE_BIND_BUFFER_MEMORY_DEVICE_GROUP_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BIND_BUFFER_MEMORY_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BIND_IMAGE_MEMORY_DEVICE_GROUP_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BIND_IMAGE_MEMORY_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BIND_IMAGE_PLANE_MEMORY_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_BUFFER_MEMORY_REQUIREMENTS_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_SUPPORT](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DESCRIPTOR_UPDATE_TEMPLATE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_GROUP_BIND_SPARSE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_GROUP_COMMAND_BUFFER_BEGIN_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_GROUP_DEVICE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_GROUP_RENDER_PASS_BEGIN_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_GROUP_SUBMIT_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_DEVICE_QUEUE_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_EXPORT_FENCE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_EXPORT_MEMORY_ALLOCATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_EXPORT_SEMAPHORE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_EXTERNAL_BUFFER_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_EXTERNAL_FENCE_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_EXTERNAL_IMAGE_FORMAT_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_BUFFER_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_IMAGE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_EXTERNAL_SEMAPHORE_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_FORMAT_PROPERTIES_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_FORMAT_PROPERTIES_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_MEMORY_REQUIREMENTS_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_PLANE_MEMORY_REQUIREMENTS_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_SPARSE_MEMORY_REQUIREMENTS_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_IMAGE_VIEW_USAGE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_FLAGS_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_MEMORY_DEDICATED_ALLOCATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_MEMORY_DEDICATED_REQUIREMENTS](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_MEMORY_REQUIREMENTS_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_16BIT_STORAGE_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_BUFFER_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_FENCE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_IMAGE_FORMAT_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_EXTERNAL_SEMAPHORE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_GROUP_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_ID_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_IMAGE_FORMAT_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MAINTENANCE_3_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MEMORY_PROPERTIES_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MULTIVIEW_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_MULTIVIEW_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_POINT_CLIPPING_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROTECTED_MEMORY_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROTECTED_MEMORY_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SAMPLER_YCBCR_CONVERSION_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_DRAW_PARAMETERS_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SHADER_DRAW_PARAMETER_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SPARSE_IMAGE_FORMAT_INFO_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SUBGROUP_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VARIABLE_POINTERS_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VARIABLE_POINTER_FEATURES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PIPELINE_TESSELLATION_DOMAIN_ORIGIN_STATE_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_PROTECTED_SUBMIT_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_QUEUE_FAMILY_PROPERTIES_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RENDER_PASS_INPUT_ATTACHMENT_ASPECT_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_RENDER_PASS_MULTIVIEW_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SAMPLER_YCBCR_CONVERSION_CREATE_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SAMPLER_YCBCR_CONVERSION_IMAGE_FORMAT_PROPERTIES](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SAMPLER_YCBCR_CONVERSION_INFO](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SPARSE_IMAGE_FORMAT_PROPERTIES_2](../chapters/fundamentals.md#VkStructureType)

  - [VK_STRUCTURE_TYPE_SPARSE_IMAGE_MEMORY_REQUIREMENTS_2](../chapters/fundamentals.md#VkStructureType)

## Vulkan Version 1.0 {#versions-1.0}

Vulkan Version 1.0 was the initial release of the Vulkan API.

### New Macros {#_new_macros_5}

- [VK_API_VERSION](boilerplate.md#VK_API_VERSION)

- [VK_API_VERSION_1_0](../chapters/extensions.md#VK_API_VERSION_1_0)

- [VK_API_VERSION_MAJOR](../chapters/extensions.md#VK_API_VERSION_MAJOR)

- [VK_API_VERSION_MINOR](../chapters/extensions.md#VK_API_VERSION_MINOR)

- [VK_API_VERSION_PATCH](../chapters/extensions.md#VK_API_VERSION_PATCH)

- [VK_API_VERSION_VARIANT](../chapters/extensions.md#VK_API_VERSION_VARIANT)

- [VK_DEFINE_HANDLE](boilerplate.md#VK_DEFINE_HANDLE)

- [VK_DEFINE_NON_DISPATCHABLE_HANDLE](boilerplate.md#VK_DEFINE_NON_DISPATCHABLE_HANDLE)

- [VK_HEADER_VERSION](boilerplate.md#VK_HEADER_VERSION)

- [VK_HEADER_VERSION_COMPLETE](boilerplate.md#VK_HEADER_VERSION_COMPLETE)

- [VK_MAKE_API_VERSION](../chapters/extensions.md#VK_MAKE_API_VERSION)

- [VK_MAKE_VERSION](../chapters/extensions.md#VK_MAKE_VERSION)

- [VK_NULL_HANDLE](boilerplate.md#VK_NULL_HANDLE)

- [VK_USE_64_BIT_PTR_DEFINES](boilerplate.md#VK_USE_64_BIT_PTR_DEFINES)

- [VK_VERSION_MAJOR](../chapters/extensions.md#VK_VERSION_MAJOR)

- [VK_VERSION_MINOR](../chapters/extensions.md#VK_VERSION_MINOR)

- [VK_VERSION_PATCH](../chapters/extensions.md#VK_VERSION_PATCH)

### New Base Types {#_new_base_types_2}

- `VkBool32`

- `VkDeviceAddress`

- `VkDeviceSize`

- `VkFlags`

- `VkSampleMask`

### New Object Types {#_new_object_types_3}

- [VkBuffer](../chapters/resources.md#VkBuffer)

- [VkBufferView](../chapters/resources.md#VkBufferView)

- [VkCommandBuffer](../chapters/cmdbuffers.md#VkCommandBuffer)

- [VkCommandPool](../chapters/cmdbuffers.md#VkCommandPool)

- [VkDescriptorPool](../chapters/descriptorsets.md#VkDescriptorPool)

- [VkDescriptorSet](../chapters/descriptorsets.md#VkDescriptorSet)

- [VkDescriptorSetLayout](../chapters/descriptorsets.md#VkDescriptorSetLayout)

- [VkDevice](../chapters/devsandqueues.md#VkDevice)

- [VkDeviceMemory](../chapters/memory.md#VkDeviceMemory)

- [VkEvent](../chapters/synchronization.md#VkEvent)

- [VkFence](../chapters/synchronization.md#VkFence)

- [VkFramebuffer](../chapters/renderpass.md#VkFramebuffer)

- [VkImage](../chapters/resources.md#VkImage)

- [VkImageView](../chapters/resources.md#VkImageView)

- [VkInstance](../chapters/initialization.md#VkInstance)

- [VkPhysicalDevice](../chapters/devsandqueues.md#VkPhysicalDevice)

- [VkPipeline](../chapters/pipelines.md#VkPipeline)

- [VkPipelineCache](../chapters/pipelines.md#VkPipelineCache)

- [VkPipelineLayout](../chapters/descriptorsets.md#VkPipelineLayout)

- [VkQueryPool](../chapters/queries.md#VkQueryPool)

- [VkQueue](../chapters/devsandqueues.md#VkQueue)

- [VkRenderPass](../chapters/renderpass.md#VkRenderPass)

- [VkSampler](../chapters/samplers.md#VkSampler)

- [VkSemaphore](../chapters/synchronization.md#VkSemaphore)

- [VkShaderModule](../chapters/shaders.md#VkShaderModule)

### New Commands {#_new_commands_5}

- [vkAllocateCommandBuffers](../chapters/cmdbuffers.md#vkAllocateCommandBuffers)

- [vkAllocateDescriptorSets](../chapters/descriptorsets.md#vkAllocateDescriptorSets)

- [vkAllocateMemory](../chapters/memory.md#vkAllocateMemory)

- [vkBeginCommandBuffer](../chapters/cmdbuffers.md#vkBeginCommandBuffer)

- [vkBindBufferMemory](../chapters/resources.md#vkBindBufferMemory)

- [vkBindImageMemory](../chapters/resources.md#vkBindImageMemory)

- [vkCmdBeginQuery](../chapters/queries.md#vkCmdBeginQuery)

- [vkCmdBeginRenderPass](../chapters/renderpass.md#vkCmdBeginRenderPass)

- [vkCmdBindDescriptorSets](../chapters/descriptorsets.md#vkCmdBindDescriptorSets)

- [vkCmdBindIndexBuffer](../chapters/drawing.md#vkCmdBindIndexBuffer)

- [vkCmdBindPipeline](../chapters/pipelines.md#vkCmdBindPipeline)

- [vkCmdBindVertexBuffers](../chapters/fxvertex.md#vkCmdBindVertexBuffers)

- [vkCmdBlitImage](../chapters/copies.md#vkCmdBlitImage)

- [vkCmdClearAttachments](../chapters/clears.md#vkCmdClearAttachments)

- [vkCmdClearColorImage](../chapters/clears.md#vkCmdClearColorImage)

- [vkCmdClearDepthStencilImage](../chapters/clears.md#vkCmdClearDepthStencilImage)

- [vkCmdCopyBuffer](../chapters/copies.md#vkCmdCopyBuffer)

- [vkCmdCopyBufferToImage](../chapters/copies.md#vkCmdCopyBufferToImage)

- [vkCmdCopyImage](../chapters/copies.md#vkCmdCopyImage)

- [vkCmdCopyImageToBuffer](../chapters/copies.md#vkCmdCopyImageToBuffer)

- [vkCmdCopyQueryPoolResults](../chapters/queries.md#vkCmdCopyQueryPoolResults)

- [vkCmdDispatch](../chapters/dispatch.md#vkCmdDispatch)

- [vkCmdDispatchIndirect](../chapters/dispatch.md#vkCmdDispatchIndirect)

- [vkCmdDraw](../chapters/drawing.md#vkCmdDraw)

- [vkCmdDrawIndexed](../chapters/drawing.md#vkCmdDrawIndexed)

- [vkCmdDrawIndexedIndirect](../chapters/drawing.md#vkCmdDrawIndexedIndirect)

- [vkCmdDrawIndirect](../chapters/drawing.md#vkCmdDrawIndirect)

- [vkCmdEndQuery](../chapters/queries.md#vkCmdEndQuery)

- [vkCmdEndRenderPass](../chapters/renderpass.md#vkCmdEndRenderPass)

- [vkCmdExecuteCommands](../chapters/cmdbuffers.md#vkCmdExecuteCommands)

- [vkCmdFillBuffer](../chapters/clears.md#vkCmdFillBuffer)

- [vkCmdNextSubpass](../chapters/renderpass.md#vkCmdNextSubpass)

- [vkCmdPipelineBarrier](../chapters/synchronization.md#vkCmdPipelineBarrier)

- [vkCmdPushConstants](../chapters/descriptorsets.md#vkCmdPushConstants)

- [vkCmdResetEvent](../chapters/synchronization.md#vkCmdResetEvent)

- [vkCmdResetQueryPool](../chapters/queries.md#vkCmdResetQueryPool)

- [vkCmdResolveImage](../chapters/copies.md#vkCmdResolveImage)

- [vkCmdSetBlendConstants](../chapters/framebuffer.md#vkCmdSetBlendConstants)

- [vkCmdSetDepthBias](../chapters/primsrast.md#vkCmdSetDepthBias)

- [vkCmdSetDepthBounds](../chapters/fragops.md#vkCmdSetDepthBounds)

- [vkCmdSetEvent](../chapters/synchronization.md#vkCmdSetEvent)

- [vkCmdSetLineWidth](../chapters/primsrast.md#vkCmdSetLineWidth)

- [vkCmdSetScissor](../chapters/fragops.md#vkCmdSetScissor)

- [vkCmdSetStencilCompareMask](../chapters/fragops.md#vkCmdSetStencilCompareMask)

- [vkCmdSetStencilReference](../chapters/fragops.md#vkCmdSetStencilReference)

- [vkCmdSetStencilWriteMask](../chapters/fragops.md#vkCmdSetStencilWriteMask)

- [vkCmdSetViewport](../chapters/vertexpostproc.md#vkCmdSetViewport)

- [vkCmdUpdateBuffer](../chapters/clears.md#vkCmdUpdateBuffer)

- [vkCmdWaitEvents](../chapters/synchronization.md#vkCmdWaitEvents)

- [vkCmdWriteTimestamp](../chapters/queries.md#vkCmdWriteTimestamp)

- [vkCreateBuffer](../chapters/resources.md#vkCreateBuffer)

- [vkCreateBufferView](../chapters/resources.md#vkCreateBufferView)

- [vkCreateCommandPool](../chapters/cmdbuffers.md#vkCreateCommandPool)

- [vkCreateComputePipelines](../chapters/pipelines.md#vkCreateComputePipelines)

- [vkCreateDescriptorPool](../chapters/descriptorsets.md#vkCreateDescriptorPool)

- [vkCreateDescriptorSetLayout](../chapters/descriptorsets.md#vkCreateDescriptorSetLayout)

- [vkCreateDevice](../chapters/devsandqueues.md#vkCreateDevice)

- [vkCreateEvent](../chapters/synchronization.md#vkCreateEvent)

- [vkCreateFence](../chapters/synchronization.md#vkCreateFence)

- [vkCreateFramebuffer](../chapters/renderpass.md#vkCreateFramebuffer)

- [vkCreateGraphicsPipelines](../chapters/pipelines.md#vkCreateGraphicsPipelines)

- [vkCreateImage](../chapters/resources.md#vkCreateImage)

- [vkCreateImageView](../chapters/resources.md#vkCreateImageView)

- [vkCreateInstance](../chapters/initialization.md#vkCreateInstance)

- [vkCreatePipelineCache](../chapters/pipelines.md#vkCreatePipelineCache)

- [vkCreatePipelineLayout](../chapters/descriptorsets.md#vkCreatePipelineLayout)

- [vkCreateQueryPool](../chapters/queries.md#vkCreateQueryPool)

- [vkCreateRenderPass](../chapters/renderpass.md#vkCreateRenderPass)

- [vkCreateSampler](../chapters/samplers.md#vkCreateSampler)

- [vkCreateSemaphore](../chapters/synchronization.md#vkCreateSemaphore)

- [vkCreateShaderModule](../chapters/shaders.md#vkCreateShaderModule)

- [vkDestroyBuffer](../chapters/resources.md#vkDestroyBuffer)

- [vkDestroyBufferView](../chapters/resources.md#vkDestroyBufferView)

- [vkDestroyCommandPool](../chapters/cmdbuffers.md#vkDestroyCommandPool)

- [vkDestroyDescriptorPool](../chapters/descriptorsets.md#vkDestroyDescriptorPool)

- [vkDestroyDescriptorSetLayout](../chapters/descriptorsets.md#vkDestroyDescriptorSetLayout)

- [vkDestroyDevice](../chapters/devsandqueues.md#vkDestroyDevice)

- [vkDestroyEvent](../chapters/synchronization.md#vkDestroyEvent)

- [vkDestroyFence](../chapters/synchronization.md#vkDestroyFence)

- [vkDestroyFramebuffer](../chapters/renderpass.md#vkDestroyFramebuffer)

- [vkDestroyImage](../chapters/resources.md#vkDestroyImage)

- [vkDestroyImageView](../chapters/resources.md#vkDestroyImageView)

- [vkDestroyInstance](../chapters/initialization.md#vkDestroyInstance)

- [vkDestroyPipeline](../chapters/pipelines.md#vkDestroyPipeline)

- [vkDestroyPipelineCache](../chapters/pipelines.md#vkDestroyPipelineCache)

- [vkDestroyPipelineLayout](../chapters/descriptorsets.md#vkDestroyPipelineLayout)

- [vkDestroyQueryPool](../chapters/queries.md#vkDestroyQueryPool)

- [vkDestroyRenderPass](../chapters/renderpass.md#vkDestroyRenderPass)

- [vkDestroySampler](../chapters/samplers.md#vkDestroySampler)

- [vkDestroySemaphore](../chapters/synchronization.md#vkDestroySemaphore)

- [vkDestroyShaderModule](../chapters/shaders.md#vkDestroyShaderModule)

- [vkDeviceWaitIdle](../chapters/synchronization.md#vkDeviceWaitIdle)

- [vkEndCommandBuffer](../chapters/cmdbuffers.md#vkEndCommandBuffer)

- [vkEnumerateDeviceExtensionProperties](../chapters/extensions.md#vkEnumerateDeviceExtensionProperties)

- [vkEnumerateDeviceLayerProperties](../chapters/extensions.md#vkEnumerateDeviceLayerProperties)

- [vkEnumerateInstanceExtensionProperties](../chapters/extensions.md#vkEnumerateInstanceExtensionProperties)

- [vkEnumerateInstanceLayerProperties](../chapters/extensions.md#vkEnumerateInstanceLayerProperties)

- [vkEnumeratePhysicalDevices](../chapters/devsandqueues.md#vkEnumeratePhysicalDevices)

- [vkFlushMappedMemoryRanges](../chapters/memory.md#vkFlushMappedMemoryRanges)

- [vkFreeCommandBuffers](../chapters/cmdbuffers.md#vkFreeCommandBuffers)

- [vkFreeDescriptorSets](../chapters/descriptorsets.md#vkFreeDescriptorSets)

- [vkFreeMemory](../chapters/memory.md#vkFreeMemory)

- [vkGetBufferMemoryRequirements](../chapters/resources.md#vkGetBufferMemoryRequirements)

- [vkGetDeviceMemoryCommitment](../chapters/memory.md#vkGetDeviceMemoryCommitment)

- [vkGetDeviceProcAddr](../chapters/initialization.md#vkGetDeviceProcAddr)

- [vkGetDeviceQueue](../chapters/devsandqueues.md#vkGetDeviceQueue)

- [vkGetEventStatus](../chapters/synchronization.md#vkGetEventStatus)

- [vkGetFenceStatus](../chapters/synchronization.md#vkGetFenceStatus)

- [vkGetImageMemoryRequirements](../chapters/resources.md#vkGetImageMemoryRequirements)

- [vkGetImageSparseMemoryRequirements](../chapters/sparsemem.md#vkGetImageSparseMemoryRequirements)

- [vkGetImageSubresourceLayout](../chapters/resources.md#vkGetImageSubresourceLayout)

- [vkGetInstanceProcAddr](../chapters/initialization.md#vkGetInstanceProcAddr)

- [vkGetPhysicalDeviceFeatures](../chapters/features.md#vkGetPhysicalDeviceFeatures)

- [vkGetPhysicalDeviceFormatProperties](../chapters/formats.md#vkGetPhysicalDeviceFormatProperties)

- [vkGetPhysicalDeviceImageFormatProperties](../chapters/capabilities.md#vkGetPhysicalDeviceImageFormatProperties)

- [vkGetPhysicalDeviceMemoryProperties](../chapters/memory.md#vkGetPhysicalDeviceMemoryProperties)

- [vkGetPhysicalDeviceProperties](../chapters/devsandqueues.md#vkGetPhysicalDeviceProperties)

- [vkGetPhysicalDeviceQueueFamilyProperties](../chapters/devsandqueues.md#vkGetPhysicalDeviceQueueFamilyProperties)

- [vkGetPhysicalDeviceSparseImageFormatProperties](../chapters/sparsemem.md#vkGetPhysicalDeviceSparseImageFormatProperties)

- [vkGetPipelineCacheData](../chapters/pipelines.md#vkGetPipelineCacheData)

- [vkGetQueryPoolResults](../chapters/queries.md#vkGetQueryPoolResults)

- [vkGetRenderAreaGranularity](../chapters/renderpass.md#vkGetRenderAreaGranularity)

- [vkInvalidateMappedMemoryRanges](../chapters/memory.md#vkInvalidateMappedMemoryRanges)

- [vkMapMemory](../chapters/memory.md#vkMapMemory)

- [vkMergePipelineCaches](../chapters/pipelines.md#vkMergePipelineCaches)

- [vkQueueBindSparse](../chapters/sparsemem.md#vkQueueBindSparse)

- [vkQueueSubmit](../chapters/cmdbuffers.md#vkQueueSubmit)

- [vkQueueWaitIdle](../chapters/synchronization.md#vkQueueWaitIdle)

- [vkResetCommandBuffer](../chapters/cmdbuffers.md#vkResetCommandBuffer)

- [vkResetCommandPool](../chapters/cmdbuffers.md#vkResetCommandPool)

- [vkResetDescriptorPool](../chapters/descriptorsets.md#vkResetDescriptorPool)

- [vkResetEvent](../chapters/synchronization.md#vkResetEvent)

- [vkResetFences](../chapters/synchronization.md#vkResetFences)

- [vkSetEvent](../chapters/synchronization.md#vkSetEvent)

- [vkUnmapMemory](../chapters/memory.md#vkUnmapMemory)

- [vkUpdateDescriptorSets](../chapters/descriptorsets.md#vkUpdateDescriptorSets)

- [vkWaitForFences](../chapters/synchronization.md#vkWaitForFences)

### New Structures {#_new_structures_5}

- [VkAllocationCallbacks](../chapters/memory.md#VkAllocationCallbacks)

- [VkApplicationInfo](../chapters/initialization.md#VkApplicationInfo)

- [VkAttachmentDescription](../chapters/renderpass.md#VkAttachmentDescription)

- [VkAttachmentReference](../chapters/renderpass.md#VkAttachmentReference)

- [VkBaseInStructure](../chapters/fundamentals.md#VkBaseInStructure)

- [VkBaseOutStructure](../chapters/fundamentals.md#VkBaseOutStructure)

- [VkBindSparseInfo](../chapters/sparsemem.md#VkBindSparseInfo)

- [VkBufferCopy](../chapters/copies.md#VkBufferCopy)

- [VkBufferCreateInfo](../chapters/resources.md#VkBufferCreateInfo)

- [VkBufferImageCopy](../chapters/copies.md#VkBufferImageCopy)

- [VkBufferMemoryBarrier](../chapters/synchronization.md#VkBufferMemoryBarrier)

- [VkBufferViewCreateInfo](../chapters/resources.md#VkBufferViewCreateInfo)

- [VkClearAttachment](../chapters/clears.md#VkClearAttachment)

- [VkClearDepthStencilValue](../chapters/clears.md#VkClearDepthStencilValue)

- [VkClearRect](../chapters/clears.md#VkClearRect)

- [VkCommandBufferAllocateInfo](../chapters/cmdbuffers.md#VkCommandBufferAllocateInfo)

- [VkCommandBufferBeginInfo](../chapters/cmdbuffers.md#VkCommandBufferBeginInfo)

- [VkCommandBufferInheritanceInfo](../chapters/cmdbuffers.md#VkCommandBufferInheritanceInfo)

- [VkCommandPoolCreateInfo](../chapters/cmdbuffers.md#VkCommandPoolCreateInfo)

- [VkComponentMapping](../chapters/resources.md#VkComponentMapping)

- [VkCopyDescriptorSet](../chapters/descriptorsets.md#VkCopyDescriptorSet)

- [VkDescriptorBufferInfo](../chapters/descriptorsets.md#VkDescriptorBufferInfo)

- [VkDescriptorImageInfo](../chapters/descriptorsets.md#VkDescriptorImageInfo)

- [VkDescriptorPoolCreateInfo](../chapters/descriptorsets.md#VkDescriptorPoolCreateInfo)

- [VkDescriptorPoolSize](../chapters/descriptorsets.md#VkDescriptorPoolSize)

- [VkDescriptorSetAllocateInfo](../chapters/descriptorsets.md#VkDescriptorSetAllocateInfo)

- [VkDescriptorSetLayoutBinding](../chapters/descriptorsets.md#VkDescriptorSetLayoutBinding)

- [VkDescriptorSetLayoutCreateInfo](../chapters/descriptorsets.md#VkDescriptorSetLayoutCreateInfo)

- [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo)

- [VkDeviceQueueCreateInfo](../chapters/devsandqueues.md#VkDeviceQueueCreateInfo)

- [VkDispatchIndirectCommand](../chapters/dispatch.md#VkDispatchIndirectCommand)

- [VkDrawIndexedIndirectCommand](../chapters/drawing.md#VkDrawIndexedIndirectCommand)

- [VkDrawIndirectCommand](../chapters/drawing.md#VkDrawIndirectCommand)

- [VkEventCreateInfo](../chapters/synchronization.md#VkEventCreateInfo)

- [VkExtensionProperties](../chapters/extensions.md#VkExtensionProperties)

- [VkExtent2D](../chapters/fundamentals.md#VkExtent2D)

- [VkExtent3D](../chapters/fundamentals.md#VkExtent3D)

- [VkFenceCreateInfo](../chapters/synchronization.md#VkFenceCreateInfo)

- [VkFormatProperties](../chapters/formats.md#VkFormatProperties)

- [VkFramebufferCreateInfo](../chapters/renderpass.md#VkFramebufferCreateInfo)

- [VkImageBlit](../chapters/copies.md#VkImageBlit)

- [VkImageCopy](../chapters/copies.md#VkImageCopy)

- [VkImageCreateInfo](../chapters/resources.md#VkImageCreateInfo)

- [VkImageFormatProperties](../chapters/capabilities.md#VkImageFormatProperties)

- [VkImageMemoryBarrier](../chapters/synchronization.md#VkImageMemoryBarrier)

- [VkImageResolve](../chapters/copies.md#VkImageResolve)

- [VkImageSubresource](../chapters/resources.md#VkImageSubresource)

- [VkImageSubresourceLayers](../chapters/copies.md#VkImageSubresourceLayers)

- [VkImageSubresourceRange](../chapters/resources.md#VkImageSubresourceRange)

- [VkImageViewCreateInfo](../chapters/resources.md#VkImageViewCreateInfo)

- [VkInstanceCreateInfo](../chapters/initialization.md#VkInstanceCreateInfo)

- [VkLayerProperties](../chapters/extensions.md#VkLayerProperties)

- [VkMappedMemoryRange](../chapters/memory.md#VkMappedMemoryRange)

- [VkMemoryAllocateInfo](../chapters/memory.md#VkMemoryAllocateInfo)

- [VkMemoryBarrier](../chapters/synchronization.md#VkMemoryBarrier)

- [VkMemoryHeap](../chapters/memory.md#VkMemoryHeap)

- [VkMemoryRequirements](../chapters/resources.md#VkMemoryRequirements)

- [VkMemoryType](../chapters/memory.md#VkMemoryType)

- [VkOffset2D](../chapters/fundamentals.md#VkOffset2D)

- [VkOffset3D](../chapters/fundamentals.md#VkOffset3D)

- [VkPhysicalDeviceFeatures](../chapters/features.md#VkPhysicalDeviceFeatures)

- [VkPhysicalDeviceLimits](../chapters/limits.md#VkPhysicalDeviceLimits)

- [VkPhysicalDeviceMemoryProperties](../chapters/memory.md#VkPhysicalDeviceMemoryProperties)

- [VkPhysicalDeviceProperties](../chapters/devsandqueues.md#VkPhysicalDeviceProperties)

- [VkPhysicalDeviceSparseProperties](../chapters/sparsemem.md#VkPhysicalDeviceSparseProperties)

- [VkPipelineCacheCreateInfo](../chapters/pipelines.md#VkPipelineCacheCreateInfo)

- [VkPipelineCacheHeaderVersionOne](../chapters/pipelines.md#VkPipelineCacheHeaderVersionOne)

- [VkPipelineColorBlendAttachmentState](../chapters/framebuffer.md#VkPipelineColorBlendAttachmentState)

- [VkPipelineColorBlendStateCreateInfo](../chapters/framebuffer.md#VkPipelineColorBlendStateCreateInfo)

- [VkPipelineDepthStencilStateCreateInfo](../chapters/fragops.md#VkPipelineDepthStencilStateCreateInfo)

- [VkPipelineDynamicStateCreateInfo](../chapters/pipelines.md#VkPipelineDynamicStateCreateInfo)

- [VkPipelineInputAssemblyStateCreateInfo](../chapters/drawing.md#VkPipelineInputAssemblyStateCreateInfo)

- [VkPipelineMultisampleStateCreateInfo](../chapters/primsrast.md#VkPipelineMultisampleStateCreateInfo)

- [VkPipelineRasterizationStateCreateInfo](../chapters/primsrast.md#VkPipelineRasterizationStateCreateInfo)

- [VkPipelineShaderStageCreateInfo](../chapters/pipelines.md#VkPipelineShaderStageCreateInfo)

- [VkPipelineTessellationStateCreateInfo](../chapters/tessellation.md#VkPipelineTessellationStateCreateInfo)

- [VkPipelineVertexInputStateCreateInfo](../chapters/fxvertex.md#VkPipelineVertexInputStateCreateInfo)

- [VkPipelineViewportStateCreateInfo](../chapters/vertexpostproc.md#VkPipelineViewportStateCreateInfo)

- [VkPushConstantRange](../chapters/descriptorsets.md#VkPushConstantRange)

- [VkQueryPoolCreateInfo](../chapters/queries.md#VkQueryPoolCreateInfo)

- [VkQueueFamilyProperties](../chapters/devsandqueues.md#VkQueueFamilyProperties)

- [VkRect2D](../chapters/fundamentals.md#VkRect2D)

- [VkRenderPassBeginInfo](../chapters/renderpass.md#VkRenderPassBeginInfo)

- [VkRenderPassCreateInfo](../chapters/renderpass.md#VkRenderPassCreateInfo)

- [VkSamplerCreateInfo](../chapters/samplers.md#VkSamplerCreateInfo)

- [VkSemaphoreCreateInfo](../chapters/synchronization.md#VkSemaphoreCreateInfo)

- [VkSparseBufferMemoryBindInfo](../chapters/sparsemem.md#VkSparseBufferMemoryBindInfo)

- [VkSparseImageFormatProperties](../chapters/sparsemem.md#VkSparseImageFormatProperties)

- [VkSparseImageMemoryBind](../chapters/sparsemem.md#VkSparseImageMemoryBind)

- [VkSparseImageMemoryBindInfo](../chapters/sparsemem.md#VkSparseImageMemoryBindInfo)

- [VkSparseImageMemoryRequirements](../chapters/sparsemem.md#VkSparseImageMemoryRequirements)

- [VkSparseImageOpaqueMemoryBindInfo](../chapters/sparsemem.md#VkSparseImageOpaqueMemoryBindInfo)

- [VkSparseMemoryBind](../chapters/sparsemem.md#VkSparseMemoryBind)

- [VkSpecializationInfo](../chapters/pipelines.md#VkSpecializationInfo)

- [VkSpecializationMapEntry](../chapters/pipelines.md#VkSpecializationMapEntry)

- [VkStencilOpState](../chapters/fragops.md#VkStencilOpState)

- [VkSubmitInfo](../chapters/cmdbuffers.md#VkSubmitInfo)

- [VkSubpassDependency](../chapters/renderpass.md#VkSubpassDependency)

- [VkSubpassDescription](../chapters/renderpass.md#VkSubpassDescription)

- [VkSubresourceLayout](../chapters/resources.md#VkSubresourceLayout)

- [VkVertexInputAttributeDescription](../chapters/fxvertex.md#VkVertexInputAttributeDescription)

- [VkVertexInputBindingDescription](../chapters/fxvertex.md#VkVertexInputBindingDescription)

- [VkViewport](../chapters/vertexpostproc.md#VkViewport)

- [VkWriteDescriptorSet](../chapters/descriptorsets.md#VkWriteDescriptorSet)

- Extending [VkBindDescriptorSetsInfo](../chapters/descriptorsets.md#VkBindDescriptorSetsInfo), [VkPushConstantsInfo](../chapters/descriptorsets.md#VkPushConstantsInfo), [VkPushDescriptorSetInfo](../chapters/descriptorsets.md#VkPushDescriptorSetInfo), [VkPushDescriptorSetWithTemplateInfo](../chapters/descriptorsets.md#VkPushDescriptorSetWithTemplateInfo), [VkSetDescriptorBufferOffsetsInfoEXT](../chapters/descriptorbuffers.md#VkSetDescriptorBufferOffsetsInfoEXT), [VkBindDescriptorBufferEmbeddedSamplersInfoEXT](../chapters/descriptorbuffers.md#VkBindDescriptorBufferEmbeddedSamplersInfoEXT), [VkIndirectCommandsLayoutCreateInfoEXT](../chapters/device_generated_commands/generatedcommands.md#VkIndirectCommandsLayoutCreateInfoEXT):

  - [VkPipelineLayoutCreateInfo](../chapters/descriptorsets.md#VkPipelineLayoutCreateInfo)

- Extending [VkPipelineCreateInfoKHR](../chapters/pipelines.md#VkPipelineCreateInfoKHR):

  - [VkComputePipelineCreateInfo](../chapters/pipelines.md#VkComputePipelineCreateInfo)

  - [VkGraphicsPipelineCreateInfo](../chapters/pipelines.md#VkGraphicsPipelineCreateInfo)

- Extending [VkPipelineShaderStageCreateInfo](../chapters/pipelines.md#VkPipelineShaderStageCreateInfo), [VkDataGraphPipelineCreateInfoARM](../chapters/VK_ARM_data_graph/graphs.md#VkDataGraphPipelineCreateInfoARM):

  - [VkShaderModuleCreateInfo](../chapters/shaders.md#VkShaderModuleCreateInfo)

### New Unions {#_new_unions}

- [VkClearColorValue](../chapters/clears.md#VkClearColorValue)

- [VkClearValue](../chapters/clears.md#VkClearValue)

### New Function Pointers {#_new_function_pointers}

- [PFN_vkAllocationFunction](../chapters/memory.md#PFN_vkAllocationFunction)

- [PFN_vkFreeFunction](../chapters/memory.md#PFN_vkFreeFunction)

- [PFN_vkInternalAllocationNotification](../chapters/memory.md#PFN_vkInternalAllocationNotification)

- [PFN_vkInternalFreeNotification](../chapters/memory.md#PFN_vkInternalFreeNotification)

- [PFN_vkReallocationFunction](../chapters/memory.md#PFN_vkReallocationFunction)

- [PFN_vkVoidFunction](../chapters/initialization.md#PFN_vkVoidFunction)

### New Enums {#_new_enums_5}

- [VkAccessFlagBits](../chapters/synchronization.md#VkAccessFlagBits)

- [VkAttachmentDescriptionFlagBits](../chapters/renderpass.md#VkAttachmentDescriptionFlagBits)

- [VkAttachmentLoadOp](../chapters/renderpass.md#VkAttachmentLoadOp)

- [VkAttachmentStoreOp](../chapters/renderpass.md#VkAttachmentStoreOp)

- [VkBlendFactor](../chapters/framebuffer.md#VkBlendFactor)

- [VkBlendOp](../chapters/framebuffer.md#VkBlendOp)

- [VkBorderColor](../chapters/samplers.md#VkBorderColor)

- [VkBufferCreateFlagBits](../chapters/resources.md#VkBufferCreateFlagBits)

- [VkBufferUsageFlagBits](../chapters/resources.md#VkBufferUsageFlagBits)

- [VkColorComponentFlagBits](../chapters/framebuffer.md#VkColorComponentFlagBits)

- [VkCommandBufferLevel](../chapters/cmdbuffers.md#VkCommandBufferLevel)

- [VkCommandBufferResetFlagBits](../chapters/cmdbuffers.md#VkCommandBufferResetFlagBits)

- [VkCommandBufferUsageFlagBits](../chapters/cmdbuffers.md#VkCommandBufferUsageFlagBits)

- [VkCommandPoolCreateFlagBits](../chapters/cmdbuffers.md#VkCommandPoolCreateFlagBits)

- [VkCommandPoolResetFlagBits](../chapters/cmdbuffers.md#VkCommandPoolResetFlagBits)

- [VkCompareOp](../chapters/samplers.md#VkCompareOp)

- [VkComponentSwizzle](../chapters/resources.md#VkComponentSwizzle)

- [VkCullModeFlagBits](../chapters/primsrast.md#VkCullModeFlagBits)

- [VkDependencyFlagBits](../chapters/synchronization.md#VkDependencyFlagBits)

- [VkDescriptorPoolCreateFlagBits](../chapters/descriptorsets.md#VkDescriptorPoolCreateFlagBits)

- [VkDescriptorSetLayoutCreateFlagBits](../chapters/descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits)

- [VkDescriptorType](../chapters/descriptors.md#VkDescriptorType)

- [VkDynamicState](../chapters/pipelines.md#VkDynamicState)

- [VkEventCreateFlagBits](../chapters/synchronization.md#VkEventCreateFlagBits)

- [VkFenceCreateFlagBits](../chapters/synchronization.md#VkFenceCreateFlagBits)

- [VkFilter](../chapters/samplers.md#VkFilter)

- [VkFormat](../chapters/formats.md#VkFormat)

- [VkFormatFeatureFlagBits](../chapters/formats.md#VkFormatFeatureFlagBits)

- [VkFramebufferCreateFlagBits](../chapters/renderpass.md#VkFramebufferCreateFlagBits)

- [VkFrontFace](../chapters/primsrast.md#VkFrontFace)

- [VkImageAspectFlagBits](../chapters/resources.md#VkImageAspectFlagBits)

- [VkImageCreateFlagBits](../chapters/resources.md#VkImageCreateFlagBits)

- [VkImageLayout](../chapters/resources.md#VkImageLayout)

- [VkImageTiling](../chapters/resources.md#VkImageTiling)

- [VkImageType](../chapters/resources.md#VkImageType)

- [VkImageUsageFlagBits](../chapters/resources.md#VkImageUsageFlagBits)

- [VkImageViewCreateFlagBits](../chapters/resources.md#VkImageViewCreateFlagBits)

- [VkImageViewType](../chapters/resources.md#VkImageViewType)

- [VkIndexType](../chapters/drawing.md#VkIndexType)

- [VkInstanceCreateFlagBits](../chapters/initialization.md#VkInstanceCreateFlagBits)

- [VkInternalAllocationType](../chapters/memory.md#VkInternalAllocationType)

- [VkLogicOp](../chapters/framebuffer.md#VkLogicOp)

- [VkMemoryHeapFlagBits](../chapters/memory.md#VkMemoryHeapFlagBits)

- [VkMemoryMapFlagBits](../chapters/memory.md#VkMemoryMapFlagBits)

- [VkMemoryPropertyFlagBits](../chapters/memory.md#VkMemoryPropertyFlagBits)

- [VkObjectType](../chapters/debugging.md#VkObjectType)

- [VkPhysicalDeviceType](../chapters/devsandqueues.md#VkPhysicalDeviceType)

- [VkPipelineBindPoint](../chapters/pipelines.md#VkPipelineBindPoint)

- [VkPipelineCacheCreateFlagBits](../chapters/pipelines.md#VkPipelineCacheCreateFlagBits)

- [VkPipelineCacheHeaderVersion](../chapters/pipelines.md#VkPipelineCacheHeaderVersion)

- [VkPipelineColorBlendStateCreateFlagBits](../chapters/framebuffer.md#VkPipelineColorBlendStateCreateFlagBits)

- [VkPipelineCreateFlagBits](../chapters/pipelines.md#VkPipelineCreateFlagBits)

- [VkPipelineDepthStencilStateCreateFlagBits](../chapters/fragops.md#VkPipelineDepthStencilStateCreateFlagBits)

- [VkPipelineLayoutCreateFlagBits](../chapters/descriptorsets.md#VkPipelineLayoutCreateFlagBits)

- [VkPipelineShaderStageCreateFlagBits](../chapters/pipelines.md#VkPipelineShaderStageCreateFlagBits)

- [VkPipelineStageFlagBits](../chapters/synchronization.md#VkPipelineStageFlagBits)

- [VkPolygonMode](../chapters/primsrast.md#VkPolygonMode)

- [VkPrimitiveTopology](../chapters/drawing.md#VkPrimitiveTopology)

- [VkQueryControlFlagBits](../chapters/queries.md#VkQueryControlFlagBits)

- [VkQueryPipelineStatisticFlagBits](../chapters/queries.md#VkQueryPipelineStatisticFlagBits)

- [VkQueryPoolCreateFlagBits](../chapters/queries.md#VkQueryPoolCreateFlagBits)

- [VkQueryResultFlagBits](../chapters/queries.md#VkQueryResultFlagBits)

- [VkQueryType](../chapters/queries.md#VkQueryType)

- [VkQueueFlagBits](../chapters/devsandqueues.md#VkQueueFlagBits)

- [VkRenderPassCreateFlagBits](../chapters/renderpass.md#VkRenderPassCreateFlagBits)

- [VkResult](../chapters/fundamentals.md#VkResult)

- [VkSampleCountFlagBits](../chapters/limits.md#VkSampleCountFlagBits)

- [VkSamplerAddressMode](../chapters/samplers.md#VkSamplerAddressMode)

- [VkSamplerCreateFlagBits](../chapters/samplers.md#VkSamplerCreateFlagBits)

- [VkSamplerMipmapMode](../chapters/samplers.md#VkSamplerMipmapMode)

- [VkShaderStageFlagBits](../chapters/pipelines.md#VkShaderStageFlagBits)

- [VkSharingMode](../chapters/resources.md#VkSharingMode)

- [VkSparseImageFormatFlagBits](../chapters/sparsemem.md#VkSparseImageFormatFlagBits)

- [VkSparseMemoryBindFlagBits](../chapters/sparsemem.md#VkSparseMemoryBindFlagBits)

- [VkStencilFaceFlagBits](../chapters/fragops.md#VkStencilFaceFlagBits)

- [VkStencilOp](../chapters/fragops.md#VkStencilOp)

- [VkStructureType](../chapters/fundamentals.md#VkStructureType)

- [VkSubpassContents](../chapters/renderpass.md#VkSubpassContents)

- [VkSubpassDescriptionFlagBits](../chapters/renderpass.md#VkSubpassDescriptionFlagBits)

- [VkSystemAllocationScope](../chapters/memory.md#VkSystemAllocationScope)

- [VkVendorId](../chapters/devsandqueues.md#VkVendorId)

- [VkVertexInputRate](../chapters/fxvertex.md#VkVertexInputRate)

### New Bitmasks {#_new_bitmasks_5}

- [VkAccessFlags](../chapters/synchronization.md#VkAccessFlags)

- [VkAttachmentDescriptionFlags](../chapters/renderpass.md#VkAttachmentDescriptionFlags)

- [VkBufferCreateFlags](../chapters/resources.md#VkBufferCreateFlags)

- [VkBufferUsageFlags](../chapters/resources.md#VkBufferUsageFlags)

- [VkBufferViewCreateFlags](../chapters/resources.md#VkBufferViewCreateFlags)

- [VkColorComponentFlags](../chapters/framebuffer.md#VkColorComponentFlags)

- [VkCommandBufferResetFlags](../chapters/cmdbuffers.md#VkCommandBufferResetFlags)

- [VkCommandBufferUsageFlags](../chapters/cmdbuffers.md#VkCommandBufferUsageFlags)

- [VkCommandPoolCreateFlags](../chapters/cmdbuffers.md#VkCommandPoolCreateFlags)

- [VkCommandPoolResetFlags](../chapters/cmdbuffers.md#VkCommandPoolResetFlags)

- [VkCullModeFlags](../chapters/primsrast.md#VkCullModeFlags)

- [VkDependencyFlags](../chapters/synchronization.md#VkDependencyFlags)

- [VkDescriptorPoolCreateFlags](../chapters/descriptorsets.md#VkDescriptorPoolCreateFlags)

- [VkDescriptorPoolResetFlags](../chapters/descriptorsets.md#VkDescriptorPoolResetFlags)

- [VkDescriptorSetLayoutCreateFlags](../chapters/descriptorsets.md#VkDescriptorSetLayoutCreateFlags)

- [VkDeviceCreateFlags](../chapters/devsandqueues.md#VkDeviceCreateFlags)

- [VkDeviceQueueCreateFlags](../chapters/devsandqueues.md#VkDeviceQueueCreateFlags)

- [VkEventCreateFlags](../chapters/synchronization.md#VkEventCreateFlags)

- [VkFenceCreateFlags](../chapters/synchronization.md#VkFenceCreateFlags)

- [VkFormatFeatureFlags](../chapters/formats.md#VkFormatFeatureFlags)

- [VkFramebufferCreateFlags](../chapters/renderpass.md#VkFramebufferCreateFlags)

- [VkImageAspectFlags](../chapters/resources.md#VkImageAspectFlags)

- [VkImageCreateFlags](../chapters/resources.md#VkImageCreateFlags)

- [VkImageUsageFlags](../chapters/resources.md#VkImageUsageFlags)

- [VkImageViewCreateFlags](../chapters/resources.md#VkImageViewCreateFlags)

- [VkInstanceCreateFlags](../chapters/initialization.md#VkInstanceCreateFlags)

- [VkMemoryHeapFlags](../chapters/memory.md#VkMemoryHeapFlags)

- [VkMemoryMapFlags](../chapters/memory.md#VkMemoryMapFlags)

- [VkMemoryPropertyFlags](../chapters/memory.md#VkMemoryPropertyFlags)

- [VkPipelineCacheCreateFlags](../chapters/pipelines.md#VkPipelineCacheCreateFlags)

- [VkPipelineColorBlendStateCreateFlags](../chapters/framebuffer.md#VkPipelineColorBlendStateCreateFlags)

- [VkPipelineCreateFlags](../chapters/pipelines.md#VkPipelineCreateFlags)

- [VkPipelineDepthStencilStateCreateFlags](../chapters/fragops.md#VkPipelineDepthStencilStateCreateFlags)

- [VkPipelineDynamicStateCreateFlags](../chapters/pipelines.md#VkPipelineDynamicStateCreateFlags)

- [VkPipelineInputAssemblyStateCreateFlags](../chapters/drawing.md#VkPipelineInputAssemblyStateCreateFlags)

- [VkPipelineLayoutCreateFlags](../chapters/descriptorsets.md#VkPipelineLayoutCreateFlags)

- [VkPipelineMultisampleStateCreateFlags](../chapters/primsrast.md#VkPipelineMultisampleStateCreateFlags)

- [VkPipelineRasterizationStateCreateFlags](../chapters/primsrast.md#VkPipelineRasterizationStateCreateFlags)

- [VkPipelineShaderStageCreateFlags](../chapters/pipelines.md#VkPipelineShaderStageCreateFlags)

- [VkPipelineStageFlags](../chapters/synchronization.md#VkPipelineStageFlags)

- [VkPipelineTessellationStateCreateFlags](../chapters/tessellation.md#VkPipelineTessellationStateCreateFlags)

- [VkPipelineVertexInputStateCreateFlags](../chapters/fxvertex.md#VkPipelineVertexInputStateCreateFlags)

- [VkPipelineViewportStateCreateFlags](../chapters/vertexpostproc.md#VkPipelineViewportStateCreateFlags)

- [VkQueryControlFlags](../chapters/queries.md#VkQueryControlFlags)

- [VkQueryPipelineStatisticFlags](../chapters/queries.md#VkQueryPipelineStatisticFlags)

- [VkQueryPoolCreateFlags](../chapters/queries.md#VkQueryPoolCreateFlags)

- [VkQueryResultFlags](../chapters/queries.md#VkQueryResultFlags)

- [VkQueueFlags](../chapters/devsandqueues.md#VkQueueFlags)

- [VkRenderPassCreateFlags](../chapters/renderpass.md#VkRenderPassCreateFlags)

- [VkSampleCountFlags](../chapters/limits.md#VkSampleCountFlags)

- [VkSamplerCreateFlags](../chapters/samplers.md#VkSamplerCreateFlags)

- [VkSemaphoreCreateFlags](../chapters/synchronization.md#VkSemaphoreCreateFlags)

- [VkShaderModuleCreateFlags](../chapters/shaders.md#VkShaderModuleCreateFlags)

- [VkShaderStageFlags](../chapters/pipelines.md#VkShaderStageFlags)

- [VkSparseImageFormatFlags](../chapters/sparsemem.md#VkSparseImageFormatFlags)

- [VkSparseMemoryBindFlags](../chapters/sparsemem.md#VkSparseMemoryBindFlags)

- [VkStencilFaceFlags](../chapters/fragops.md#VkStencilFaceFlags)

- [VkSubpassDescriptionFlags](../chapters/renderpass.md#VkSubpassDescriptionFlags)

### New Headers {#_new_headers}

- `vk_platform`

### New Enum Constants {#_new_enum_constants_5}

- [VK_ATTACHMENT_UNUSED](../chapters/renderpass.md#VK_ATTACHMENT_UNUSED)

- [VK_FALSE](../chapters/fundamentals.md#VK_FALSE)

- [VK_LOD_CLAMP_NONE](../chapters/samplers.md#VK_LOD_CLAMP_NONE)

- [VK_MAX_DESCRIPTION_SIZE](../chapters/extensions.md#VK_MAX_DESCRIPTION_SIZE)

- [VK_MAX_EXTENSION_NAME_SIZE](../chapters/extensions.md#VK_MAX_EXTENSION_NAME_SIZE)

- [VK_MAX_MEMORY_HEAPS](../chapters/memory.md#VK_MAX_MEMORY_HEAPS)

- [VK_MAX_MEMORY_TYPES](../chapters/memory.md#VK_MAX_MEMORY_TYPES)

- [VK_MAX_PHYSICAL_DEVICE_NAME_SIZE](../chapters/devsandqueues.md#VK_MAX_PHYSICAL_DEVICE_NAME_SIZE)

- [VK_QUEUE_FAMILY_IGNORED](../chapters/synchronization.md#VK_QUEUE_FAMILY_IGNORED)

- [VK_REMAINING_ARRAY_LAYERS](../chapters/resources.md#VK_REMAINING_ARRAY_LAYERS)

- [VK_REMAINING_MIP_LEVELS](../chapters/resources.md#VK_REMAINING_MIP_LEVELS)

- [VK_SUBPASS_EXTERNAL](../chapters/renderpass.md#VK_SUBPASS_EXTERNAL)

- [VK_TRUE](../chapters/fundamentals.md#VK_TRUE)

- [VK_UUID_SIZE](../chapters/devsandqueues.md#VK_UUID_SIZE)

- [VK_WHOLE_SIZE](../chapters/synchronization.md#VK_WHOLE_SIZE)

- Extending [VkResult](../chapters/fundamentals.md#VkResult):

  - [VK_ERROR_VALIDATION_FAILED](../chapters/fundamentals.md#VkResult)
