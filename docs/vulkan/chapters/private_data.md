# Private Data

The private data extension provides a way for users to associate arbitrary application-defined data with Vulkan objects. This association is accomplished by storing 64-bit unsigned integers of application-defined data in private data slots. A private data slot represents a storage allocation for one data item for each child object of the device.

An application **can** reserve private data slots at device creation. To reserve private data slots, insert a [VkDevicePrivateDataCreateInfo](devsandqueues.md#VkDevicePrivateDataCreateInfo) in the `pNext` chain in [VkDeviceCreateInfo](devsandqueues.md#VkDeviceCreateInfo) before device creation. Multiple [VkDevicePrivateDataCreateInfo](devsandqueues.md#VkDevicePrivateDataCreateInfo) structures **can** be chained together, and the sum of the requested slots will be reserved. This is an exception to the specified valid usage for [structure pointer chains](fundamentals.md#fundamentals-validusage-pNext). Reserving slots in this manner is not strictly necessary but it **may** improve performance.

Private data slots are represented by `VkPrivateDataSlot` handles:

    // Provided by VK_VERSION_1_3
    VK_DEFINE_NON_DISPATCHABLE_HANDLE(VkPrivateDataSlot)

    // Provided by VK_EXT_private_data
    // Equivalent to VkPrivateDataSlot
    typedef VkPrivateDataSlot VkPrivateDataSlotEXT;

To create a private data slot, call:

    // Provided by VK_VERSION_1_3
    VkResult vkCreatePrivateDataSlot(
        VkDevice                                    device,
        const VkPrivateDataSlotCreateInfo*          pCreateInfo,
        const VkAllocationCallbacks*                pAllocator,
        VkPrivateDataSlot*                          pPrivateDataSlot);

    // Provided by VK_EXT_private_data
    // Equivalent to vkCreatePrivateDataSlot
    VkResult vkCreatePrivateDataSlotEXT(
        VkDevice                                    device,
        const VkPrivateDataSlotCreateInfo*          pCreateInfo,
        const VkAllocationCallbacks*                pAllocator,
        VkPrivateDataSlot*                          pPrivateDataSlot);

- `device` is the logical device associated with the creation of the object(s) holding the private data slot.

- `pCreateInfo` is a pointer to a [VkPrivateDataSlotCreateInfo](#VkPrivateDataSlotCreateInfo) structure.

- `pAllocator` controls host memory allocation as described in the [Memory Allocation](memory.md#memory-allocation) chapter.

- `pPrivateDataSlot` is a pointer to a [VkPrivateDataSlot](#VkPrivateDataSlot) handle in which the resulting private data slot is returned.

## Valid Usage

- VUID-vkCreatePrivateDataSlot-privateData-04564\
  The [`privateData`](features.md#features-privateData) feature **must** be enabled

## Valid Usage (Implicit)

- VUID-vkCreatePrivateDataSlot-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkCreatePrivateDataSlot-pCreateInfo-parameter\
  `pCreateInfo` **must** be a valid pointer to a valid [VkPrivateDataSlotCreateInfo](#VkPrivateDataSlotCreateInfo) structure

- VUID-vkCreatePrivateDataSlot-pAllocator-parameter\
  If `pAllocator` is not `NULL`, `pAllocator` **must** be a valid pointer to a valid [VkAllocationCallbacks](memory.md#VkAllocationCallbacks) structure

- VUID-vkCreatePrivateDataSlot-pPrivateDataSlot-parameter\
  `pPrivateDataSlot` **must** be a valid pointer to a [VkPrivateDataSlot](#VkPrivateDataSlot) handle

- VUID-vkCreatePrivateDataSlot-device-queuecount\
  The device **must** have been created with at least `1` queue

## Return Codes

[Success](fundamentals.md#fundamentals-successcodes)

: - [VK_SUCCESS](fundamentals.md#VkResult)

[Failure](fundamentals.md#fundamentals-errorcodes)

: - [VK_ERROR_OUT_OF_HOST_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_UNKNOWN](fundamentals.md#VkResult)

  - [VK_ERROR_VALIDATION_FAILED](fundamentals.md#VkResult)

The `VkPrivateDataSlotCreateInfo` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkPrivateDataSlotCreateInfo {
        VkStructureType                 sType;
        const void*                     pNext;
        VkPrivateDataSlotCreateFlags    flags;
    } VkPrivateDataSlotCreateInfo;

    // Provided by VK_EXT_private_data
    // Equivalent to VkPrivateDataSlotCreateInfo
    typedef VkPrivateDataSlotCreateInfo VkPrivateDataSlotCreateInfoEXT;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `flags` is a bitmask of [VkPrivateDataSlotCreateFlagBits](#VkPrivateDataSlotCreateFlagBits) specifying additional parameters of the private data slot.

## Valid Usage

- VUID-VkPrivateDataSlotCreateInfo-flags-12501\
  If `flags` contains [VK_PRIVATE_DATA_SLOT_CREATE_BASE_OBJECT_HANDLE_BIT_NV](#VkPrivateDataSlotCreateFlagBitsEXT), the [`privateDataBaseHandle`](features.md#features-privateDataBaseHandle) feature **must** be enabled

## Valid Usage (Implicit)

- VUID-VkPrivateDataSlotCreateInfo-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_PRIVATE_DATA_SLOT_CREATE_INFO](fundamentals.md#VkStructureType)

- VUID-VkPrivateDataSlotCreateInfo-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkPrivateDataSlotCreateInfo-flags-parameter\
  If `flags` is not `0`, `flags` **must** be a valid combination of [VkPrivateDataSlotCreateFlagBits](#VkPrivateDataSlotCreateFlagBits) values

<!-- -->

    // Provided by VK_VERSION_1_3
    typedef VkFlags VkPrivateDataSlotCreateFlags;

    // Provided by VK_EXT_private_data
    // Equivalent to VkPrivateDataSlotCreateFlags
    typedef VkPrivateDataSlotCreateFlags VkPrivateDataSlotCreateFlagsEXT;

`VkPrivateDataSlotCreateFlags` is a bitmask type for setting a mask of zero or more [VkPrivateDataSlotCreateFlagBits](#VkPrivateDataSlotCreateFlagBits).

Bits which **can** be set in [VkPrivateDataSlotCreateInfo](#VkPrivateDataSlotCreateInfo)::`flags`, specifying additional parameters of a private data slot, are:

    // Provided by VK_VERSION_1_3
    typedef enum VkPrivateDataSlotCreateFlagBits {
      // Provided by VK_NV_private_data_base_handle
        VK_PRIVATE_DATA_SLOT_CREATE_BASE_OBJECT_HANDLE_BIT_NV = 0x00000001,
    } VkPrivateDataSlotCreateFlagBits;

    // Provided by VK_EXT_private_data
    // Equivalent to VkPrivateDataSlotCreateFlagBits
    typedef VkPrivateDataSlotCreateFlagBits VkPrivateDataSlotCreateFlagBitsEXT;

- [VK_PRIVATE_DATA_SLOT_CREATE_BASE_OBJECT_HANDLE_BIT_NV](#VkPrivateDataSlotCreateFlagBitsEXT) specifies that calling `vkGetPrivateData` with this slot will return the implementation's base handle for the object rather than any previously set private data. `vkSetPrivateData` **must** not be called with a slot created with this flag.

To destroy a private data slot, call:

    // Provided by VK_VERSION_1_3
    void vkDestroyPrivateDataSlot(
        VkDevice                                    device,
        VkPrivateDataSlot                           privateDataSlot,
        const VkAllocationCallbacks*                pAllocator);

    // Provided by VK_EXT_private_data
    // Equivalent to vkDestroyPrivateDataSlot
    void vkDestroyPrivateDataSlotEXT(
        VkDevice                                    device,
        VkPrivateDataSlot                           privateDataSlot,
        const VkAllocationCallbacks*                pAllocator);

- `device` is the logical device associated with the creation of the object(s) holding the private data slot.

- `pAllocator` controls host memory allocation as described in the [Memory Allocation](memory.md#memory-allocation) chapter.

- `privateDataSlot` is the private data slot to destroy.

## Valid Usage

- VUID-vkDestroyPrivateDataSlot-privateDataSlot-04062\
  If `VkAllocationCallbacks` were provided when `privateDataSlot` was created, a compatible set of callbacks **must** be provided here

- VUID-vkDestroyPrivateDataSlot-privateDataSlot-04063\
  If no `VkAllocationCallbacks` were provided when `privateDataSlot` was created, `pAllocator` **must** be `NULL`

## Valid Usage (Implicit)

- VUID-vkDestroyPrivateDataSlot-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkDestroyPrivateDataSlot-privateDataSlot-parameter\
  If `privateDataSlot` is not [VK_NULL_HANDLE](../appendices/boilerplate.md#VK_NULL_HANDLE), `privateDataSlot` **must** be a valid [VkPrivateDataSlot](#VkPrivateDataSlot) handle

- VUID-vkDestroyPrivateDataSlot-pAllocator-parameter\
  If `pAllocator` is not `NULL`, `pAllocator` **must** be a valid pointer to a valid [VkAllocationCallbacks](memory.md#VkAllocationCallbacks) structure

- VUID-vkDestroyPrivateDataSlot-privateDataSlot-parent\
  If `privateDataSlot` is a valid handle, it **must** have been created, allocated, or retrieved from `device`

## Host Synchronization

- Host access to `privateDataSlot` **must** be externally synchronized

To store application-defined data in a slot associated with a Vulkan object, call:

    // Provided by VK_VERSION_1_3
    VkResult vkSetPrivateData(
        VkDevice                                    device,
        VkObjectType                                objectType,
        uint64_t                                    objectHandle,
        VkPrivateDataSlot                           privateDataSlot,
        uint64_t                                    data);

    // Provided by VK_EXT_private_data
    // Equivalent to vkSetPrivateData
    VkResult vkSetPrivateDataEXT(
        VkDevice                                    device,
        VkObjectType                                objectType,
        uint64_t                                    objectHandle,
        VkPrivateDataSlot                           privateDataSlot,
        uint64_t                                    data);

- `device` is the device that created the object.

- `objectType` is a [VkObjectType](debugging.md#VkObjectType) specifying the type of object to associate data with.

- `objectHandle` is a handle to the object to associate data with.

- `privateDataSlot` is a handle to a [VkPrivateDataSlot](#VkPrivateDataSlot) specifying location of private data storage.

- `data` is application-defined data to associate the object with. This data will be stored at `privateDataSlot`.

## Valid Usage

- VUID-vkSetPrivateData-objectHandle-04016\
  `objectHandle` **must** be `device` or a child of `device`

- VUID-vkSetPrivateData-objectHandle-04017\
  `objectHandle` **must** be a valid handle to an object of type `objectType`

- VUID-vkSetPrivateData-privateDataSlot-12502\
  `privateDataSlot` **must** not have been created with [VK_PRIVATE_DATA_SLOT_CREATE_BASE_OBJECT_HANDLE_BIT_NV](#VkPrivateDataSlotCreateFlagBitsEXT)

## Valid Usage (Implicit)

- VUID-vkSetPrivateData-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkSetPrivateData-objectType-parameter\
  `objectType` **must** be a valid [VkObjectType](debugging.md#VkObjectType) value

- VUID-vkSetPrivateData-privateDataSlot-parameter\
  `privateDataSlot` **must** be a valid [VkPrivateDataSlot](#VkPrivateDataSlot) handle

- VUID-vkSetPrivateData-privateDataSlot-parent\
  `privateDataSlot` **must** have been created, allocated, or retrieved from `device`

## Return Codes

[Success](fundamentals.md#fundamentals-successcodes)

: - [VK_SUCCESS](fundamentals.md#VkResult)

[Failure](fundamentals.md#fundamentals-errorcodes)

: - [VK_ERROR_OUT_OF_HOST_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_UNKNOWN](fundamentals.md#VkResult)

  - [VK_ERROR_VALIDATION_FAILED](fundamentals.md#VkResult)

To retrieve application-defined data from a slot associated with a Vulkan object, call:

    // Provided by VK_VERSION_1_3
    void vkGetPrivateData(
        VkDevice                                    device,
        VkObjectType                                objectType,
        uint64_t                                    objectHandle,
        VkPrivateDataSlot                           privateDataSlot,
        uint64_t*                                   pData);

    // Provided by VK_EXT_private_data
    // Equivalent to vkGetPrivateData
    void vkGetPrivateDataEXT(
        VkDevice                                    device,
        VkObjectType                                objectType,
        uint64_t                                    objectHandle,
        VkPrivateDataSlot                           privateDataSlot,
        uint64_t*                                   pData);

- `device` is the device that created the object.

- `objectType` is a [VkObjectType](debugging.md#VkObjectType) specifying the type of object data is associated with.

- `objectHandle` is a handle to the object data is associated with.

- `privateDataSlot` is a handle to a [VkPrivateDataSlot](#VkPrivateDataSlot) specifying location of private data pointer storage.

- `pData` is a pointer to specify where application-defined data is returned. If `privateDataSlot` was not created with [VK_PRIVATE_DATA_SLOT_CREATE_BASE_OBJECT_HANDLE_BIT_NV](#VkPrivateDataSlotCreateFlagBitsEXT), `0` will be written in the absence of a previous call to `vkSetPrivateData` using the object specified by `objectHandle`. If `privateDataSlot` was created with [VK_PRIVATE_DATA_SLOT_CREATE_BASE_OBJECT_HANDLE_BIT_NV](#VkPrivateDataSlotCreateFlagBitsEXT), the implementation's base handle for the object is written to `pData`. The base handle is the value of `objectHandle` as received by the implementation after traversal of the dispatch chain.

  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Due to platform details on Android, implementations might not be able to reliably return `0` from calls to `vkGetPrivateData` for [VkSwapchainKHR](VK_KHR_surface/wsi.md#VkSwapchainKHR) objects on which `vkSetPrivateData` has not previously been called. This erratum is exclusive to the Android platform and objects of type [VkSwapchainKHR](VK_KHR_surface/wsi.md#VkSwapchainKHR).
  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

## Valid Usage

- VUID-vkGetPrivateData-objectType-04018\
  `objectHandle` **must** be `device` or a child of `device`

- VUID-vkGetPrivateData-objectHandle-09498\
  `objectHandle` **must** be a valid handle to an object of type `objectType`

## Valid Usage (Implicit)

- VUID-vkGetPrivateData-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkGetPrivateData-objectType-parameter\
  `objectType` **must** be a valid [VkObjectType](debugging.md#VkObjectType) value

- VUID-vkGetPrivateData-privateDataSlot-parameter\
  `privateDataSlot` **must** be a valid [VkPrivateDataSlot](#VkPrivateDataSlot) handle

- VUID-vkGetPrivateData-pData-parameter\
  `pData` **must** be a valid pointer to a `uint64_t` value

- VUID-vkGetPrivateData-privateDataSlot-parent\
  `privateDataSlot` **must** have been created, allocated, or retrieved from `device`
