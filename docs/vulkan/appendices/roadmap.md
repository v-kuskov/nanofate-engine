# Vulkan Roadmap Milestones

Roadmap milestones are intended to be supported by mid-to-high-end smartphones, tablets, laptops, consoles, and desktop devices.

Each milestone indicates support for a set of extensions, features, limits, and formats across these devices, and should be supported by all such new hardware shipping by the end of the target year or shortly thereafter.

## Roadmap 2022

The Roadmap 2022 milestone is intended to be supported by newer mid-to-high-end devices shipping in 2022 or shortly thereafter across mainstream smartphone, tablet, laptop, console, and desktop devices.

### Required API Versions {#_required_api_versions}

This milestone requires Vulkan 1.3.

### Required Features {#_required_features}

The following core optional features are required to be supported:

- Vulkan 1.0 Optional Features

  - [`fullDrawIndexUint32`](../chapters/features.md#features-fullDrawIndexUint32)

  - [`imageCubeArray`](../chapters/features.md#features-imageCubeArray)

  - [`independentBlend`](../chapters/features.md#features-independentBlend)

  - [`sampleRateShading`](../chapters/features.md#features-sampleRateShading)

  - [`drawIndirectFirstInstance`](../chapters/features.md#features-drawIndirectFirstInstance)

  - [`depthClamp`](../chapters/features.md#features-depthClamp)

  - [`depthBiasClamp`](../chapters/features.md#features-depthBiasClamp)

  - [`samplerAnisotropy`](../chapters/features.md#features-samplerAnisotropy)

  - [`occlusionQueryPrecise`](../chapters/features.md#features-occlusionQueryPrecise)

  - [`fragmentStoresAndAtomics`](../chapters/features.md#features-fragmentStoresAndAtomics)

  - [`shaderStorageImageExtendedFormats`](../chapters/features.md#features-shaderStorageImageExtendedFormats)

  - [`shaderUniformBufferArrayDynamicIndexing`](../chapters/features.md#features-shaderUniformBufferArrayDynamicIndexing)

  - [`shaderSampledImageArrayDynamicIndexing`](../chapters/features.md#features-shaderSampledImageArrayDynamicIndexing)

  - [`shaderStorageBufferArrayDynamicIndexing`](../chapters/features.md#features-shaderStorageBufferArrayDynamicIndexing)

  - [`shaderStorageImageArrayDynamicIndexing`](../chapters/features.md#features-shaderStorageImageArrayDynamicIndexing)

- Vulkan 1.1 Optional Features

  - [`samplerYcbcrConversion`](../chapters/features.md#features-samplerYcbcrConversion)

- Vulkan 1.2 Optional Features

  - [`samplerMirrorClampToEdge`](../chapters/features.md#features-samplerMirrorClampToEdge)

  - [`descriptorIndexing`](../chapters/features.md#features-descriptorIndexing)

  - [`shaderUniformTexelBufferArrayDynamicIndexing`](../chapters/features.md#features-shaderUniformTexelBufferArrayDynamicIndexing)

  - [`shaderStorageTexelBufferArrayDynamicIndexing`](../chapters/features.md#features-shaderStorageTexelBufferArrayDynamicIndexing)

  - [`shaderUniformBufferArrayNonUniformIndexing`](../chapters/features.md#features-shaderUniformBufferArrayNonUniformIndexing)

  - [`shaderSampledImageArrayNonUniformIndexing`](../chapters/features.md#features-shaderSampledImageArrayNonUniformIndexing)

  - [`shaderStorageBufferArrayNonUniformIndexing`](../chapters/features.md#features-shaderStorageBufferArrayNonUniformIndexing)

  - [`shaderStorageImageArrayNonUniformIndexing`](../chapters/features.md#features-shaderStorageImageArrayNonUniformIndexing)

  - [`shaderUniformTexelBufferArrayNonUniformIndexing`](../chapters/features.md#features-shaderUniformTexelBufferArrayNonUniformIndexing)

  - [`shaderStorageTexelBufferArrayNonUniformIndexing`](../chapters/features.md#features-shaderStorageTexelBufferArrayNonUniformIndexing)

  - [`descriptorBindingSampledImageUpdateAfterBind`](../chapters/features.md#features-descriptorBindingSampledImageUpdateAfterBind)

  - [`descriptorBindingStorageImageUpdateAfterBind`](../chapters/features.md#features-descriptorBindingStorageImageUpdateAfterBind)

  - [`descriptorBindingStorageBufferUpdateAfterBind`](../chapters/features.md#features-descriptorBindingStorageBufferUpdateAfterBind)

  - [`descriptorBindingUniformTexelBufferUpdateAfterBind`](../chapters/features.md#features-descriptorBindingUniformTexelBufferUpdateAfterBind)

  - [`descriptorBindingStorageTexelBufferUpdateAfterBind`](../chapters/features.md#features-descriptorBindingStorageTexelBufferUpdateAfterBind)

  - [`descriptorBindingUpdateUnusedWhilePending`](../chapters/features.md#features-descriptorBindingUpdateUnusedWhilePending)

  - [`descriptorBindingPartiallyBound`](../chapters/features.md#features-descriptorBindingPartiallyBound)

  - [`descriptorBindingVariableDescriptorCount`](../chapters/features.md#features-descriptorBindingVariableDescriptorCount)

  - [`runtimeDescriptorArray`](../chapters/features.md#features-runtimeDescriptorArray)

  - [`scalarBlockLayout`](../chapters/features.md#features-scalarBlockLayout)

### Required Limits {#_required_limits}

The following core increased limits are **required**

  Limit Name                              Unsupported Limit   Core Limit     Milestone Limit                                  Limit Type^1^
  --------------------------------------- ------------------- -------------- ------------------------------------------------ ----------------------------
  `maxImageDimension1D`                   \-                  4096           8192                                             min
  `maxImageDimension2D`                   \-                  4096           8192                                             min
  `maxImageDimensionCube`                 \-                  4096           8192                                             min
  `maxImageArrayLayers`                   \-                  256            2048                                             min
  `maxUniformBufferRange`                 \-                  16384          65536                                            min
  `bufferImageGranularity`                \-                  131072         4096                                             max
  `maxPerStageDescriptorSamplers`         \-                  16             64                                               min
  `maxPerStageDescriptorUniformBuffers`   \-                  12             15                                               min
  `maxPerStageDescriptorStorageBuffers`   \-                  4              30                                               min
  `maxPerStageDescriptorSampledImages`    \-                  16             200                                              min
  `maxPerStageDescriptorStorageImages`    \-                  4              16                                               min
  `maxPerStageResources`                  \-                  128            200                                              min
  `maxDescriptorSetSamplers`              \-                  96             576                                              min, *n* × PerStage
  `maxDescriptorSetUniformBuffers`        \-                  72             90                                               min, *n* × PerStage
  `maxDescriptorSetStorageBuffers`        \-                  24             96                                               min, *n* × PerStage
  `maxDescriptorSetSampledImages`         \-                  96             1800                                             min, *n* × PerStage
  `maxDescriptorSetStorageImages`         \-                  24             144                                              min, *n* × PerStage
  `maxFragmentCombinedOutputResources`    \-                  4              16                                               min
  `maxComputeWorkGroupInvocations`        \-                  128            256                                              min
  `maxComputeWorkGroupSize`               \-                  (128,128,64)   (256,256,64)                                     min
  `subTexelPrecisionBits`                 \-                  4              8                                                min
  `mipmapPrecisionBits`                   \-                  4              6                                                min
  `maxSamplerLodBias`                     \-                  2              14                                               min
  `pointSizeGranularity`                  0.0                 1.0            0.125                                            max, fixed point increment
  `lineWidthGranularity`                  0.0                 1.0            0.5                                              max, fixed point increment
  `standardSampleLocations`               \-                  \-             [VK_TRUE](../chapters/fundamentals.md#VK_TRUE)   implementation-dependent
  `maxColorAttachments`                   \-                  4              7                                                min

  : Table 1. Vulkan 1.0 Limits

+-------------------------------+-------------------+----------------------------------------------------------------------------------+----------------------------------------------------------------------------------------------+--------------------------+
| Limit Name                    | Unsupported Limit | Core Limit                                                                       | Milestone Limit                                                                              | Limit Type^1^            |
+===============================+===================+==================================================================================+==============================================================================================+==========================+
| `subgroupSize`                | \-                | 1/4                                                                              | 4                                                                                            | implementation-dependent |
+-------------------------------+-------------------+----------------------------------------------------------------------------------+----------------------------------------------------------------------------------------------+--------------------------+
| `subgroupSupportedStages`     | \-                | [VK_SHADER_STAGE_COMPUTE_BIT](../chapters/pipelines.md#VkShaderStageFlagBits)    | [VK_SHADER_STAGE_COMPUTE_BIT](../chapters/pipelines.md#VkShaderStageFlagBits)\               | implementation-dependent |
|                               |                   |                                                                                  | [VK_SHADER_STAGE_FRAGMENT_BIT](../chapters/pipelines.md#VkShaderStageFlagBits)               |                          |
+-------------------------------+-------------------+----------------------------------------------------------------------------------+----------------------------------------------------------------------------------------------+--------------------------+
| `subgroupSupportedOperations` | \-                | [VK_SUBGROUP_FEATURE_BASIC_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits) | [VK_SUBGROUP_FEATURE_BASIC_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits)\            | implementation-dependent |
|                               |                   |                                                                                  | [VK_SUBGROUP_FEATURE_VOTE_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits)\             |                          |
|                               |                   |                                                                                  | [VK_SUBGROUP_FEATURE_ARITHMETIC_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits)\       |                          |
|                               |                   |                                                                                  | [VK_SUBGROUP_FEATURE_BALLOT_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits)\           |                          |
|                               |                   |                                                                                  | [VK_SUBGROUP_FEATURE_SHUFFLE_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits)\          |                          |
|                               |                   |                                                                                  | [VK_SUBGROUP_FEATURE_SHUFFLE_RELATIVE_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits)\ |                          |
|                               |                   |                                                                                  | [VK_SUBGROUP_FEATURE_QUAD_BIT](../chapters/limits.md#VkSubgroupFeatureFlagBits)              |                          |
+-------------------------------+-------------------+----------------------------------------------------------------------------------+----------------------------------------------------------------------------------------------+--------------------------+

: Table 2. Vulkan 1.1 Limits

  Limit Name                                               Unsupported Limit   Core Limit   Milestone Limit                                  Limit Type^1^
  -------------------------------------------------------- ------------------- ------------ ------------------------------------------------ --------------------------
  `shaderSignedZeroInfNanPreserveFloat16`                  \-                  \-           [VK_TRUE](../chapters/fundamentals.md#VK_TRUE)   implementation-dependent
  `shaderSignedZeroInfNanPreserveFloat32`                  \-                  \-           [VK_TRUE](../chapters/fundamentals.md#VK_TRUE)   implementation-dependent
  `maxPerStageDescriptorUpdateAfterBindInputAttachments`   0                   4            7                                                min

  : Table 3. Vulkan 1.2 Limits

  Limit Name          Unsupported Limit   Core Limit   Milestone Limit   Limit Type^1^
  ------------------- ------------------- ------------ ----------------- ---------------
  `maxSubgroupSize`   \-                  \-           4                 min

  : Table 4. Vulkan 1.3 Limits

### Required Extensions {#roadmap-2022-extensions}

The following extensions are **required**

[VK_KHR_global_priority](extensions.md#VK_KHR_global_priority)

## Roadmap 2024

The Roadmap 2024 milestone is intended to be supported by newer mid-to-high-end devices shipping in 2024 or shortly thereafter across mainstream smartphone, tablet, laptop, console, and desktop devices.

Two of the core aims of this roadmap profile are to enable developers to rely on a number of important rasterization and shader features have been available for a long time, but until now have not enjoyed wide support.

Shader features required include smaller types ([8/16-bit integers](../chapters/features.md#features-shaderInt8) and [16-bit floats](../chapters/features.md#features-shaderFloat16)), reconvergence guarantees for subgroup ops ([VK_KHR_shader_maximal_reconvergence](extensions.md#VK_KHR_shader_maximal_reconvergence) and [VK_KHR_shader_quad_control](extensions.md#VK_KHR_shader_quad_control)), and more consistent floating-point handling ([VK_KHR_shader_float_controls2](extensions.md#VK_KHR_shader_float_controls2) and [round-to-nearest-even for 32-/16-bit floats](../chapters/devsandqueues.md#limits-shaderRoundingModeRTEFloat32)). Rasterization features include requiring support for multi-draw indirect, shader draw parameters, 8-bit indices, better line rasterization definitions, and local reads when using dynamic rendering. A few other features have been added opportunistically, in lieu of shipping a Vulkan 1.4 in the same time frame, such as [push descriptors](extensions.md#VK_KHR_push_descriptor) and the various minor improvements included in [VK_KHR_maintenance5](extensions.md#VK_KHR_maintenance5).

### Required Milestones {#_required_milestones}

This milestone requires the Roadmap 2022 profile.

### Required Features {#_required_features_2}

The following core optional features are required to be supported:

- Vulkan 1.0 Optional Features

  - [`multiDrawIndirect`](../chapters/features.md#features-multiDrawIndirect)

  - [`shaderImageGatherExtended`](../chapters/features.md#features-shaderImageGatherExtended)

  - [`shaderInt16`](../chapters/features.md#features-shaderInt16)

- Vulkan 1.1 Optional Features

  - [`shaderDrawParameters`](../chapters/features.md#features-shaderDrawParameters)

  - [`storageBuffer16BitAccess`](../chapters/features.md#features-storageBuffer16BitAccess)

- Vulkan 1.2 Optional Features

  - [`shaderInt8`](../chapters/features.md#features-shaderInt8)

  - [`shaderFloat16`](../chapters/features.md#features-shaderFloat16)

  - [`storageBuffer8BitAccess`](../chapters/features.md#features-storageBuffer8BitAccess)

### Required Limits {#_required_limits_2}

The following core increased limits are **required**

  Limit Name                      Unsupported Limit   Core Limit   Profile Limit   Limit Type^1^
  ------------------------------- ------------------- ------------ --------------- ---------------
  `maxBoundDescriptorSets`        \-                  4            7               min
  `maxColorAttachments`           \-                  4            8               min
  `timestampComputeAndGraphics`   \-                  FALSE        TRUE            Boolean

  : Table 5. Vulkan 1.0 Limits

  Limit Name                       Unsupported Limit   Core Limit   Profile Limit   Limit Type^1^
  -------------------------------- ------------------- ------------ --------------- ---------------
  `shaderRoundingModeRTEFloat16`   \-                  FALSE        TRUE            Boolean
  `shaderRoundingModeRTEFloat32`   \-                  FALSE        TRUE            Boolean

  : Table 6. Vulkan 1.2 Limits

### Required Extensions {#roadmap-2024-extensions}

The following extensions are **required**

- [VK_KHR_dynamic_rendering_local_read](extensions.md#VK_KHR_dynamic_rendering_local_read)

- [VK_KHR_load_store_op_none](extensions.md#VK_KHR_load_store_op_none)

- [VK_KHR_shader_quad_control](extensions.md#VK_KHR_shader_quad_control)

- [VK_KHR_shader_maximal_reconvergence](extensions.md#VK_KHR_shader_maximal_reconvergence)

- [VK_KHR_shader_subgroup_uniform_control_flow](extensions.md#VK_KHR_shader_subgroup_uniform_control_flow)

- [VK_KHR_shader_subgroup_rotate](extensions.md#VK_KHR_shader_subgroup_rotate)

- [VK_KHR_shader_float_controls2](extensions.md#VK_KHR_shader_float_controls2)

- [VK_KHR_shader_expect_assume](extensions.md#VK_KHR_shader_expect_assume)

- [VK_KHR_line_rasterization](extensions.md#VK_KHR_line_rasterization)

- [VK_KHR_vertex_attribute_divisor](extensions.md#VK_KHR_vertex_attribute_divisor)

- [VK_KHR_index_type_uint8](extensions.md#VK_KHR_index_type_uint8)

- [VK_KHR_map_memory2](extensions.md#VK_KHR_map_memory2)

- [VK_KHR_maintenance5](extensions.md#VK_KHR_maintenance5)

- [VK_KHR_push_descriptor](extensions.md#VK_KHR_push_descriptor)

## Roadmap 2026

The Roadmap 2026 milestone is intended to be supported by newer mid-to-high-end devices shipping in 2026 or shortly thereafter across mainstream smartphone, tablet, laptop, console, and desktop devices.

This milestone raises the baseline feature support of Vulkan implementations as with prior milestones. In addition, this milestone makes guarantees about swapchain and presentation support for implementations.

Highlights of this roadmap include support for the following extensions:

- [VK_KHR_fragment_shading_rate](extensions.md#VK_KHR_fragment_shading_rate)

- [VK_KHR_shader_clock](extensions.md#VK_KHR_shader_clock)

- [VK_KHR_compute_shader_derivatives](extensions.md#VK_KHR_compute_shader_derivatives)

- [VK_KHR_cooperative_matrix](extensions.md#VK_KHR_cooperative_matrix)

- [VK_KHR_surface](extensions.md#VK_KHR_surface) and [VK_KHR_swapchain](extensions.md#VK_KHR_swapchain)

- [VK_KHR_present_mode_fifo_latest_ready](extensions.md#VK_KHR_present_mode_fifo_latest_ready)

- [VK_KHR_present_id2](extensions.md#VK_KHR_present_id2) and [VK_KHR_present_wait2](extensions.md#VK_KHR_present_wait2)

Several other extensions and limits are also required by this milestone as indicated below.

### Required Milestones {#_required_milestones_2}

This requires the Roadmap 2024 milestone.

### Required Versions {#_required_versions}

Vulkan 1.4 is required by this milestone.

### Required Features {#_required_features_3}

The following core optional features are required to be supported:

- Vulkan 1.4 Optional Features

  - [`hostImageCopy`](../chapters/features.md#features-hostImageCopy)

- [VK_KHR_robustness2](extensions.md#VK_KHR_robustness2) Features

  - [`robustBufferAccess2`](../chapters/features.md#features-robustBufferAccess2)

  - [`robustImageAccess2`](../chapters/features.md#features-robustImageAccess2)

  - [`nullDescriptor`](../chapters/features.md#features-nullDescriptor)

### Required Limits {#_required_limits_3}

The following core increased limits are **required**

  Limit Name                                          Core    2026    Limit Type^1^
  --------------------------------------------------- ------- ------- ---------------
  `maxPerStageDescriptorUniformBuffers`               15      200     min
  `maxPerStageDescriptorStorageBuffers`               4       200     min
  `maxPerStageDescriptorInputAttachments`             4       8       min
  `maxDescriptorSetStorageBuffers`                    96      1800    min
  `maxDescriptorSetUniformBuffers`                    96      1800    min
  `maxDescriptorSetInputAttachments`                  4       8       min
  `maxVertexOutputComponents`                         64      124     min
  `maxTessellationControlPerVertexInputComponents`    64      128     min
  `maxTessellationControlPerVertexOutputComponents`   64      128     min
  `maxTessellationControlTotalOutputComponents`       2048    4096    min
  `maxTessellationEvaluationInputComponents`          64      128     min
  `maxTessellationEvaluationOutputComponents`         64      128     min
  `maxGeometryOutputComponents`                       64      128     min
  `maxFragmentInputComponents`                        64      112     min
  `maxFragmentOutputAttachments`                      4       8       min
  `maxComputeSharedMemorySize`                        16384   32768   min
  `subPixelPrecisionBits`                             4       8       min
  `maxViewportDimensions.width`                       7680    8192    min
  `maxViewportDimensions.height`                      7680    8192    min
  `maxFramebufferWidth`                               7680    8192    min
  `maxFramebufferHeight`                              7680    8192    min

  : Table 7. Vulkan 1.0 Limits

### Required Extensions {#roadmap-2026-extensions}

The following extensions are **required**

- [VK_KHR_robustness2](extensions.md#VK_KHR_robustness2)

- [VK_KHR_pipeline_binary](extensions.md#VK_KHR_pipeline_binary)

- [VK_KHR_fragment_shading_rate](extensions.md#VK_KHR_fragment_shading_rate)

- [VK_KHR_shader_clock](extensions.md#VK_KHR_shader_clock)

- [VK_KHR_workgroup_memory_explicit_layout](extensions.md#VK_KHR_workgroup_memory_explicit_layout)

- [VK_KHR_compute_shader_derivatives](extensions.md#VK_KHR_compute_shader_derivatives)

- [VK_KHR_maintenance7](extensions.md#VK_KHR_maintenance7)

- [VK_KHR_maintenance8](extensions.md#VK_KHR_maintenance8)

- [VK_KHR_maintenance9](extensions.md#VK_KHR_maintenance9)

- [VK_KHR_depth_clamp_zero_one](extensions.md#VK_KHR_depth_clamp_zero_one)

- [VK_KHR_copy_memory_indirect](extensions.md#VK_KHR_copy_memory_indirect)

- [VK_KHR_shader_untyped_pointers](extensions.md#VK_KHR_shader_untyped_pointers)

- [VK_KHR_surface](extensions.md#VK_KHR_surface)

- [VK_KHR_swapchain](extensions.md#VK_KHR_swapchain)

- [VK_KHR_present_mode_fifo_latest_ready](extensions.md#VK_KHR_present_mode_fifo_latest_ready)

- [VK_KHR_present_id2](extensions.md#VK_KHR_present_id2)

- [VK_KHR_present_wait2](extensions.md#VK_KHR_present_wait2)

- [VK_KHR_surface_maintenance1](extensions.md#VK_KHR_surface_maintenance1)

- [VK_KHR_swapchain_maintenance1](extensions.md#VK_KHR_swapchain_maintenance1)

- [VK_KHR_cooperative_matrix](extensions.md#VK_KHR_cooperative_matrix)
