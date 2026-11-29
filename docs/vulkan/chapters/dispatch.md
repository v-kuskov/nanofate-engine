# Dispatching Commands

The *dispatching commands* described in this chapter provoke work in a compute pipeline. Dispatching commands are recorded into a command buffer and when executed by a queue, will produce work which executes according to the bound compute pipeline. A compute pipeline **must** be bound to a command buffer before any dispatching commands are recorded in that command buffer.

To record a dispatch, call:

    // Provided by VK_VERSION_1_0
    void vkCmdDispatch(
        VkCommandBuffer                             commandBuffer,
        uint32_t                                    groupCountX,
        uint32_t                                    groupCountY,
        uint32_t                                    groupCountZ);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `groupCountX` is the number of local workgroups to dispatch in the X dimension.

- `groupCountY` is the number of local workgroups to dispatch in the Y dimension.

- `groupCountZ` is the number of local workgroups to dispatch in the Z dimension.

When the command is executed, a global workgroup consisting of `groupCountX` × `groupCountY` × `groupCountZ` local workgroups is assembled.

## Valid Usage

- VUID-vkCmdDispatch-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdDispatch-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdDispatch-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdDispatch-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatch-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatch-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatch-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatch-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdDispatch-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatch-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatch-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatch-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatch-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdDispatch-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdDispatch-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdDispatch-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdDispatch-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatch-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatch-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatch-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdDispatch-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatch-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatch-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdDispatch-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdDispatch-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdDispatch-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatch-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdDispatch-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdDispatch-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdDispatch-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdDispatch-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatch-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatch-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatch-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatch-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdDispatch-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdDispatch-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdDispatch-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdDispatch-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdDispatch-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatch-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatch-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatch-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatch-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatch-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatch-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatch-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatch-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatch-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatch-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdDispatch-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatch-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatch-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatch-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdDispatch-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdDispatch-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdDispatch-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdDispatch-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdDispatch-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdDispatch-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdDispatch-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdDispatch-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdDispatch-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdDispatch-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdDispatch-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdDispatch-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdDispatch-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdDispatch-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdDispatch-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdDispatch-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdDispatch-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdDispatch-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdDispatch-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdDispatch-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatch-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatch-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdDispatch-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatch-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatch-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdDispatch-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdDispatch-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatch-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatch-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatch-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdDispatch-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdDispatch-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdDispatch-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatch-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatch-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdDispatch-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatch-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdDispatch-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdDispatch-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdDispatch-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatch-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatch-None-10672\
  If the [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is not enabled, this command **must** be called outside of a render pass instance

- VUID-vkCmdDispatch-aspectMask-10673\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, and if the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command writes to a variable of storage class `Storage` `Class` `TileAttachmentQCOM`, the corresponding [VkImageView](resources.md#VkImageView) used **must** not have been created with an `aspectMask` that contains [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdDispatch-None-10674\
  If the [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, the [tileShadingPerTileDispatch](features.md#features-tileShadingPerTileDispatch) feature **must** be enabled

- VUID-vkCmdDispatch-None-10675\
  Memory backing image subresources used as [tile attachments](renderpass.md#renderpass-tile-shading-attachment-access) in the current render pass **must** not be written in any way other than as a tile attachment by this command

- VUID-vkCmdDispatch-None-10676\
  If any recorded command in the current subpass will write to an image subresource as a [tile attachment](renderpass.md#renderpass-tile-shading-attachment-access), this command **must** not read from the memory backing that image subresource in any other way than as a tile attachment

- VUID-vkCmdDispatch-None-10743\
  If there is no bound compute pipeline, a valid `VkShaderEXT` **must** be bound to the [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits) stage

<!-- -->

- VUID-vkCmdDispatch-commandBuffer-02712\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource written to by the `VkPipeline` object bound to the pipeline bind point used by this command **must** not be an unprotected resource

- VUID-vkCmdDispatch-commandBuffer-02713\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, pipeline stages other than the framebuffer-space and compute stages in the `VkPipeline` object bound to the pipeline bind point used by this command **must** not write to any resource

- VUID-vkCmdDispatch-commandBuffer-04617\
  If any of the shader stages of the `VkPipeline` bound to the pipeline bind point used by this command uses the [`RayQueryKHR`](../appendices/spirvenv.md#spirvenv-capabilities-table-RayQueryKHR) capability, then `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdDispatch-groupCountX-00386\
  `groupCountX` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\]

- VUID-vkCmdDispatch-groupCountY-00387\
  `groupCountY` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\]

- VUID-vkCmdDispatch-groupCountZ-00388\
  `groupCountZ` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\]

## Valid Usage (Implicit)

- VUID-vkCmdDispatch-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdDispatch-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdDispatch-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdDispatch-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdDispatch-videocoding\
  This command **must** only be called outside of a video coding scope

## Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

## Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

## Conditional Rendering

vkCmdDispatch is affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

`VkDispatchIndirect2InfoKHR` is defined as:

    // Provided by VK_KHR_device_address_commands
    typedef struct VkDispatchIndirect2InfoKHR {
        VkStructureType             sType;
        const void*                 pNext;
        VkDeviceAddressRangeKHR     addressRange;
        VkAddressCommandFlagsKHR    addressFlags;
    } VkDispatchIndirect2InfoKHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `addressRange` is the [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) containing dispatch parameters.

- `addressFlags` is a [VkAddressCommandFlagsKHR](fundamentals.md#VkAddressCommandFlagsKHR) value defining the flags for the address range.

## Valid Usage

- VUID-VkDispatchIndirect2InfoKHR-addressRange-13097\
  If the range specified by `addressRange` is not bound completely to memory when accessed, `addressFlags` **must** not include [VK_ADDRESS_COMMAND_FULLY_BOUND_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDispatchIndirect2InfoKHR-addressRange-13098\
  If the buffer from which the range specified by `addressRange` was queried was created with [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `addressFlags` **must** include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDispatchIndirect2InfoKHR-addressRange-13099\
  If the buffer from which the range specified by `addressRange` was queried was created without [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `addressFlags` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDispatchIndirect2InfoKHR-addressFlags-13100\
  `addressFlags` **must** not include both [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDispatchIndirect2InfoKHR-addressRange-13122\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `addressRange`, was created with [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `addressFlags` **must** include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDispatchIndirect2InfoKHR-addressRange-13123\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `addressRange`, was created without [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `addressFlags` **must** not include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDispatchIndirect2InfoKHR-addressFlags-13101\
  `addressFlags` **must** not include both [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDispatchIndirect2InfoKHR-addressRange-13124\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `addressRange`, was created with [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `addressFlags` **must** include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDispatchIndirect2InfoKHR-addressRange-13125\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `addressRange`, was created without [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `addressFlags` **must** not include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDispatchIndirect2InfoKHR-addressRange-13107\
  The buffer from which `addressRange` was queried **must** have been created with [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag

- VUID-VkDispatchIndirect2InfoKHR-protectedNoFault-13108\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, the buffer from which `addressRange` was queried **must** not have been created with [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits)

- VUID-VkDispatchIndirect2InfoKHR-addressRange-13109\
  `addressRange.address` **must** be a multiple of 4

## Valid Usage (Implicit)

- VUID-VkDispatchIndirect2InfoKHR-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_DISPATCH_INDIRECT_2_INFO_KHR](fundamentals.md#VkStructureType)

- VUID-VkDispatchIndirect2InfoKHR-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkDispatchIndirect2InfoKHR-addressFlags-parameter\
  If `addressFlags` is not `0`, `addressFlags` **must** be a valid combination of [VkAddressCommandFlagBitsKHR](fundamentals.md#VkAddressCommandFlagBitsKHR) values

To record an indirect dispatching command, call:

    // Provided by VK_KHR_device_address_commands
    void vkCmdDispatchIndirect2KHR(
        VkCommandBuffer                             commandBuffer,
        const VkDispatchIndirect2InfoKHR*           pInfo);

- `commandBuffer` is the command buffer into which the command is recorded.

- `pInfo` is a pointer to a [VkDispatchIndirect2InfoKHR](#VkDispatchIndirect2InfoKHR) structure defining parameters of this command.

`vkCmdDispatchIndirect2KHR` behaves similarly to [vkCmdDispatchIndirect](#vkCmdDispatchIndirect) except that the parameters, encoded in a [VkDispatchIndirectCommand](#VkDispatchIndirectCommand) structure, are read by the device from an address range during execution.

## Valid Usage

- VUID-vkCmdDispatchIndirect2KHR-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdDispatchIndirect2KHR-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdDispatchIndirect2KHR-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdDispatchIndirect2KHR-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdDispatchIndirect2KHR-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdDispatchIndirect2KHR-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdDispatchIndirect2KHR-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdDispatchIndirect2KHR-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdDispatchIndirect2KHR-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdDispatchIndirect2KHR-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchIndirect2KHR-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchIndirect2KHR-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdDispatchIndirect2KHR-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdDispatchIndirect2KHR-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdDispatchIndirect2KHR-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchIndirect2KHR-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdDispatchIndirect2KHR-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdDispatchIndirect2KHR-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdDispatchIndirect2KHR-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdDispatchIndirect2KHR-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchIndirect2KHR-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchIndirect2KHR-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchIndirect2KHR-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchIndirect2KHR-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdDispatchIndirect2KHR-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdDispatchIndirect2KHR-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdDispatchIndirect2KHR-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdDispatchIndirect2KHR-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdDispatchIndirect2KHR-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchIndirect2KHR-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchIndirect2KHR-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchIndirect2KHR-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchIndirect2KHR-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchIndirect2KHR-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchIndirect2KHR-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchIndirect2KHR-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdDispatchIndirect2KHR-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchIndirect2KHR-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchIndirect2KHR-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchIndirect2KHR-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdDispatchIndirect2KHR-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdDispatchIndirect2KHR-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdDispatchIndirect2KHR-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdDispatchIndirect2KHR-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdDispatchIndirect2KHR-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdDispatchIndirect2KHR-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdDispatchIndirect2KHR-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdDispatchIndirect2KHR-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdDispatchIndirect2KHR-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdDispatchIndirect2KHR-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdDispatchIndirect2KHR-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdDispatchIndirect2KHR-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdDispatchIndirect2KHR-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdDispatchIndirect2KHR-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdDispatchIndirect2KHR-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdDispatchIndirect2KHR-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdDispatchIndirect2KHR-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdDispatchIndirect2KHR-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdDispatchIndirect2KHR-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdDispatchIndirect2KHR-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchIndirect2KHR-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchIndirect2KHR-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdDispatchIndirect2KHR-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchIndirect2KHR-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchIndirect2KHR-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdDispatchIndirect2KHR-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdDispatchIndirect2KHR-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchIndirect2KHR-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchIndirect2KHR-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchIndirect2KHR-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdDispatchIndirect2KHR-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdDispatchIndirect2KHR-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdDispatchIndirect2KHR-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchIndirect2KHR-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchIndirect2KHR-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdDispatchIndirect2KHR-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchIndirect2KHR-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdDispatchIndirect2KHR-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdDispatchIndirect2KHR-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdDispatchIndirect2KHR-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchIndirect2KHR-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchIndirect2KHR-commandBuffer-13049\
  `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdDispatchIndirect2KHR-pInfo-13050\
  `pInfo->addressRange.size` **must** be greater than or equal to `sizeof`(VkDispatchIndirectCommand)

## Valid Usage (Implicit)

- VUID-vkCmdDispatchIndirect2KHR-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdDispatchIndirect2KHR-pInfo-parameter\
  `pInfo` **must** be a valid pointer to a valid [VkDispatchIndirect2InfoKHR](#VkDispatchIndirect2InfoKHR) structure

- VUID-vkCmdDispatchIndirect2KHR-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdDispatchIndirect2KHR-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdDispatchIndirect2KHR-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdDispatchIndirect2KHR-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdDispatchIndirect2KHR-videocoding\
  This command **must** only be called outside of a video coding scope

## Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

## Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

## Conditional Rendering

vkCmdDispatchIndirect2KHR is affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To record an indirect dispatching command, call:

    // Provided by VK_VERSION_1_0
    void vkCmdDispatchIndirect(
        VkCommandBuffer                             commandBuffer,
        VkBuffer                                    buffer,
        VkDeviceSize                                offset);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `buffer` is the buffer containing dispatch parameters.

- `offset` is the byte offset into `buffer` where parameters begin.

`vkCmdDispatchIndirect` behaves similarly to [vkCmdDispatch](#vkCmdDispatch) except that the parameters are read by the device from a buffer during execution. The parameters of the dispatch are encoded in a [VkDispatchIndirectCommand](#VkDispatchIndirectCommand) structure taken from `buffer` starting at `offset`.

## Valid Usage

- VUID-vkCmdDispatchIndirect-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdDispatchIndirect-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdDispatchIndirect-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdDispatchIndirect-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchIndirect-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchIndirect-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchIndirect-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchIndirect-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdDispatchIndirect-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdDispatchIndirect-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdDispatchIndirect-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdDispatchIndirect-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdDispatchIndirect-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchIndirect-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdDispatchIndirect-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchIndirect-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchIndirect-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdDispatchIndirect-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdDispatchIndirect-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdDispatchIndirect-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchIndirect-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdDispatchIndirect-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdDispatchIndirect-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdDispatchIndirect-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdDispatchIndirect-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchIndirect-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchIndirect-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchIndirect-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchIndirect-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdDispatchIndirect-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdDispatchIndirect-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdDispatchIndirect-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdDispatchIndirect-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdDispatchIndirect-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchIndirect-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchIndirect-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchIndirect-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchIndirect-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchIndirect-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchIndirect-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchIndirect-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchIndirect-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchIndirect-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdDispatchIndirect-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchIndirect-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchIndirect-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchIndirect-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdDispatchIndirect-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdDispatchIndirect-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdDispatchIndirect-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdDispatchIndirect-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdDispatchIndirect-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdDispatchIndirect-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdDispatchIndirect-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdDispatchIndirect-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdDispatchIndirect-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdDispatchIndirect-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdDispatchIndirect-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdDispatchIndirect-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdDispatchIndirect-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdDispatchIndirect-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdDispatchIndirect-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdDispatchIndirect-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdDispatchIndirect-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdDispatchIndirect-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdDispatchIndirect-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdDispatchIndirect-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchIndirect-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchIndirect-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdDispatchIndirect-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchIndirect-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchIndirect-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdDispatchIndirect-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdDispatchIndirect-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchIndirect-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchIndirect-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchIndirect-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdDispatchIndirect-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdDispatchIndirect-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdDispatchIndirect-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchIndirect-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchIndirect-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdDispatchIndirect-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchIndirect-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdDispatchIndirect-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdDispatchIndirect-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdDispatchIndirect-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchIndirect-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchIndirect-None-10672\
  If the [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is not enabled, this command **must** be called outside of a render pass instance

- VUID-vkCmdDispatchIndirect-aspectMask-10673\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, and if the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command writes to a variable of storage class `Storage` `Class` `TileAttachmentQCOM`, the corresponding [VkImageView](resources.md#VkImageView) used **must** not have been created with an `aspectMask` that contains [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdDispatchIndirect-None-10674\
  If the [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, the [tileShadingPerTileDispatch](features.md#features-tileShadingPerTileDispatch) feature **must** be enabled

- VUID-vkCmdDispatchIndirect-None-10675\
  Memory backing image subresources used as [tile attachments](renderpass.md#renderpass-tile-shading-attachment-access) in the current render pass **must** not be written in any way other than as a tile attachment by this command

- VUID-vkCmdDispatchIndirect-None-10676\
  If any recorded command in the current subpass will write to an image subresource as a [tile attachment](renderpass.md#renderpass-tile-shading-attachment-access), this command **must** not read from the memory backing that image subresource in any other way than as a tile attachment

- VUID-vkCmdDispatchIndirect-None-10743\
  If there is no bound compute pipeline, a valid `VkShaderEXT` **must** be bound to the [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits) stage

<!-- -->

- VUID-vkCmdDispatchIndirect-buffer-02708\
  If `buffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdDispatchIndirect-buffer-02709\
  `buffer` **must** have been created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchIndirect-offset-02710\
  `offset` **must** be a multiple of `4`

- VUID-vkCmdDispatchIndirect-commandBuffer-02711\
  `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdDispatchIndirect-offset-00407\
  The sum of `offset` and the size of `VkDispatchIndirectCommand` **must** be less than or equal to the size of `buffer`

## Valid Usage (Implicit)

- VUID-vkCmdDispatchIndirect-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdDispatchIndirect-buffer-parameter\
  `buffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdDispatchIndirect-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdDispatchIndirect-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdDispatchIndirect-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdDispatchIndirect-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdDispatchIndirect-commonparent\
  Both of `buffer`, and `commandBuffer` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

## Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

## Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

## Conditional Rendering

vkCmdDispatchIndirect is affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkDispatchIndirectCommand` structure is defined as:

    // Provided by VK_VERSION_1_0
    typedef struct VkDispatchIndirectCommand {
        uint32_t    x;
        uint32_t    y;
        uint32_t    z;
    } VkDispatchIndirectCommand;

- `x` is the number of local workgroups to dispatch in the X dimension.

- `y` is the number of local workgroups to dispatch in the Y dimension.

- `z` is the number of local workgroups to dispatch in the Z dimension.

The members of `VkDispatchIndirectCommand` have the same meaning as the corresponding parameters of [vkCmdDispatch](#vkCmdDispatch).

## Valid Usage

- VUID-VkDispatchIndirectCommand-x-00417\
  `x` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\]

- VUID-VkDispatchIndirectCommand-y-00418\
  `y` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\]

- VUID-VkDispatchIndirectCommand-z-00419\
  `z` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\]

To record a dispatch using non-zero base values for the components of `WorkgroupId`, call:

    // Provided by VK_VERSION_1_1
    void vkCmdDispatchBase(
        VkCommandBuffer                             commandBuffer,
        uint32_t                                    baseGroupX,
        uint32_t                                    baseGroupY,
        uint32_t                                    baseGroupZ,
        uint32_t                                    groupCountX,
        uint32_t                                    groupCountY,
        uint32_t                                    groupCountZ);

    // Provided by VK_KHR_device_group
    // Equivalent to vkCmdDispatchBase
    void vkCmdDispatchBaseKHR(
        VkCommandBuffer                             commandBuffer,
        uint32_t                                    baseGroupX,
        uint32_t                                    baseGroupY,
        uint32_t                                    baseGroupZ,
        uint32_t                                    groupCountX,
        uint32_t                                    groupCountY,
        uint32_t                                    groupCountZ);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `baseGroupX` is the start value for the X component of `WorkgroupId`.

- `baseGroupY` is the start value for the Y component of `WorkgroupId`.

- `baseGroupZ` is the start value for the Z component of `WorkgroupId`.

- `groupCountX` is the number of local workgroups to dispatch in the X dimension.

- `groupCountY` is the number of local workgroups to dispatch in the Y dimension.

- `groupCountZ` is the number of local workgroups to dispatch in the Z dimension.

When the command is executed, a global workgroup consisting of `groupCountX` × `groupCountY` × `groupCountZ` local workgroups is assembled, with `WorkgroupId` values ranging from \[`baseGroup*`, `baseGroup*` + `groupCount*`) in each component. [vkCmdDispatch](#vkCmdDispatch) is equivalent to `vkCmdDispatchBase(0,0,0,groupCountX,groupCountY,groupCountZ)`.

## Valid Usage

- VUID-vkCmdDispatchBase-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdDispatchBase-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdDispatchBase-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdDispatchBase-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchBase-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchBase-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchBase-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchBase-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdDispatchBase-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchBase-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchBase-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchBase-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchBase-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdDispatchBase-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdDispatchBase-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdDispatchBase-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdDispatchBase-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchBase-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchBase-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchBase-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdDispatchBase-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchBase-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchBase-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdDispatchBase-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdDispatchBase-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdDispatchBase-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchBase-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdDispatchBase-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdDispatchBase-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdDispatchBase-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdDispatchBase-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchBase-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchBase-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchBase-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchBase-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdDispatchBase-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdDispatchBase-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdDispatchBase-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdDispatchBase-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdDispatchBase-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchBase-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchBase-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchBase-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchBase-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchBase-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchBase-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchBase-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchBase-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchBase-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchBase-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdDispatchBase-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchBase-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchBase-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchBase-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdDispatchBase-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdDispatchBase-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdDispatchBase-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdDispatchBase-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdDispatchBase-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdDispatchBase-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdDispatchBase-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdDispatchBase-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdDispatchBase-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdDispatchBase-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdDispatchBase-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdDispatchBase-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdDispatchBase-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdDispatchBase-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdDispatchBase-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdDispatchBase-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdDispatchBase-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdDispatchBase-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdDispatchBase-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdDispatchBase-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchBase-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchBase-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdDispatchBase-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchBase-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchBase-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdDispatchBase-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdDispatchBase-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchBase-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchBase-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchBase-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdDispatchBase-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdDispatchBase-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdDispatchBase-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchBase-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchBase-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdDispatchBase-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchBase-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdDispatchBase-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdDispatchBase-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdDispatchBase-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchBase-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchBase-None-10672\
  If the [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is not enabled, this command **must** be called outside of a render pass instance

- VUID-vkCmdDispatchBase-aspectMask-10673\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, and if the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command writes to a variable of storage class `Storage` `Class` `TileAttachmentQCOM`, the corresponding [VkImageView](resources.md#VkImageView) used **must** not have been created with an `aspectMask` that contains [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdDispatchBase-None-10674\
  If the [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, the [tileShadingPerTileDispatch](features.md#features-tileShadingPerTileDispatch) feature **must** be enabled

- VUID-vkCmdDispatchBase-None-10675\
  Memory backing image subresources used as [tile attachments](renderpass.md#renderpass-tile-shading-attachment-access) in the current render pass **must** not be written in any way other than as a tile attachment by this command

- VUID-vkCmdDispatchBase-None-10676\
  If any recorded command in the current subpass will write to an image subresource as a [tile attachment](renderpass.md#renderpass-tile-shading-attachment-access), this command **must** not read from the memory backing that image subresource in any other way than as a tile attachment

- VUID-vkCmdDispatchBase-None-10743\
  If there is no bound compute pipeline, a valid `VkShaderEXT` **must** be bound to the [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits) stage

<!-- -->

- VUID-vkCmdDispatchBase-commandBuffer-02712\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource written to by the `VkPipeline` object bound to the pipeline bind point used by this command **must** not be an unprotected resource

- VUID-vkCmdDispatchBase-commandBuffer-02713\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, pipeline stages other than the framebuffer-space and compute stages in the `VkPipeline` object bound to the pipeline bind point used by this command **must** not write to any resource

- VUID-vkCmdDispatchBase-commandBuffer-04617\
  If any of the shader stages of the `VkPipeline` bound to the pipeline bind point used by this command uses the [`RayQueryKHR`](../appendices/spirvenv.md#spirvenv-capabilities-table-RayQueryKHR) capability, then `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdDispatchBase-baseGroupX-00421\
  `baseGroupX` **must** be less than `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\]

- VUID-vkCmdDispatchBase-baseGroupX-00422\
  `baseGroupY` **must** be less than `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\]

- VUID-vkCmdDispatchBase-baseGroupZ-00423\
  `baseGroupZ` **must** be less than `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\]

- VUID-vkCmdDispatchBase-groupCountX-00424\
  `groupCountX` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\] minus `baseGroupX`

- VUID-vkCmdDispatchBase-groupCountY-00425\
  `groupCountY` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\] minus `baseGroupY`

- VUID-vkCmdDispatchBase-groupCountZ-00426\
  `groupCountZ` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\] minus `baseGroupZ`

- VUID-vkCmdDispatchBase-baseGroupX-00427\
  If any of `baseGroupX`, `baseGroupY`, or `baseGroupZ` are not zero, then the bound compute pipeline **must** have been created with the [VK_PIPELINE_CREATE_DISPATCH_BASE_BIT](pipelines.md#VkPipelineCreateFlagBits) flag or the bound compute shader object **must** have been created with the [VK_SHADER_CREATE_DISPATCH_BASE_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag

## Valid Usage (Implicit)

- VUID-vkCmdDispatchBase-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdDispatchBase-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdDispatchBase-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdDispatchBase-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdDispatchBase-videocoding\
  This command **must** only be called outside of a video coding scope

## Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

## Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

## Conditional Rendering

vkCmdDispatchBase is affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To record an area-based dispatch, call:

    // Provided by VK_QCOM_tile_shading
    void vkCmdDispatchTileQCOM(
        VkCommandBuffer                             commandBuffer,
        const VkDispatchTileInfoQCOM*               pDispatchTileInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pDispatchTileInfo` is a pointer to a [VkDispatchTileInfoQCOM](#VkDispatchTileInfoQCOM) structure containing information about the area-based dispatch.

This command operates in the [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model), invoking a separate dispatch for each *covered tile*. The global workgroup count and local workgroup size of each dispatch are defined by the implementation to efficiently iterate over a uniform grid of pixel blocks within the area of its *active tile*.

Each shader invocation operates on a single pixel block and its size is determined by the shader's tiling rate, which **must** be defined by shaders executed by this command. The `TileShadingRateQCOM` execution mode operand defines the shader's tiling rate. Its `x` and `y` **must** be a power of two and less than or equal to the [maxTileShadingRate](limits.md#limits-maxTileShadingRate) limit. Its `z` **must** be less than or equal to the active tile's depth as reported by [VK_QCOM_tile_properties](../appendices/extensions.md#VK_QCOM_tile_properties), and [VkTilePropertiesQCOM](renderpass.md#VkTilePropertiesQCOM).tileSize.z % `TileShadingRateQCOM`::`z` **must** equal `0`.

The start location of the shader invocation's pixel block is vec3(`TileOffsetQCOM`, 0) + (`GlobalInvocationId` \* `TileShadingRateQCOM`).

Shader invocations **can** perform tile attachment load/store operations at any location within the *active tile*, but the most efficient access **may** be limited to fragment locations within and local to the shader invocation's pixel block.

## Valid Usage

- VUID-vkCmdDispatchTileQCOM-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdDispatchTileQCOM-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdDispatchTileQCOM-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdDispatchTileQCOM-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchTileQCOM-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchTileQCOM-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchTileQCOM-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdDispatchTileQCOM-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdDispatchTileQCOM-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchTileQCOM-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchTileQCOM-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchTileQCOM-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchTileQCOM-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdDispatchTileQCOM-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdDispatchTileQCOM-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdDispatchTileQCOM-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdDispatchTileQCOM-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchTileQCOM-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchTileQCOM-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdDispatchTileQCOM-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdDispatchTileQCOM-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchTileQCOM-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdDispatchTileQCOM-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdDispatchTileQCOM-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdDispatchTileQCOM-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdDispatchTileQCOM-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchTileQCOM-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdDispatchTileQCOM-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdDispatchTileQCOM-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdDispatchTileQCOM-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdDispatchTileQCOM-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchTileQCOM-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchTileQCOM-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchTileQCOM-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdDispatchTileQCOM-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdDispatchTileQCOM-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdDispatchTileQCOM-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdDispatchTileQCOM-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdDispatchTileQCOM-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdDispatchTileQCOM-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchTileQCOM-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchTileQCOM-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdDispatchTileQCOM-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdDispatchTileQCOM-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchTileQCOM-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdDispatchTileQCOM-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchTileQCOM-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchTileQCOM-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdDispatchTileQCOM-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdDispatchTileQCOM-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdDispatchTileQCOM-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchTileQCOM-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdDispatchTileQCOM-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdDispatchTileQCOM-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdDispatchTileQCOM-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdDispatchTileQCOM-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdDispatchTileQCOM-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdDispatchTileQCOM-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdDispatchTileQCOM-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdDispatchTileQCOM-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdDispatchTileQCOM-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdDispatchTileQCOM-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdDispatchTileQCOM-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdDispatchTileQCOM-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdDispatchTileQCOM-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdDispatchTileQCOM-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdDispatchTileQCOM-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdDispatchTileQCOM-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdDispatchTileQCOM-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdDispatchTileQCOM-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdDispatchTileQCOM-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdDispatchTileQCOM-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdDispatchTileQCOM-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchTileQCOM-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchTileQCOM-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdDispatchTileQCOM-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdDispatchTileQCOM-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdDispatchTileQCOM-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdDispatchTileQCOM-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdDispatchTileQCOM-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchTileQCOM-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchTileQCOM-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdDispatchTileQCOM-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdDispatchTileQCOM-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdDispatchTileQCOM-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdDispatchTileQCOM-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchTileQCOM-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchTileQCOM-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdDispatchTileQCOM-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdDispatchTileQCOM-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdDispatchTileQCOM-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdDispatchTileQCOM-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdDispatchTileQCOM-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchTileQCOM-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdDispatchTileQCOM-None-10672\
  If the [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is not enabled, this command **must** be called outside of a render pass instance

- VUID-vkCmdDispatchTileQCOM-aspectMask-10673\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, and if the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command writes to a variable of storage class `Storage` `Class` `TileAttachmentQCOM`, the corresponding [VkImageView](resources.md#VkImageView) used **must** not have been created with an `aspectMask` that contains [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdDispatchTileQCOM-None-10674\
  If the [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, the [tileShadingPerTileDispatch](features.md#features-tileShadingPerTileDispatch) feature **must** be enabled

- VUID-vkCmdDispatchTileQCOM-None-10675\
  Memory backing image subresources used as [tile attachments](renderpass.md#renderpass-tile-shading-attachment-access) in the current render pass **must** not be written in any way other than as a tile attachment by this command

- VUID-vkCmdDispatchTileQCOM-None-10676\
  If any recorded command in the current subpass will write to an image subresource as a [tile attachment](renderpass.md#renderpass-tile-shading-attachment-access), this command **must** not read from the memory backing that image subresource in any other way than as a tile attachment

- VUID-vkCmdDispatchTileQCOM-None-10743\
  If there is no bound compute pipeline, a valid `VkShaderEXT` **must** be bound to the [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits) stage

<!-- -->

- VUID-vkCmdDispatchTileQCOM-commandBuffer-02712\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource written to by the `VkPipeline` object bound to the pipeline bind point used by this command **must** not be an unprotected resource

- VUID-vkCmdDispatchTileQCOM-commandBuffer-02713\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, pipeline stages other than the framebuffer-space and compute stages in the `VkPipeline` object bound to the pipeline bind point used by this command **must** not write to any resource

- VUID-vkCmdDispatchTileQCOM-commandBuffer-04617\
  If any of the shader stages of the `VkPipeline` bound to the pipeline bind point used by this command uses the [`RayQueryKHR`](../appendices/spirvenv.md#spirvenv-capabilities-table-RayQueryKHR) capability, then `commandBuffer` **must** not be a protected command buffer

- VUID-vkCmdDispatchTileQCOM-None-10668\
  When this command is recorded [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) **must** be enabled

- VUID-vkCmdDispatchTileQCOM-None-10669\
  The [tileShadingDispatchTile](features.md#features-tileShadingDispatchTile) feature **must** be enabled

## Valid Usage (Implicit)

- VUID-vkCmdDispatchTileQCOM-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdDispatchTileQCOM-pDispatchTileInfo-parameter\
  `pDispatchTileInfo` **must** be a valid pointer to a valid [VkDispatchTileInfoQCOM](#VkDispatchTileInfoQCOM) structure

- VUID-vkCmdDispatchTileQCOM-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdDispatchTileQCOM-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdDispatchTileQCOM-renderpass\
  This command **must** only be called inside of a render pass instance

- VUID-vkCmdDispatchTileQCOM-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdDispatchTileQCOM-videocoding\
  This command **must** only be called outside of a video coding scope

## Host Synchronization

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

## Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Inside                                                  | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

## Conditional Rendering

vkCmdDispatchTileQCOM is affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkDispatchTileInfoQCOM` structure is defined as:

    // Provided by VK_QCOM_tile_shading
    typedef struct VkDispatchTileInfoQCOM {
        VkStructureType    sType;
        const void*        pNext;
    } VkDispatchTileInfoQCOM;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

## Valid Usage (Implicit)

- VUID-VkDispatchTileInfoQCOM-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_DISPATCH_TILE_INFO_QCOM](fundamentals.md#VkStructureType)

- VUID-VkDispatchTileInfoQCOM-pNext-pNext\
  `pNext` **must** be `NULL`

A subpass shading dispatches a compute pipeline work with the work dimension of render area of the calling subpass and work groups are partitioned by specified work group size. Subpass operations like `subpassLoad` are allowed to be used.

To record a subpass shading, call:

    // Provided by VK_HUAWEI_subpass_shading
    void vkCmdSubpassShadingHUAWEI(
        VkCommandBuffer                             commandBuffer);

- `commandBuffer` is the command buffer into which the command will be recorded.

When the command is executed, a global workgroup consisting of ceil (render area size / local workgroup size) local workgroups is assembled.

## Valid Usage

- VUID-vkCmdSubpassShadingHUAWEI-None-08606\
  If the [`shaderObject`](features.md#features-shaderObject) feature is not enabled, a valid pipeline **must** be bound to the pipeline bind point used by this command

- VUID-vkCmdSubpassShadingHUAWEI-None-08600\
  If [a bound shader](shaders.md#shaders-binding) , or data graph pipeline, was created with a pipeline layout and statically uses a set *n*, a descriptor set **must** have been bound to *n* at the same pipeline bind point, with layouts compatible for set *n* with the layout(s) used to create the shader, as described in [Pipeline Layout Compatibility](descriptorsets.md#descriptors-compatibility)

- VUID-vkCmdSubpassShadingHUAWEI-commandBuffer-02707\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, any resource accessed by [bound shaders](shaders.md#shaders-binding) , or a bound data graph pipeline, **must** not be a protected resource

- VUID-vkCmdSubpassShadingHUAWEI-None-08114\
  Descriptors in each bound descriptor set, specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), **must** be valid if they are accessed as described by [descriptor validity](descriptorsets.md#descriptor-validity) by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was not created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-None-08115\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdBindDescriptorSets](descriptorsets.md#vkCmdBindDescriptorSets), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created without [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-None-08116\
  Descriptors in bound descriptor buffers, specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), **must** be valid if they are dynamically used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command and the bound [VkPipeline](pipelines.md#VkPipeline) was created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-None-08117\
  If the descriptors used by the [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point were specified via [vkCmdSetDescriptorBufferOffsetsEXT](descriptorbuffers.md#vkCmdSetDescriptorBufferOffsetsEXT), the bound [VkPipeline](pipelines.md#VkPipeline) **must** have been created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-None-08119\
  If a descriptor is dynamically used with a [VkPipeline](pipelines.md#VkPipeline) created with [VK_PIPELINE_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits), or a [VkShaderEXT](shaders.md#VkShaderEXT) created with a `VkDescriptorSetLayout` that was created with [VK_DESCRIPTOR_SET_LAYOUT_CREATE_DESCRIPTOR_BUFFER_BIT_EXT](descriptorsets.md#VkDescriptorSetLayoutCreateFlagBits), the descriptor memory **must** be resident

- VUID-vkCmdSubpassShadingHUAWEI-magFilter-04553\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-magFilter-09598\
  If a [VkSampler](samplers.md#VkSampler) created with `magFilter` or `minFilter` equal to [VK_FILTER_LINEAR](samplers.md#VkFilter) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-mipmapMode-04770\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), `reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), and `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-mipmapMode-09599\
  If a [VkSampler](samplers.md#VkSampler) created with `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) and `reductionMode` equal to either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_MINMAX_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-unnormalizedCoordinates-09635\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `levelCount` and `layerCount` **must** be 1

- VUID-vkCmdSubpassShadingHUAWEI-None-08609\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's `viewType` **must** be [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType)

- VUID-vkCmdSubpassShadingHUAWEI-None-08610\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions with `ImplicitLod`, `Dref` or `Proj` in their name

- VUID-vkCmdSubpassShadingHUAWEI-None-08611\
  If a [VkSampler](samplers.md#VkSampler) created with `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the sampler **must** not be used with any of the SPIR-V `OpImageSample*` or `OpImageSparseSample*` instructions that include a LOD bias or any offset values

- VUID-vkCmdSubpassShadingHUAWEI-None-06479\
  If a [VkImageView](resources.md#VkImageView) is sampled with [depth comparison](textures.md#textures-depth-compare-operation), the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_SAMPLED_IMAGE_DEPTH_COMPARISON_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-None-02691\
  If a [VkImageView](resources.md#VkImageView) is accessed using atomic operations as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_IMAGE_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-None-07888\
  If a [VK_DESCRIPTOR_TYPE_STORAGE_TEXEL_BUFFER](descriptors.md#VkDescriptorType) descriptor is accessed using atomic operations as a result of this command, then the storage texel buffer's [format features](resources.md#resources-buffer-view-format-features) **must** contain [VK_FORMAT_FEATURE_STORAGE_TEXEL_BUFFER_ATOMIC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-None-02692\
  If a [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-None-02693\
  If the [VK_EXT_filter_cubic](../appendices/extensions.md#VK_EXT_filter_cubic) extension is not enabled and any [VkImageView](resources.md#VkImageView) is sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command, it **must** not have a [VkImageViewType](resources.md#VkImageViewType) of [VK_IMAGE_VIEW_TYPE_3D](resources.md#VkImageViewType), [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType), or [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType)

- VUID-vkCmdSubpassShadingHUAWEI-filterCubic-02694\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubic` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdSubpassShadingHUAWEI-filterCubicMinmax-02695\
  Any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) with a reduction mode of either [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** have a [VkImageViewType](resources.md#VkImageViewType) and format that supports cubic filtering together with minmax filtering, as specified by [VkFilterCubicImageViewImageFormatPropertiesEXT](capabilities.md#VkFilterCubicImageViewImageFormatPropertiesEXT)::`filterCubicMinmax` returned by [vkGetPhysicalDeviceImageFormatProperties2](capabilities.md#vkGetPhysicalDeviceImageFormatProperties2)

- VUID-vkCmdSubpassShadingHUAWEI-cubicRangeClamp-09212\
  If the [`cubicRangeClamp`](features.md#features-cubicRangeClamp) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled as a result of this command **must** not have a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT)

- VUID-vkCmdSubpassShadingHUAWEI-reductionMode-09213\
  Any [VkImageView](resources.md#VkImageView) being sampled with a [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` equal to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) as a result of this command **must** sample with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)

- VUID-vkCmdSubpassShadingHUAWEI-selectableCubicWeights-09214\
  If the [`selectableCubicWeights`](features.md#features-selectableCubicWeights) feature is not enabled, then any [VkImageView](resources.md#VkImageView) being sampled with [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) as a result of this command **must** have [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM)::`cubicWeights` equal to [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

- VUID-vkCmdSubpassShadingHUAWEI-flags-02696\
  Any [VkImage](resources.md#VkImage) created with a [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits) sampled as a result of this command **must** only be sampled using a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdSubpassShadingHUAWEI-OpTypeImage-07027\
  For any [VkImageView](resources.md#VkImageView) being written as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-OpTypeImage-07028\
  For any [VkImageView](resources.md#VkImageView) being read as a storage image where the image format field of the `OpTypeImage` is `Unknown`, the view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-OpTypeImage-07029\
  For any [VkBufferView](resources.md#VkBufferView) being written as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_WRITE_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-OpTypeImage-07030\
  For any [VkBufferView](resources.md#VkBufferView) being read as a storage texel buffer where the image format field of the `OpTypeImage` is `Unknown`, the view's [buffer features](formats.md#VkFormatProperties3) **must** contain [VK_FORMAT_FEATURE_2_STORAGE_READ_WITHOUT_FORMAT_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-None-08601\
  If [a bound shader](shaders.md#shaders-binding) was created with a pipeline layout or specified push constant ranges and statically uses a push constant value, that value **must** have been set for the same pipeline bind point, with push constant ranges that are [compatible](descriptorsets.md#descriptors-compatibility) with the push constant range used to create the shader

- VUID-vkCmdSubpassShadingHUAWEI-None-10068\
  For each array of resources that is used by [a bound shader](shaders.md#shaders-binding), the indices used to access members of the array **must** be less than the descriptor count for the identified binding in the descriptor sets used by this command

- VUID-vkCmdSubpassShadingHUAWEI-imageLayout-00344\
  If an image descriptor is accessed by a shader, the [VkImageLayout](resources.md#VkImageLayout) **must** match the subresource accessible from the [VkImageView](resources.md#VkImageView) as defined by the [image layout matching rules](resources.md#resources-image-layouts-matching-rule)

- VUID-vkCmdSubpassShadingHUAWEI-None-08608\
  If a pipeline is bound to the pipeline bind point used by this command, there **must** not have been any calls to dynamic state setting commands for any state specified statically in the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command, since that pipeline was bound

- VUID-vkCmdSubpassShadingHUAWEI-uniformBuffers-06935\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdSubpassShadingHUAWEI-None-08612\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdSubpassShadingHUAWEI-storageBuffers-06936\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer, and that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdSubpassShadingHUAWEI-None-08613\
  If the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a storage buffer, it **must** not access values outside of the range of the buffer as specified in the descriptor set bound to the same pipeline bind point

- VUID-vkCmdSubpassShadingHUAWEI-viewType-07752\
  If a [VkImageView](resources.md#VkImageView) is accessed as a result of this command, then the image view's `viewType` **must** match the `Dim` operand of the `OpTypeImage` as described in [Compatibility Between SPIR-V Image Dimensions and Vulkan ImageView Types](../appendices/spirvenv.md#spirvenv-image-dimensions)

- VUID-vkCmdSubpassShadingHUAWEI-format-07753\
  If a [VkImageView](resources.md#VkImageView) or [VkBufferView](resources.md#VkBufferView) is accessed as a result of this command, then the [numeric type](formats.md#formats-numericformat) of the view's `format` and the `Sampled` `Type` operand of the `OpTypeImage` **must** match

- VUID-vkCmdSubpassShadingHUAWEI-OpImageWrite-08795\
  If a [VkImageView](resources.md#VkImageView) created with a format other than [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the image view's format

- VUID-vkCmdSubpassShadingHUAWEI-OpImageWrite-08796\
  If a [VkImageView](resources.md#VkImageView) created with the format [VK_FORMAT_A8_UNORM](formats.md#VkFormat) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have four components

- VUID-vkCmdSubpassShadingHUAWEI-OpImageWrite-04469\
  If a [VkBufferView](resources.md#VkBufferView) is accessed using `OpImageWrite` as a result of this command, then the `Type` of the `Texel` operand of that instruction **must** have at least as many components as the buffer view's format

- VUID-vkCmdSubpassShadingHUAWEI-SampledType-04470\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdSubpassShadingHUAWEI-SampledType-04471\
  If a [VkImageView](resources.md#VkImageView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdSubpassShadingHUAWEI-SampledType-04472\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a 64-bit component width is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 64

- VUID-vkCmdSubpassShadingHUAWEI-SampledType-04473\
  If a [VkBufferView](resources.md#VkBufferView) with a [VkFormat](formats.md#VkFormat) that has a component width less than 64-bit is accessed as a result of this command, the `SampledType` of the `OpTypeImage` operand of that instruction **must** have a `Width` of 32

- VUID-vkCmdSubpassShadingHUAWEI-sparseImageInt64Atomics-04474\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkImage](resources.md#VkImage) objects created with the [VK_IMAGE_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkImageCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdSubpassShadingHUAWEI-sparseImageInt64Atomics-04475\
  If the [`sparseImageInt64Atomics`](features.md#features-sparseImageInt64Atomics) feature is not enabled, [VkBuffer](resources.md#VkBuffer) objects created with the [VK_BUFFER_CREATE_SPARSE_RESIDENCY_BIT](resources.md#VkBufferCreateFlagBits) flag **must** not be accessed by atomic instructions through an `OpTypeImage` with a `SampledType` with a `Width` of 64 by this command

- VUID-vkCmdSubpassShadingHUAWEI-OpImageSampleWeightedQCOM-06971\
  If `OpImageSampleWeightedQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_SAMPLED_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageSampleWeightedQCOM-06972\
  If `OpImageSampleWeightedQCOM` uses a [VkImageView](resources.md#VkImageView) as a sample weight image as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_WEIGHT_IMAGE_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageBoxFilterQCOM-06973\
  If `OpImageBoxFilterQCOM` is used to sample a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BOX_FILTER_SAMPLED_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageBlockMatchSSDQCOM-06974\
  If `OpImageBlockMatchSSDQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageBlockMatchSADQCOM-12420\
  If `OpImageBlockMatchSADQCOM` is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR) or [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_SXD_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageBlockMatchSADQCOM-06976\
  If `OpImageBlockMatchSADQCOM` or OpImageBlockMatchSSDQCOM is used to read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageSampleWeightedQCOM-06977\
  If `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageSampleWeightedQCOM-06978\
  If any command other than `OpImageSampleWeightedQCOM`, `OpImageBoxFilterQCOM`, `OpImageBlockMatchWindowSSDQCOM`, `OpImageBlockMatchWindowSADQCOM`, `OpImageBlockMatchGatherSSDQCOM`, `OpImageBlockMatchGatherSADQCOM`, `OpImageBlockMatchSSDQCOM`, or `OpImageBlockMatchSADQCOM` uses a [VkSampler](samplers.md#VkSampler) as a result of this command, then the sampler **must** not have been created with [VK_SAMPLER_CREATE_IMAGE_PROCESSING_BIT_QCOM](samplers.md#VkSamplerCreateFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageBlockMatchWindow-09215\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's [format features](resources.md#resources-image-view-format-features) **must** contain [VK_FORMAT_FEATURE_2_BLOCK_MATCHING_BIT_QCOM](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageBlockMatchWindow-09216\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction is used to read from a [VkImageView](resources.md#VkImageView) as a result of this command, then the image view's format **must** be a single-component format

- VUID-vkCmdSubpassShadingHUAWEI-OpImageBlockMatchWindow-09217\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` read from a reference image as a result of this command, and the [blockMatchExtendedClampToEdge](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled or the *input* sampler was not created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) then the specified reference coordinates **must** not fail [integer texel coordinate validation](textures.md#textures-integer-coordinate-validation)

- VUID-vkCmdSubpassShadingHUAWEI-OpImageBlockMatchWindow-12421\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is not enabled, the *input* sampler **must** not have been created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdSubpassShadingHUAWEI-addressModeU-12422\
  If a `OpImageBlockMatchWindow*QCOM` or `OpImageBlockMatchGather*QCOM` instruction uses a [VkSampler](samplers.md#VkSampler) as a result of this command, and the *input* sampler was created with either `addressModeU` or `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then the sampler **must** have been created with both `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode)

- VUID-vkCmdSubpassShadingHUAWEI-None-07288\
  Any shader invocation executed by this command **must** [terminate](shaders.md#shaders-termination)

- VUID-vkCmdSubpassShadingHUAWEI-None-09600\
  If a descriptor with type equal to any of [VK_DESCRIPTOR_TYPE_SAMPLE_WEIGHT_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_BLOCK_MATCH_IMAGE_QCOM](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_SAMPLED_IMAGE](descriptors.md#VkDescriptorType), [VK_DESCRIPTOR_TYPE_STORAGE_IMAGE](descriptors.md#VkDescriptorType), or [VK_DESCRIPTOR_TYPE_INPUT_ATTACHMENT](descriptors.md#VkDescriptorType) is accessed as a result of this command, all image subresources identified by that descriptor **must** be in the image layout identified when the descriptor was written

- VUID-vkCmdSubpassShadingHUAWEI-micromap-11636\
  If an acceleration structure is accessed as a result of this command through an `OpRayQueryProceedKHR` operation , the [`VK_EXT_opacity_micromap`](../appendices/extensions.md#VK_EXT_opacity_micromap) extension is not enabled, and the acceleration structure is built using geometry with a [VkAccelerationStructureTrianglesOpacityMicromapKHR](accelstructures.md#VkAccelerationStructureTrianglesOpacityMicromapKHR) structure included in its `pNext` chain, the shader **must** have specified a `OpacityMicromapIdKHR` execution mode with its specialization constant operand equal to [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-vkCmdSubpassShadingHUAWEI-micromap-11637\
  If an acceleration structure is accessed as a result of this command and the acceleration structure was constructed through deserialization, all micromap arrays referenced by the acceleration structure that were not replaced by an acceleration structure update command **must** have been deserialized using the serialized data of the corresponding micromaps used to originally build the acceleration structure prior to the execution of this command on the device

- VUID-vkCmdSubpassShadingHUAWEI-micromap-11638\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkPipeline](pipelines.md#VkPipeline) bound to the pipeline bind point used by this command **must** not have been created with `flags` that includes [VK_PIPELINE_CREATE_2_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_KHR](pipelines.md#VkPipelineCreateFlagBits2KHR)

- VUID-vkCmdSubpassShadingHUAWEI-micromap-11639\
  If an acceleration structure is accessed as a result of this command and the acceleration structure is built using geometry with an `indexBuffer` containing both [VkOpacityMicromapSpecialIndexKHR](accelstructures.md#VkOpacityMicromapSpecialIndexKHR) values and indices into an associated micromap array, any [VkShaderEXT](shaders.md#VkShaderEXT) that accessed the descriptor **must** not have been created with `flags` that includes [VK_SHADER_CREATE_OPACITY_MICROMAP_DISALLOW_MIXED_SPECIAL_INDEX_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT)

- VUID-vkCmdSubpassShadingHUAWEI-commandBuffer-10746\
  The `VkDeviceMemory` object allocated from a `VkMemoryHeap` with the [VK_MEMORY_HEAP_TILE_MEMORY_BIT_QCOM](memory.md#VkMemoryHeapFlagBits) property that is bound to a resource accessed as a result of this command **must** be the active [bound tile memory object](memory.md#memory-bind-tile-memory) in `commandBuffer`

- VUID-vkCmdSubpassShadingHUAWEI-None-10678\
  If this command is recorded inside a [tile shading render pass](renderpass.md#renderpass-tile-shading) instance, the stages corresponding to the pipeline bind point used by this command **must** only include [VK_SHADER_STAGE_VERTEX_BIT](pipelines.md#VkShaderStageFlagBits), [VK_SHADER_STAGE_FRAGMENT_BIT](pipelines.md#VkShaderStageFlagBits), and/or [VK_SHADER_STAGE_COMPUTE_BIT](pipelines.md#VkShaderStageFlagBits)

- VUID-vkCmdSubpassShadingHUAWEI-None-10679\
  If this command is recorded where [per-tile execution model](renderpass.md#renderpass-per-tile-execution-model) is enabled, there **must** be no access to any image while the image was being transitioned to the [VK_IMAGE_LAYOUT_ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT](resources.md#VkImageLayout) layout

- VUID-vkCmdSubpassShadingHUAWEI-pDescription-09900\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the underlying [VkTensorARM](resources.md#VkTensorARM) object **must** have been created with the [VK_TENSOR_USAGE_SHADER_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-vkCmdSubpassShadingHUAWEI-dimensionCount-09905\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the `Rank` of the `OpTypeTensorARM` of the tensor resource variable **must** be equal to the `dimensionCount` provided via [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM)::`pDescription` when creating the underlying [VkTensorARM](resources.md#VkTensorARM) object

- VUID-vkCmdSubpassShadingHUAWEI-OpTypeTensorARM-09906\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, then the element type of the `OpTypeTensorARM` of the tensor resource variable **must** be [compatible](../appendices/spirvenv.md#spirvenv-tensor-formats) with the [VkFormat](formats.md#VkFormat) of the [VkTensorViewARM](resources.md#VkTensorViewARM) used for the access

- VUID-vkCmdSubpassShadingHUAWEI-OpTensorReadARM-12462\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command, using `OpTensorReadARM` or `OpTensorWriteARM`, and the underlying [VkTensorARM](resources.md#VkTensorARM) object was created with a [VK_TENSOR_TILING_BRICK_16_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_8_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BRICK_4_WIDE_ARM](resources.md#VkTensorTilingARM), [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_ARM](resources.md#VkTensorTilingARM), or [VK_TENSOR_TILING_BLOCK_U_INTERLEAVED_64K_ARM](resources.md#VkTensorTilingARM) [VkTensorTilingARM](resources.md#VkTensorTilingARM), and the object read or written is an array, then the innermost coordinate provided to `OpTensorReadARM` or `OpTensorWriteARM` via the `Coordinates` operand **must** be a multiple of the largest power of 2 that is less than or equal to the number of components of the array

- VUID-vkCmdSubpassShadingHUAWEI-pNext-12463\
  If a [VK_DESCRIPTOR_TYPE_TENSOR_ARM](descriptors.md#VkDescriptorType) descriptor is accessed as a result of this command and the corresponding [VkTensorARM](resources.md#VkTensorARM) object was created with a [VkTensorRollingBackingCreateInfoARM](resources.md#VkTensorRollingBackingCreateInfoARM) structure in the `pNext` chain of [VkTensorCreateInfoARM](resources.md#VkTensorCreateInfoARM), then the number of elements accessed with one `OpTensorReadARM` or `OpTensorWriteARM` **must** be less than or equal to the number of elements available from the starting coordinate in the rolling backing along the innermost dimension, defined as `wraps`\[`dimensionCount` - 1\] - InnermostCoordinate % `wraps`\[`dimensionCount` - 1\] where InnermostCoordinate is the last component of the coordinates array provided via the `Coordinates` operand

- VUID-vkCmdSubpassShadingHUAWEI-None-12472\
  Descriptors dynamically accessed in bound descriptor heaps **must** be valid

- VUID-vkCmdSubpassShadingHUAWEI-None-11297\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a `OpTypeStruct` decorated with `Block` or `BufferBlock` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`bufferDescriptorAlignment`](limits.md#limits-bufferDescriptorAlignment)

- VUID-vkCmdSubpassShadingHUAWEI-None-11298\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeImage` or `OpTypeSampledImage` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`imageDescriptorAlignment`](limits.md#limits-imageDescriptorAlignment)

- VUID-vkCmdSubpassShadingHUAWEI-None-11299\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeSampler` or `OpTypeSampledImage` using that mapping, the calculated offset for the sampler heap **must** be a multiple of [`samplerDescriptorAlignment`](limits.md#limits-samplerDescriptorAlignment)

- VUID-vkCmdSubpassShadingHUAWEI-None-11397\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_PUSH_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_SHADER_RECORD_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an `OpTypeTensorARM` using that mapping, the calculated offset for the resource heap **must** be a multiple of [`tensorDescriptorAlignment`](limits.md#limits-tensorDescriptorAlignment)

- VUID-vkCmdSubpassShadingHUAWEI-None-11300\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 4

- VUID-vkCmdSubpassShadingHUAWEI-None-11301\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdSubpassShadingHUAWEI-None-11302\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdSubpassShadingHUAWEI-None-11304\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a multiple of 8

- VUID-vkCmdSubpassShadingHUAWEI-None-11305\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address at the expected location in push data **must** be a valid `VkDeviceAddress` backed by physical memory at every offset specified by each mapping

- VUID-vkCmdSubpassShadingHUAWEI-None-11306\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the value of the address pointed to by the address in push data **must** be a valid `VkDeviceAddress`

- VUID-vkCmdSubpassShadingHUAWEI-None-11308\
  For each [descriptor heap](descriptorheaps.md#descriptorheaps) that is statically used by [a bound shader](shaders.md#shaders-binding), either directly or via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), a valid descriptor heap **must** be bound

- VUID-vkCmdSubpassShadingHUAWEI-None-11309\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, execution of this command **must** not result in any descriptor read accessing data outside of the user range of the respective heap bound by `vkCmdBind*HeapEXT` commands

- VUID-vkCmdSubpassShadingHUAWEI-None-11372\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a uniform buffer or uniform texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `uniformBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified via [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdSubpassShadingHUAWEI-None-11373\
  If any stage of the [VkPipeline](pipelines.md#VkPipeline) object bound to the pipeline bind point used by this command accesses a storage buffer or storage texel buffer through a descriptor in the bound resource heap, that stage was created without enabling either [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) or [VK_PIPELINE_ROBUSTNESS_BUFFER_BEHAVIOR_ROBUST_BUFFER_ACCESS_2](pipelines.md#VkPipelineRobustnessBufferBehaviorEXT) for `storageBuffers`, the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, and the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, that stage **must** not access values outside of the range of the descriptor specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdSubpassShadingHUAWEI-None-11374\
  If the [`robustBufferAccess2`](features.md#features-robustBufferAccess2) feature is not enabled, the [`robustBufferAccess`](features.md#features-robustBufferAccess) feature is not enabled, and any [VkShaderEXT](shaders.md#VkShaderEXT) bound to a stage corresponding to the pipeline bind point used by this command accesses a uniform buffer, uniform texel buffer, storage buffer, or storage texel buffer, that shader **must** not access values outside of the range of the buffer as specified by [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) when the descriptor was written

- VUID-vkCmdSubpassShadingHUAWEI-pBindInfo-11375\
  If any [bound shader](shaders.md#shaders-binding) uses an embedded sampler via a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings), the value of `pBindInfo->reservedRangeSize` set for [vkCmdBindSamplerHeapEXT](descriptorheaps.md#vkCmdBindSamplerHeapEXT) **must** be greater than or equal to [`minSamplerHeapReservedRangeWithEmbedded`](limits.md#limits-minSamplerHeapReservedRangeWithEmbedded)

- VUID-vkCmdSubpassShadingHUAWEI-None-11376\
  If a [bound shader](shaders.md#shaders-binding) was created as a [VkShaderEXT](shaders.md#VkShaderEXT) with the [VK_SHADER_CREATE_DESCRIPTOR_HEAP_BIT_EXT](shaders.md#VkShaderCreateFlagBitsEXT) flag or as part of a pipeline with the [VK_PIPELINE_CREATE_2_DESCRIPTOR_HEAP_BIT_EXT](pipelines.md#VkPipelineCreateFlagBits2KHR) flag, and that shader statically uses a push constant value, that value **must** have been set by [vkCmdPushDataEXT](descriptorheaps.md#vkCmdPushDataEXT)

- VUID-vkCmdSubpassShadingHUAWEI-None-11398\
  If a [bound shader](shaders.md#shaders-binding) was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the access **must** not be [out of bounds](shaders.md#shaders-execution-memory-access-bounds)

- VUID-vkCmdSubpassShadingHUAWEI-None-11437\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a resource using that mapping, the buffer from which the address in push data was queried **must** have been created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdSubpassShadingHUAWEI-None-11438\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdSubpassShadingHUAWEI-None-11441\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_RESOURCE_HEAP_DATA_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) and a shader accesses a uniform buffer using that mapping, the address that the uniform buffer is mapped to **must** be aligned to [`minUniformBufferOffsetAlignment`](limits.md#limits-minUniformBufferOffsetAlignment)

- VUID-vkCmdSubpassShadingHUAWEI-None-11439\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** have been queried from a buffer created with the [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdSubpassShadingHUAWEI-None-11442\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses a storage buffer using that mapping, the address that the storage buffer is mapped to **must** be aligned to [`minStorageBufferOffsetAlignment`](limits.md#limits-minStorageBufferOffsetAlignment)

- VUID-vkCmdSubpassShadingHUAWEI-None-11485\
  If a pipeline is bound to the pipeline bind point used by this command, or shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), and a shader accesses an acceleration structure using that mapping, the address that the acceleration structure is mapped to **must** be an acceleration structure address retrieved from a [VkAccelerationStructureKHR](resources.md#VkAccelerationStructureKHR) object via [vkGetAccelerationStructureDeviceAddressKHR](resources.md#vkGetAccelerationStructureDeviceAddressKHR) or handle retrieved from a [VkAccelerationStructureNV](resources.md#VkAccelerationStructureNV) object via [vkGetAccelerationStructureHandleNV](resources.md#vkGetAccelerationStructureHandleNV)

- VUID-vkCmdSubpassShadingHUAWEI-index-11450\
  If a shader uses a sampler descriptor to sample an image as a result of this command, and that sampler descriptor uses a custom border color with an index defined by [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT), the value of [VkSamplerCustomBorderColorIndexCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorIndexCreateInfoEXT)::`index` **must** have been registered before this command was recorded, and still be registered during the sampling operation, with an identically defined color

- VUID-vkCmdSubpassShadingHUAWEI-protectedNoFault-11455\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_PUSH_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), [VK_DESCRIPTOR_MAPPING_SOURCE_SHADER_RECORD_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), or [VK_DESCRIPTOR_MAPPING_SOURCE_INDIRECT_ADDRESS_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address that the resource is mapped to **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdSubpassShadingHUAWEI-protectedNoFault-11456\
  If [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, a pipeline is bound to the pipeline bind point used by this command, or a shader is bound to a shader stage used by this command, and it was created with a [descriptor mapping](descriptorheaps.md#descriptorheaps-bindings) using [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT) or [VK_DESCRIPTOR_MAPPING_SOURCE_HEAP_WITH_INDIRECT_INDEX_ARRAY_EXT](descriptorheaps.md#VkDescriptorMappingSourceEXT), the address of the indirect memory **must** have been queried from a buffer created without the [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits) create flag set

- VUID-vkCmdSubpassShadingHUAWEI-None-04931\
  This command **must** be called in a subpass with bind point [VK_PIPELINE_BIND_POINT_SUBPASS_SHADING_HUAWEI](pipelines.md#VkPipelineBindPoint). No draw commands can be called in the same subpass. Only one [vkCmdSubpassShadingHUAWEI](#vkCmdSubpassShadingHUAWEI) command can be called in a subpass

## Valid Usage (Implicit)

- VUID-vkCmdSubpassShadingHUAWEI-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdSubpassShadingHUAWEI-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdSubpassShadingHUAWEI-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdSubpassShadingHUAWEI-renderpass\
  This command **must** only be called inside of a render pass instance

- VUID-vkCmdSubpassShadingHUAWEI-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdSubpassShadingHUAWEI-videocoding\
  This command **must** only be called outside of a video coding scope

## Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

## Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Inside                                                  | Outside                                                       | VK_QUEUE_GRAPHICS_BIT                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

## Conditional Rendering

vkCmdSubpassShadingHUAWEI is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

## Dispatch Command for CUDA PTX Kernels {#cudadispatch}

Compute kernels **can** be provided in SPIR-V or PTX code. When using PTX kernels the dispatch mechanism is different than with regular compute pipelines.

The way to create a PTX assembly file is beyond the scope of this documentation. For more information, please refer to the CUDA toolkit documentation at <https://docs.nvidia.com/cuda/>.

Prior to using this command, you **must** initialize a CUDA module, and create a function handle that will serve as the entry point of the kernel to dispatch. See [CUDA Modules](shaders.md#cuda-modules).

The dispatching of a CUDA kernel is recorded into a command buffer, and when executed by a queue submit, will produce work which executes according to the bound compute pipeline.

To record a CUDA kernel launch, call:

    // Provided by VK_NV_cuda_kernel_launch
    void vkCmdCudaLaunchKernelNV(
        VkCommandBuffer                             commandBuffer,
        const VkCudaLaunchInfoNV*                   pLaunchInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pLaunchInfo` is a pointer to a [VkCudaLaunchInfoNV](#VkCudaLaunchInfoNV) structure in which the grid (similar to workgroup) dimension, function handle and related arguments are defined.

When the command is executed, a global workgroup consisting of `gridDimX` × `gridDimY` × `gridDimZ` local workgroups is assembled.

### Valid Usage (Implicit)

- VUID-vkCmdCudaLaunchKernelNV-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCudaLaunchKernelNV-pLaunchInfo-parameter\
  `pLaunchInfo` **must** be a valid pointer to a valid [VkCudaLaunchInfoNV](#VkCudaLaunchInfoNV) structure

- VUID-vkCmdCudaLaunchKernelNV-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCudaLaunchKernelNV-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCudaLaunchKernelNV-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCudaLaunchKernelNV-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCudaLaunchKernelNV is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

### Passing Dispatch Parameters and Arguments {#cudadispatch_info}

The `VkCudaLaunchInfoNV` structure is very close to the parameters of the CUDA-Driver function [cuLaunchKernel](https://docs.nvidia.com/cuda/cuda-driver-api/group__CUDA__EXEC.html#group__CUDA__EXEC_1gb8f3dc3031b40da29d5f9a7139e52e15) documented in section [6.19 Execution Control](https://docs.nvidia.com/cuda/cuda-driver-api/group__CUDA__EXEC.html#group__CUDA__EXEC) of CUDA Driver API.

The structure is defined as:

    // Provided by VK_NV_cuda_kernel_launch
    typedef struct VkCudaLaunchInfoNV {
        VkStructureType        sType;
        const void*            pNext;
        VkCudaFunctionNV       function;
        uint32_t               gridDimX;
        uint32_t               gridDimY;
        uint32_t               gridDimZ;
        uint32_t               blockDimX;
        uint32_t               blockDimY;
        uint32_t               blockDimZ;
        uint32_t               sharedMemBytes;
        size_t                 paramCount;
        const void* const *    pParams;
        size_t                 extraCount;
        const void* const *    pExtras;
    } VkCudaLaunchInfoNV;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `function` is the CUDA-Driver handle to the function being launched.

- `gridDimX` is the number of local workgroups to dispatch in the X dimension. It **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\]

- `gridDimY` is the number of local workgroups to dispatch in the Y dimension. It **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\]

- `gridDimZ` is the number of local workgroups to dispatch in the Z dimension. It **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\]

- `blockDimX` is block size in the X dimension.

- `blockDimY` is block size in the Y dimension.

- `blockDimZ` is block size in the Z dimension.

- `sharedMemBytes` is the dynamic shared-memory size per thread block in bytes.

- `paramCount` is the length of the `pParams` table.

- `pParams` is a pointer to an array of `paramCount` pointers, corresponding to the arguments of `function`.

- `extraCount` is reserved for future use.

- `pExtras` is reserved for future use.

Kernel parameters of `function` are specified via `pParams`, very much the same way as described in [cuLaunchKernel](https://docs.nvidia.com/cuda/cuda-driver-api/group__CUDA__EXEC.html#group__CUDA__EXEC_1gb8f3dc3031b40da29d5f9a7139e52e15)

If `function` has N parameters, then `pParams` **must** be an array of N pointers and `paramCount` **must** be N. Each of `kernelParams`\[0\] through `kernelParams`\[N-1\] **must** point to a region of memory from which the actual kernel parameter will be copied. The number of kernel parameters and their offsets and sizes are not specified here as that information is stored in the [VkCudaFunctionNV](shaders.md#VkCudaFunctionNV) object.

The application-owned memory pointed to by `pParams` and `kernelParams`\[0\] through `kernelParams`\[N-1\] is consumed immediately, and **may** be altered or freed after [vkCmdCudaLaunchKernelNV](#vkCmdCudaLaunchKernelNV) has returned.

#### Valid Usage

- VUID-VkCudaLaunchInfoNV-gridDimX-09406\
  `gridDimX` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[0\]

- VUID-VkCudaLaunchInfoNV-gridDimY-09407\
  `gridDimY` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[1\]

- VUID-VkCudaLaunchInfoNV-gridDimZ-09408\
  `gridDimZ` **must** be less than or equal to `VkPhysicalDeviceLimits`::`maxComputeWorkGroupCount`\[2\]

- VUID-VkCudaLaunchInfoNV-paramCount-09409\
  `paramCount` **must** be the total amount of parameters listed in the `pParams` table

- VUID-VkCudaLaunchInfoNV-pParams-09410\
  `pParams` **must** be a pointer to a table of `paramCount` parameters, corresponding to the arguments of `function`

- VUID-VkCudaLaunchInfoNV-extraCount-09411\
  `extraCount` **must** be 0

- VUID-VkCudaLaunchInfoNV-pExtras-09412\
  `pExtras` **must** be NULL

#### Valid Usage (Implicit)

- VUID-VkCudaLaunchInfoNV-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_CUDA_LAUNCH_INFO_NV](fundamentals.md#VkStructureType)

- VUID-VkCudaLaunchInfoNV-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCudaLaunchInfoNV-function-parameter\
  `function` **must** be a valid [VkCudaFunctionNV](shaders.md#VkCudaFunctionNV) handle

### Resource Sharing from Vulkan to the CUDA Kernel {#cudadispatch_sharing_resources}

Given that one key limitation of this extension is that Vulkan **cannot** access, nor bind any global resource of CUDA modules, the only way to exchange data with the kernel **must** be to *pass resources via the arguments of the function*.

You can use [VK_KHR_buffer_device_address](../appendices/extensions.md#VK_KHR_buffer_device_address) to write/read to/from a [VkBuffer](resources.md#VkBuffer) object. [VK_KHR_buffer_device_address](../appendices/extensions.md#VK_KHR_buffer_device_address) allows you to get the device address of the buffer to pass it as an argument into `pParams`. Application-side pointer arithmetic on the device address is legal, but will not be bounds-checked on the device.

The corresponding argument of the CUDA function **should** be declared as a pointer of the same type as the referenced buffer. CUDA code **may** simply read or write to this buffer in the typical C way.

You **may** also use [VK_NVX_image_view_handle](../appendices/extensions.md#VK_NVX_image_view_handle) as another convenient way to read/write from/to a [VkImage](resources.md#VkImage).

The corresponding argument of the CUDA function **must** be typed as `cudaSurfaceObject_t`.

- You **may** read from it by using CUDA surface-read functions such as `surf3Dread`, `surf2Dread`, and `surf1Dread`

- You **may** write to it by using CUDA surface-write functions such as `surf3Dwrite`, `surf2Dwrite`, and `surf1Dwrite`

Please refer to CUDA [surface object](https://docs.nvidia.com/cuda/cuda-c-programming-guide/index.html%23surface-object-api-appendix) documentation for more details.

On Vulkan side, here is an example on how to set up [VkImageViewHandleInfoNVX](resources.md#VkImageViewHandleInfoNVX) to query the handle for `cudaSurfaceObject_t`:

    VkImageViewHandleInfoNVX imageViewHandleInfo = {VK_STRUCTURE_TYPE_IMAGE_VIEW_HANDLE_INFO_NVX};
    imageViewHandleInfo.sampler = VK_NULL_HANDLE;
    imageViewHandleInfo.descriptorType = VK_DESCRIPTOR_TYPE_STORAGE_IMAGE;
    imageViewHandleInfo.imageView = imageViewIn; // the VkImageView we want to access
    uint32_t myViewHandleIn = vkGetImageViewHandleNVX(m_device, &imageViewHandleInfo);
    imageViewHandleInfo.imageView = imageViewOut; // the VkImageView we want to access
    uint32_t myViewHandleOut = vkGetImageViewHandleNVX(m_device, &imageViewHandleInfo);

Here is an example of how to declare parameters for `pParams`

    VkCudaLaunchInfoNV launchInfo = { VK_STRUCTURE_TYPE_CUDA_LAUNCH_INFO_NV };

    int block_size = 8;
    float dt = 1.0f / 60.0f;

    const void* params[] =
    {
      &dt,
      &uint32_t myViewHandleIn,
      &uint32_t myViewHandleOut
    };

    launchInfo.function = cudaFunction; // CUDA function previously created
    launchInfo.gridDimX = (volumeTexDimensionNonBoundary / block_size);
    launchInfo.gridDimY = (volumeTexDimensionNonBoundary / block_size);
    launchInfo.gridDimZ = (volumeTexDimensionNonBoundary / block_size);
    launchInfo.blockDimX = block_size;
    launchInfo.blockDimY = block_size;
    launchInfo.blockDimZ = block_size;
    launchInfo.sharedMemBytes = 0;
    launchInfo.paramCount = 3;
    launchInfo.pParams = &params[0];
    launchInfo.extraCount = 0;
    launchInfo.pExtras = nullptr;

    vkCmdCudaLaunchKernelNV(commandBuffer, &launchInfo);

In the CUDA kernel source code, here is an example on how arguments match `pParams` and how we can use Surface object:

    extern "C"  __global__ void cudaFunction(
      float dt,
      cudaSurfaceObject_t volumeTexIn,
      cudaSurfaceObject_t volumeTexOut
      )
    {
      int i = 1 + blockIdx.x * blockDim.x + threadIdx.x;
      int j = 1 + blockIdx.y * blockDim.y + threadIdx.y;
      int k = 1 + blockIdx.z * blockDim.z + threadIdx.z;

      float val;
      surf3Dread(&val, volumeTexIn, i * sizeof(float), j, k);
      ...
      float result = ...;
      // write result
      surf3Dwrite(result, volumeTexOut, i * sizeof(float), j, k);
    }

## Compute Occupancy Priority

The [VK_NV_compute_occupancy_priority](../appendices/extensions.md#VK_NV_compute_occupancy_priority) extension provides applications with control over how their compute workloads utilize GPU compute resources, specifically allowing prioritization relative to other simultaneously executing workloads. Applications can specify the priority with which compute workloads should occupy GPU compute resources, allowing for a fine-grained distinction between workloads that may want to execute at a background priority over a long period of time versus workloads with harder latency requirements.

To set the compute occupancy priority for subsequent compute dispatches, call:

    // Provided by VK_NV_compute_occupancy_priority
    void vkCmdSetComputeOccupancyPriorityNV(
        VkCommandBuffer                             commandBuffer,
        const VkComputeOccupancyPriorityParametersNV* pParameters);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pParameters` is a pointer to a [VkComputeOccupancyPriorityParametersNV](#VkComputeOccupancyPriorityParametersNV) structure specifying the occupancy priority parameters.

The occupancy priority affects how compute workloads utilize GPU compute resources relative to other simultaneously executing workloads. The priority is stateful on a command buffer. All compute dispatch commands issued subsequent to a [vkCmdSetComputeOccupancyPriorityNV](#vkCmdSetComputeOccupancyPriorityNV) call will be executed with the specified priority parameters until another [vkCmdSetComputeOccupancyPriorityNV](#vkCmdSetComputeOccupancyPriorityNV) call is made.

All command buffers (primary and secondary) start with a priority level equal to the [VK_COMPUTE_OCCUPANCY_PRIORITY_NORMAL_NV](#VK_COMPUTE_OCCUPANCY_PRIORITY_NORMAL_NV) value. The priority state is not inherited by secondary command buffers - each command buffer maintains its own independent priority state.

### Valid Usage (Implicit)

- VUID-vkCmdSetComputeOccupancyPriorityNV-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdSetComputeOccupancyPriorityNV-pParameters-parameter\
  `pParameters` **must** be a valid pointer to a valid [VkComputeOccupancyPriorityParametersNV](#VkComputeOccupancyPriorityParametersNV) structure

- VUID-vkCmdSetComputeOccupancyPriorityNV-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdSetComputeOccupancyPriorityNV-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdSetComputeOccupancyPriorityNV-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT                                      | State                                                                     |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdSetComputeOccupancyPriorityNV is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkComputeOccupancyPriorityParametersNV` structure is defined as:

    // Provided by VK_NV_compute_occupancy_priority
    typedef struct VkComputeOccupancyPriorityParametersNV {
        VkStructureType    sType;
        const void*        pNext;
        float              occupancyPriority;
        float              occupancyThrottling;
    } VkComputeOccupancyPriorityParametersNV;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `occupancyPriority` is a value specifying the occupancy priority for subsequent compute workloads, with a valid range of \[0.0, 1.0\]. A value of 0.0 represents the lowest priority, while a value of 1.0 is the maximum priority. Default priority is specified by a value of 0.5.

- `occupancyThrottling` is a value specifying the level of occupancy throttling applied to subsequent workloads, with a valid range of \[0.0, 1.0\]. A value of 0.0 (the default) means no throttling is applied, allowing workloads to use the full available compute capacity. Non-zero values represent increasing levels of throttling, with higher values resulting in more restrictive occupancy limits. A value of 1.0 represents the maximum level of throttling supported by the implementation.

### Valid Usage

- VUID-VkComputeOccupancyPriorityParametersNV-occupancyPriority-12298\
  `occupancyPriority` **must** be between `0` and `1`, inclusive

- VUID-VkComputeOccupancyPriorityParametersNV-occupancyThrottling-12299\
  `occupancyThrottling` **must** be between `0` and `1`, inclusive

### Valid Usage (Implicit)

- VUID-VkComputeOccupancyPriorityParametersNV-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COMPUTE_OCCUPANCY_PRIORITY_PARAMETERS_NV](fundamentals.md#VkStructureType)

- VUID-VkComputeOccupancyPriorityParametersNV-pNext-pNext\
  `pNext` **must** be `NULL`

[VK_COMPUTE_OCCUPANCY_PRIORITY_LOW_NV](#VK_COMPUTE_OCCUPANCY_PRIORITY_LOW_NV) is a constant value that can be used for [VkComputeOccupancyPriorityParametersNV](#VkComputeOccupancyPriorityParametersNV)::`occupancyPriority` to specify a low priority level.

    #define VK_COMPUTE_OCCUPANCY_PRIORITY_LOW_NV 0.25f

[VK_COMPUTE_OCCUPANCY_PRIORITY_NORMAL_NV](#VK_COMPUTE_OCCUPANCY_PRIORITY_NORMAL_NV) is a constant value that can be used for [VkComputeOccupancyPriorityParametersNV](#VkComputeOccupancyPriorityParametersNV)::`occupancyPriority` to specify a normal priority level. This represents the default priority level.

    #define VK_COMPUTE_OCCUPANCY_PRIORITY_NORMAL_NV 0.50f

[VK_COMPUTE_OCCUPANCY_PRIORITY_HIGH_NV](#VK_COMPUTE_OCCUPANCY_PRIORITY_HIGH_NV) is a constant value that can be used for [VkComputeOccupancyPriorityParametersNV](#VkComputeOccupancyPriorityParametersNV)::`occupancyPriority` to specify a high priority level.

    #define VK_COMPUTE_OCCUPANCY_PRIORITY_HIGH_NV 0.75f

To set parameters that affect dispatch commands, call:

    // Provided by VK_ARM_scheduling_controls
    void vkCmdSetDispatchParametersARM(
        VkCommandBuffer                             commandBuffer,
        const VkDispatchParametersARM*              pDispatchParameters);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pDispatchParameters` is a pointer to a [VkDispatchParametersARM](#VkDispatchParametersARM) structure specifying the dispatch parameters to be set.

Parameters set using `vkCmdSetDispatchParametersARM` affect the following dispatch commands:

- [vkCmdDispatch](#vkCmdDispatch)

- [vkCmdDispatchBase](#vkCmdDispatchBase)

- [vkCmdDispatchIndirect](#vkCmdDispatchIndirect)

### Valid Usage

- VUID-vkCmdSetDispatchParametersARM-schedulingControlsFlags-12391\
  [VkPhysicalDeviceSchedulingControlsPropertiesARM](devsandqueues.md#VkPhysicalDeviceSchedulingControlsPropertiesARM)::`schedulingControlsFlags` **must** contain [VK_PHYSICAL_DEVICE_SCHEDULING_CONTROLS_DISPATCH_PARAMETERS_ARM](devsandqueues.md#VkPhysicalDeviceSchedulingControlsFlagBitsARM)

### Valid Usage (Implicit)

- VUID-vkCmdSetDispatchParametersARM-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdSetDispatchParametersARM-pDispatchParameters-parameter\
  `pDispatchParameters` **must** be a valid pointer to a valid [VkDispatchParametersARM](#VkDispatchParametersARM) structure

- VUID-vkCmdSetDispatchParametersARM-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdSetDispatchParametersARM-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdSetDispatchParametersARM-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdSetDispatchParametersARM-videocoding\
  This command **must** only be called outside of a video coding scope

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

vkCmdSetDispatchParametersARM is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkDispatchParametersARM` structure is defined as:

    // Provided by VK_ARM_scheduling_controls
    typedef struct VkDispatchParametersARM {
        VkStructureType    sType;
        void*              pNext;
        uint32_t           workGroupBatchSize;
        uint32_t           maxQueuedWorkGroupBatches;
        uint32_t           maxWarpsPerShaderCore;
    } VkDispatchParametersARM;

- `workGroupBatchSize`, if it is not 0, is the number of workgroups in each batch distributed to shader cores. Otherwise, the implementation selects the number of workgroups in each batch.

- `maxQueuedWorkGroupBatches`, if it is not 0, is the maximum number of workgroup batches that shader cores **may** queue. Otherwise, the implementation selects the maximum number of workgroup batches that shader cores **may** queue.

- `maxWarpsPerShaderCore`, if it is not 0, is the maximum number of warps that **may** run concurrently on individual shader cores. Otherwise, the implementation selects the maximum number of warps that **may** run concurrently on individual shader cores.

### Valid Usage

- VUID-VkDispatchParametersARM-maxWarpsPerShaderCore-12392\
  `maxWarpsPerShaderCore` **must** be less than or equal to [VkPhysicalDeviceSchedulingControlsDispatchParametersPropertiesARM](devsandqueues.md#VkPhysicalDeviceSchedulingControlsDispatchParametersPropertiesARM)::`schedulingControlsMaxWarpsCount`

- VUID-VkDispatchParametersARM-maxQueuedWorkGroupBatches-12393\
  `maxQueuedWorkGroupBatches` **must** be less than or equal to [VkPhysicalDeviceSchedulingControlsDispatchParametersPropertiesARM](devsandqueues.md#VkPhysicalDeviceSchedulingControlsDispatchParametersPropertiesARM)::`schedulingControlsMaxQueuedBatchesCount`

- VUID-VkDispatchParametersARM-workGroupBatchSize-12394\
  `workGroupBatchSize` **must** be less than or equal to [VkPhysicalDeviceSchedulingControlsDispatchParametersPropertiesARM](devsandqueues.md#VkPhysicalDeviceSchedulingControlsDispatchParametersPropertiesARM)::`schedulingControlsMaxWorkGroupBatchSize`

### Valid Usage (Implicit)

- VUID-VkDispatchParametersARM-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_DISPATCH_PARAMETERS_ARM](fundamentals.md#VkStructureType)

- VUID-VkDispatchParametersARM-pNext-pNext\
  `pNext` **must** be `NULL`
