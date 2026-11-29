# Legacy and Superseded Functionality

Functionality in the Specification such as commands and structures **may** be marked as *legacy*. This label indicates that either functionality that supersedes it is available, or that the functionality has simply fallen out of favor for other reasons. Forward-looking applications **should** avoid using functionality marked as legacy where possible.

All legacy functionality is tagged in the XML registry, with information about what supersedes it. Any extension or version can tag functionality in any extension or version as legacy in the XML, however this is not always reflected in the Specification. Functionality is only tagged as legacy in the Specification if the superseding solution is added by a core version or extension at the same level or higher in the following hierarchy:

1.  Core Version

2.  KHR extension

3.  EXT extension

4.  Vendor extension

An explanatory section is provided in all cases to explain why functionality was marked as legacy, what functionality supersedes it (if any), and what applications **should** do instead.

  -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Legacy and superseded functionality is tagged in the xml registry via a deprecation tag, for both core versions and extensions. It is expected that tooling such as the validation layers will be able to warn users when they are making use of any functionality that is either legacy or superseded by the version and extensions the application has enabled.
  -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

Legacy functionality remains available for use in the Specification, but it **may** be less capable than newer functionality. Interactions with legacy functionality will often be omitted when new extensions or features are developed, so legacy functionality **may** not work with the latest features.

  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Another mechanism exists to indicate that an entire extension is considered legacy, using different terminology. See [the Deprecation section of the Extensions chapter](../chapters/extensions.md#extendingvulkan-compatibility-deprecation) for more information.
  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

In very rare instances, some functionality will be tagged as unused; this indicates when functionality was introduced and later discovered to be fundamentally flawed in some fashion. Application input in these cases **must** be well formed to handle implementations which tried to make use of this functionality, newer applications **must** not use the functionality, and newer implementations **must** do nothing with any input they receive. Unused parameters **must** be zeroed out, unused functions **must** not be called, unused enums **must** not be passed to APIs, and unused structure types **must** not be passed in `pNext` chains.

## List of Legacy Functionality {#_list_of_legacy_functionality}

When functionality is marked as legacy or if an extension supersedes it, an explanation will be added to the following sections.

  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     This list is a work in progress - we intend to add other items to this section over time. Examples include shader modules (superseded by [VK_KHR_maintenance5](extensions.md#VK_KHR_maintenance5)) and anything superseded by a new version of the same functionality (e.g. [VK_KHR_synchronization2](extensions.md#VK_KHR_synchronization2)).
  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

### Physical Device Queries: Superseded via version 2 {#legacy-gpdp2}

[VK_KHR_get_physical_device_properties2](extensions.md#VK_KHR_get_physical_device_properties2) was incorporated into Vulkan 1.1, which introduced new versions of several physical device query functions. These provide the same functionality as the Vulkan 1.0 functionality but with greater extensibility.

When querying device features, [vkGetPhysicalDeviceFeatures2](../chapters/features.md#vkGetPhysicalDeviceFeatures2) **should** be used instead of [vkGetPhysicalDeviceFeatures](../chapters/features.md#vkGetPhysicalDeviceFeatures). When enabling device features, [VkPhysicalDeviceFeatures2](../chapters/features.md#VkPhysicalDeviceFeatures2) **should** be provided in the `pNext` chain of [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo) instead of using [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo)::`pEnabledFeatures`.

### Physical Device Surface Queries: Superseded via version 2 {#legacy-gpdsc2}

Some parts of [VK_KHR_surface](extensions.md#VK_KHR_surface) were superseded by [VK_KHR_get_surface_capabilities2](extensions.md#VK_KHR_get_surface_capabilities2), which introduced new versions of some physical device surface query functions. These provide the same functionality as the VK_KHR_surface functionality but with greater extensibility.

When querying surface capabilities, [vkGetPhysicalDeviceSurfaceCapabilities2KHR](../chapters/VK_KHR_surface/wsi.md#vkGetPhysicalDeviceSurfaceCapabilities2KHR) **should** be used instead of [vkGetPhysicalDeviceSurfaceCapabilitiesKHR](../chapters/VK_KHR_surface/wsi.md#vkGetPhysicalDeviceSurfaceCapabilitiesKHR).

When querying surface formats, [vkGetPhysicalDeviceSurfaceFormats2KHR](../chapters/VK_KHR_surface/wsi.md#vkGetPhysicalDeviceSurfaceFormats2KHR) **should** be used instead of [vkGetPhysicalDeviceSurfaceFormatsKHR](../chapters/VK_KHR_surface/wsi.md#vkGetPhysicalDeviceSurfaceFormatsKHR).

### Version Macros: Superseded via replacements including API variant {#legacy-version-macros}

The version macros that do not take the API variant into account, such as [VK_MAKE_VERSION](../chapters/extensions.md#VK_MAKE_VERSION) or [VK_VERSION_MAJOR](../chapters/extensions.md#VK_VERSION_MAJOR), are superseded by those that do, such as [VK_MAKE_API_VERSION](../chapters/extensions.md#VK_MAKE_API_VERSION) or [VK_API_VERSION_MAJOR](../chapters/extensions.md#VK_API_VERSION_MAJOR).

Instead of [VK_API_VERSION](boilerplate.md#VK_API_VERSION), specific version defines (e.g. [VK_API_VERSION_1_0](../chapters/extensions.md#VK_API_VERSION_1_0)) or the [VK_MAKE_API_VERSION](../chapters/extensions.md#VK_MAKE_API_VERSION) macro should be used instead.

### Device Layers: Superseded via instance layers {#legacy-devicelayers}

Previous versions of the Specification distinguished between instance and device layers. Instance layers were only able to intercept commands that operate on `VkInstance` and `VkPhysicalDevice`, except they were not able to intercept [vkCreateDevice](../chapters/devsandqueues.md#vkCreateDevice). Device layers were enabled for individual devices when they were created, and could only intercept commands operating on that device or its child objects.

Device-only layers are now marked as legacy, and the Specification no longer distinguishes between instance and device layers. Layers are enabled during instance creation, and are able to intercept all commands operating on that instance or any of its child objects. At the time this was marked as legacy, there were no known device-only layers and no compelling reason to create one.

The `enabledLayerCount` parameter of [VkDeviceCreateInfo](../chapters/devsandqueues.md#VkDeviceCreateInfo) **must** be zero.

### Render Pass Functions: Superseded via version 2 {#legacy-renderpass2}

[VK_KHR_create_renderpass2](extensions.md#VK_KHR_create_renderpass2) and Vulkan 1.2 introduced new versions of several render pass functions. These provide the same functionality as the Vulkan 1.0 functionality but with greater extensibility.

  -- -----------------------------------------------------------------------------------------------------------------------
     Render pass objects and all related commands are further [superseded by dynamic rendering](#legacy-dynamicrendering).
  -- -----------------------------------------------------------------------------------------------------------------------

### Render Pass Objects: Superseded via dynamic rendering {#_render_pass_objects_superseded_via_dynamic_rendering}

[VK_KHR_dynamic_rendering](extensions.md#VK_KHR_dynamic_rendering) and Vulkan 1.3 added a new way to specify render passes without needing to create [VkFramebuffer](../chapters/renderpass.md#VkFramebuffer) and [VkRenderPass](../chapters/renderpass.md#VkRenderPass) objects. However, subpass functionality had no equivalent, meaning dynamic rendering was only suitable as a substitute for content not using subpasses.

[VK_KHR_dynamic_rendering_local_read](extensions.md#VK_KHR_dynamic_rendering_local_read) and Vulkan 1.4 later allowed the expression of most subpass functionality in core or extensions. Any subpass functionality which was not replicated is still expressible but requires applications to split work over multiple dynamic render pass instances. Functionality not covered with local reads would result in most or all vendors splitting the subpass internally.

  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     [VK_QCOM_render_pass_shader_resolve](extensions.md#VK_QCOM_render_pass_shader_resolve) does not have equivalent functionality exposed via dynamic rendering. Use of legacy functionality will be required to use that extension unless/until replacements are created.
  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

Outside of vendor extensions, applications are advised to make use of [vkCmdBeginRendering](../chapters/renderpass.md#vkCmdBeginRendering) and [vkCmdEndRendering](../chapters/renderpass.md#vkCmdEndRendering) to manage render passes from this API version onward.

### Sampler and Buffer View Objects: Unnecessary with Descriptor Heaps {#legacy-resource-objects}

When using [descriptor heaps](../chapters/descriptorheaps.md#descriptorheaps), the creation of sampler and buffer view objects are wholly unnecessary. Instead, these objects are directly converted to descriptors via [vkWriteSamplerDescriptorsEXT](../chapters/descriptorheaps.md#vkWriteSamplerDescriptorsEXT) and [vkWriteResourceDescriptorsEXT](../chapters/descriptorheaps.md#vkWriteResourceDescriptorsEXT), skipping the need to create objects altogether. In the case of samplers, samplers can also be embedded directly into a shader via [shader bindings](../chapters/descriptorheaps.md#descriptorheaps-bindings), which only requires the [VkSamplerCreateInfo](../chapters/samplers.md#VkSamplerCreateInfo), rather than a created object.

The creation of image views can also be skipped similarly for images used as descriptors, but image views themselves are still used elsewhere in the spec, such as for [render passes](../chapters/renderpass.md#renderpass).

### Descriptor Management: Replaced by descriptor Heaps {#legacy-descriptor-sets}

[Descriptor heaps](../chapters/descriptorheaps.md#descriptorheaps) provide a complete alternative for managing shader resources, and can be used where present instead of the resource management provided by Vulkan 1.0. [Descriptor heaps](../chapters/descriptorheaps.md#descriptorheaps) can similarly be used instead of [VK_EXT_descriptor_buffer](extensions.md#VK_EXT_descriptor_buffer).

While it is possible to use a mix of these in the same application, they cannot be used at the same time, and there are potential performance penalties for switching on some implementations.

### Synchronization Commands: Deprecation via version 2 {#deprecation-sync2}

[VK_KHR_synchronization2](extensions.md#VK_KHR_synchronization2) was incorporated into Vulkan 1.3, which introduced new versions of synchronization functions. These provide the same functionality as the Vulkan 1.0 functionality but with greater extensibility.

Synchronization 2 commands **should** be used instead of synchronization 1 commands.

There is one piece of functionality in the original synchronization commands that cannot be mapped easily however. [vkCmdSetEvent](../chapters/synchronization.md#vkCmdSetEvent) did not include an access scope; instead the access scope for an event dependency was fully specified by [vkCmdWaitEvents](../chapters/synchronization.md#vkCmdWaitEvents). This allowed execution only dependencies to be expressed with cache access management handled at the end of the command. While the same dependencies can be expressed in [VK_KHR_synchronization2](extensions.md#VK_KHR_synchronization2), it is not a 1:1 mapping, requiring additional commands to be recorded, and so may not be as efficient.

[VK_KHR_maintenance9](extensions.md#VK_KHR_maintenance9) added the [VK_DEPENDENCY_ASYMMETRIC_EVENT_BIT_KHR](../chapters/synchronization.md#VkDependencyFlagBits) dependency flag, which enables this use case with [vkCmdSetEvent2](../chapters/synchronization.md#vkCmdSetEvent2) and [vkCmdWaitEvents2](../chapters/synchronization.md#vkCmdWaitEvents2), making it efficient to express the same dependencies.

New flag values added by this extension are additionally [extended to 64-bits](#legacy-flagbits).

### 32-bit Flags: Extended by 64-bit Flags {#legacy-flagbits}

Initially Vulkan used 32-bit types to representing sets of flags (`Vk*Flags`) and individual flag bits (`Vk*FlagBits`). New functionality added many new flag bits. When the 32-bit types run out of available bits, new 64-bit flags (`Vk*Flags2`) and flag bits (`Vk*FlagBits2`) types are introduced.

These new types include all of the flag bits defined by the 32-bit types they correspond to, while allowing up to 32 additional bits. The new types are contained by corresponding extending structures. Such structures are used to specify or query flags by adding them to a `pNext` chain. When specifying 64-bit flags, those flags are used instead of the 32-bit flags in the base structure being extended. When querying 64-bit flags, both the 64-bit flags in the `pNext` chain and the 32-bit flags in the in the base structure being extended are returned.

64-bit flag and flag bit types are named the same as the 32-bit types they supersede, but with the addition of a "2" ahead of any vendor suffix. For example, [VkPipelineCreateFlagBits](../chapters/pipelines.md#VkPipelineCreateFlagBits) and [VkPipelineCreateFlags](../chapters/pipelines.md#VkPipelineCreateFlags) are superseded by [VkPipelineCreateFlagBits2](../chapters/pipelines.md#VkPipelineCreateFlagBits2) and [VkPipelineCreateFlags2](../chapters/pipelines.md#VkPipelineCreateFlags2), respectively.

### Buffer Commands: Superseded by device address commands {#legacy-buffer-commands}

Most commands that previously took buffer objects, including all command buffer commands, have now been superseded by equivalent commands or structures that use [VkDeviceAddressRangeKHR](../chapters/fundamentals.md#VkDeviceAddressRangeKHR) structures to specify the address range directly. Some of these need a little additional information from the application in the form of [VkAddressCommandFlagBitsKHR](../chapters/fundamentals.md#VkAddressCommandFlagBitsKHR), which previously would have been retrieved from the buffer object itself.

### Host-Side Build Commands: Superseded by Device Commands {#legacy-host-builds}

[VK_KHR_acceleration_structure](extensions.md#VK_KHR_acceleration_structure) and [VK_EXT_opacity_micromap](extensions.md#VK_EXT_opacity_micromap) originally provided parallel host-side and device-side build, copy, and query commands for micromaps and acceleration structures. These host commands are enabled by the [`micromapHostCommands`](../chapters/features.md#features-micromapHostCommandsEXT) feature and the [`accelerationStructureHostCommands`](../chapters/features.md#features-accelerationStructureHostCommands) feature.

The following host commands are superseded by their command buffer equivalents:

- [vkBuildAccelerationStructuresKHR](../chapters/accelstructures.md#vkBuildAccelerationStructuresKHR) is superseded by [vkCmdBuildAccelerationStructuresKHR](../chapters/accelstructures.md#vkCmdBuildAccelerationStructuresKHR).

- [vkCopyAccelerationStructureKHR](../chapters/accelstructures.md#vkCopyAccelerationStructureKHR) is superseded by [vkCmdCopyAccelerationStructureKHR](../chapters/accelstructures.md#vkCmdCopyAccelerationStructureKHR).

- [vkCopyAccelerationStructureToMemoryKHR](../chapters/accelstructures.md#vkCopyAccelerationStructureToMemoryKHR) is superseded by [vkCmdCopyAccelerationStructureToMemoryKHR](../chapters/accelstructures.md#vkCmdCopyAccelerationStructureToMemoryKHR).

- [vkCopyMemoryToAccelerationStructureKHR](../chapters/accelstructures.md#vkCopyMemoryToAccelerationStructureKHR) is superseded by [vkCmdCopyMemoryToAccelerationStructureKHR](../chapters/accelstructures.md#vkCmdCopyMemoryToAccelerationStructureKHR).

- [vkWriteAccelerationStructuresPropertiesKHR](../chapters/accelstructures.md#vkWriteAccelerationStructuresPropertiesKHR) is superseded by [vkCmdWriteAccelerationStructuresPropertiesKHR](../chapters/accelstructures.md#vkCmdWriteAccelerationStructuresPropertiesKHR) (used together with a query pool, and read back via [vkGetQueryPoolResults](../chapters/queries.md#vkGetQueryPoolResults) or copied with [vkCmdCopyQueryPoolResults](../chapters/queries.md#vkCmdCopyQueryPoolResults)).

The corresponding micromap host commands in [VK_EXT_opacity_micromap](extensions.md#VK_EXT_opacity_micromap) are superseded similarly:

- [vkBuildMicromapsEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkBuildMicromapsEXT) is superseded by [vkCmdBuildMicromapsEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkCmdBuildMicromapsEXT).

- [vkCopyMicromapEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkCopyMicromapEXT) is superseded by [vkCmdCopyMicromapEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkCmdCopyMicromapEXT).

- [vkCopyMicromapToMemoryEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkCopyMicromapToMemoryEXT) is superseded by [vkCmdCopyMicromapToMemoryEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkCmdCopyMicromapToMemoryEXT).

- [vkCopyMemoryToMicromapEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkCopyMemoryToMicromapEXT) is superseded by [vkCmdCopyMemoryToMicromapEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkCmdCopyMemoryToMicromapEXT).

- [vkWriteMicromapsPropertiesEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkWriteMicromapsPropertiesEXT) is superseded by [vkCmdWriteMicromapsPropertiesEXT](../chapters/VK_KHR_opacity_micromap/micromaps.md#vkCmdWriteMicromapsPropertiesEXT).
