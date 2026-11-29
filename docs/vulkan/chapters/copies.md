# Copy Commands

An application **can** copy buffer and image data using several methods described in this chapter, depending on the type of data transfer.

All copy commands are treated as "transfer" operations for the purposes of synchronization barriers.

All copy commands that have a source format with an X component in its format description read [poison](fundamentals.md#fundamentals-poison) values from those bits.

All copy commands that have a destination format with an X component in its format description write [poison](fundamentals.md#fundamentals-poison) values to those bits.

## Copying Data Between Memory Ranges {#copies-memory-ranges}

To copy data between memory ranges, call:

    // Provided by VK_KHR_device_address_commands
    void vkCmdCopyMemoryKHR(
        VkCommandBuffer                             commandBuffer,
        const VkCopyDeviceMemoryInfoKHR*            pCopyMemoryInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyMemoryInfo` is a pointer to a [VkCopyDeviceMemoryInfoKHR](#VkCopyDeviceMemoryInfoKHR) structure describing the copies to perform.

### Valid Usage

- VUID-vkCmdCopyMemoryKHR-commandBuffer-13012\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, the `srcFlags` member of all elements of `pCopyMemoryInfo->pRegions` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-vkCmdCopyMemoryKHR-commandBuffer-13013\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, the `dstFlags` member of all elements of `pCopyMemoryInfo->pRegions` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-vkCmdCopyMemoryKHR-commandBuffer-13014\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, the `dstFlags` member of all elements of `pCopyMemoryInfo->pRegions` **must** include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

### Valid Usage (Implicit)

- VUID-vkCmdCopyMemoryKHR-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyMemoryKHR-pCopyMemoryInfo-parameter\
  If `pCopyMemoryInfo` is not `NULL`, `pCopyMemoryInfo` **must** be a valid pointer to a valid [VkCopyDeviceMemoryInfoKHR](#VkCopyDeviceMemoryInfoKHR) structure

- VUID-vkCmdCopyMemoryKHR-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyMemoryKHR-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyMemoryKHR-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyMemoryKHR-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyMemoryKHR-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_TRANSFER_BIT                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyMemoryKHR is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkCopyDeviceMemoryInfoKHR` structure is defined as:

    // Provided by VK_KHR_device_address_commands
    typedef struct VkCopyDeviceMemoryInfoKHR {
        VkStructureType                 sType;
        const void*                     pNext;
        uint32_t                        regionCount;
        const VkDeviceMemoryCopyKHR*    pRegions;
    } VkCopyDeviceMemoryInfoKHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `regionCount` is the number of copies to be performed.

- `pRegions` is a pointer to an array of [VkDeviceMemoryCopyKHR](#VkDeviceMemoryCopyKHR) structures describing individual copy operations between two memory ranges.

### Valid Usage

- VUID-VkCopyDeviceMemoryInfoKHR-srcRange-13015\
  The range of memory backing the address range defined by the `srcRange` member of any element of `pRegions` **must** not overlap the memory backing the address range defined by the `srcRange` or `dstRange` of any element of `pRegions`

### Valid Usage (Implicit)

- VUID-VkCopyDeviceMemoryInfoKHR-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_DEVICE_MEMORY_INFO_KHR](fundamentals.md#VkStructureType)

- VUID-VkCopyDeviceMemoryInfoKHR-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyDeviceMemoryInfoKHR-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkDeviceMemoryCopyKHR](#VkDeviceMemoryCopyKHR) structures

- VUID-VkCopyDeviceMemoryInfoKHR-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

The `VkDeviceMemoryCopyKHR` structure is defined as:

    // Provided by VK_KHR_device_address_commands
    typedef struct VkDeviceMemoryCopyKHR {
        VkStructureType             sType;
        const void*                 pNext;
        VkDeviceAddressRangeKHR     srcRange;
        VkAddressCommandFlagsKHR    srcFlags;
        VkDeviceAddressRangeKHR     dstRange;
        VkAddressCommandFlagsKHR    dstFlags;
    } VkDeviceMemoryCopyKHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcRange` is a [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) structure defining the source memory to copy from.

- `srcFlags` is a [VkAddressCommandFlagsKHR](fundamentals.md#VkAddressCommandFlagsKHR) value defining the copy flags for the source address range.

- `dstRange` is a [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) structure defining the destination memory to copy to.

- `dstFlags` is a [VkAddressCommandFlagsKHR](fundamentals.md#VkAddressCommandFlagsKHR) value defining the copy flags for the destination address range.

This structure defines a copy operation where `srcRange.size` bytes will be copied from `srcRange.address` to `dstRange.address`.

### Valid Usage

- VUID-VkDeviceMemoryCopyKHR-srcRange-13097\
  If the range specified by `srcRange` is not bound completely to memory when accessed, `srcFlags` **must** not include [VK_ADDRESS_COMMAND_FULLY_BOUND_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-srcRange-13098\
  If the buffer from which the range specified by `srcRange` was queried was created with [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcFlags` **must** include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-srcRange-13099\
  If the buffer from which the range specified by `srcRange` was queried was created without [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcFlags` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-srcFlags-13100\
  `srcFlags` **must** not include both [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-srcRange-13122\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `srcRange`, was created with [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `srcFlags` **must** include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-srcRange-13123\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `srcRange`, was created without [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `srcFlags` **must** not include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-srcFlags-13101\
  `srcFlags` **must** not include both [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-srcRange-13124\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `srcRange`, was created with [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `srcFlags` **must** include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-srcRange-13125\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `srcRange`, was created without [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `srcFlags` **must** not include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

<!-- -->

- VUID-VkDeviceMemoryCopyKHR-dstRange-13097\
  If the range specified by `dstRange` is not bound completely to memory when accessed, `dstFlags` **must** not include [VK_ADDRESS_COMMAND_FULLY_BOUND_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-dstRange-13098\
  If the buffer from which the range specified by `dstRange` was queried was created with [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstFlags` **must** include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-dstRange-13099\
  If the buffer from which the range specified by `dstRange` was queried was created without [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstFlags` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-dstFlags-13100\
  `dstFlags` **must** not include both [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-dstRange-13122\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `dstRange`, was created with [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `dstFlags` **must** include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-dstRange-13123\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `dstRange`, was created without [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `dstFlags` **must** not include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-dstFlags-13101\
  `dstFlags` **must** not include both [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-dstRange-13124\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `dstRange`, was created with [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `dstFlags` **must** include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-dstRange-13125\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `dstRange`, was created without [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `dstFlags` **must** not include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryCopyKHR-size-13016\
  The `size` member of `dstRange` **must** be greater than or equal to the `size` member of `srcRange`

- VUID-VkDeviceMemoryCopyKHR-srcRange-13017\
  The buffer from which `srcRange` was queried **must** have been created with [VK_BUFFER_USAGE_TRANSFER_SRC_BIT](resources.md#VkBufferUsageFlagBits)

- VUID-VkDeviceMemoryCopyKHR-dstRange-13018\
  The buffer from which `dstRange` was queried **must** have been created with [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits)

### Valid Usage (Implicit)

- VUID-VkDeviceMemoryCopyKHR-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_DEVICE_MEMORY_COPY_KHR](fundamentals.md#VkStructureType)

- VUID-VkDeviceMemoryCopyKHR-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkDeviceMemoryCopyKHR-srcFlags-parameter\
  If `srcFlags` is not `0`, `srcFlags` **must** be a valid combination of [VkAddressCommandFlagBitsKHR](fundamentals.md#VkAddressCommandFlagBitsKHR) values

- VUID-VkDeviceMemoryCopyKHR-dstFlags-parameter\
  If `dstFlags` is not `0`, `dstFlags` **must** be a valid combination of [VkAddressCommandFlagBitsKHR](fundamentals.md#VkAddressCommandFlagBitsKHR) values

## Copying Data Between Buffers {#copies-buffers}

To copy data between buffer objects, call:

    // Provided by VK_VERSION_1_0
    void vkCmdCopyBuffer(
        VkCommandBuffer                             commandBuffer,
        VkBuffer                                    srcBuffer,
        VkBuffer                                    dstBuffer,
        uint32_t                                    regionCount,
        const VkBufferCopy*                         pRegions);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `srcBuffer` is the source buffer.

- `dstBuffer` is the destination buffer.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkBufferCopy](#VkBufferCopy) structures specifying the regions to copy.

Each source region specified by `pRegions` is copied from the source buffer to the destination region of the destination buffer.

### Valid Usage

- VUID-vkCmdCopyBuffer-commandBuffer-01822\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcBuffer` **must** not be a protected buffer

- VUID-vkCmdCopyBuffer-commandBuffer-01823\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstBuffer` **must** not be a protected buffer

- VUID-vkCmdCopyBuffer-commandBuffer-01824\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstBuffer` **must** not be an unprotected buffer

<!-- -->

- VUID-vkCmdCopyBuffer-srcOffset-00113\
  The `srcOffset` member of each element of `pRegions` **must** be less than the size of `srcBuffer`

- VUID-vkCmdCopyBuffer-dstOffset-00114\
  The `dstOffset` member of each element of `pRegions` **must** be less than the size of `dstBuffer`

- VUID-vkCmdCopyBuffer-size-00115\
  The `size` member of each element of `pRegions` **must** be less than or equal to the size of `srcBuffer` minus `srcOffset`

- VUID-vkCmdCopyBuffer-size-00116\
  The `size` member of each element of `pRegions` **must** be less than or equal to the size of `dstBuffer` minus `dstOffset`

- VUID-vkCmdCopyBuffer-pRegions-00117\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region

- VUID-vkCmdCopyBuffer-pRegions-12482\
  Each memory location accessed by this command **must** not be accessed by more than one destination region

- VUID-vkCmdCopyBuffer-srcBuffer-00118\
  `srcBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_SRC_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdCopyBuffer-srcBuffer-00119\
  If `srcBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdCopyBuffer-dstBuffer-00120\
  `dstBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdCopyBuffer-dstBuffer-00121\
  If `dstBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

### Valid Usage (Implicit)

- VUID-vkCmdCopyBuffer-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyBuffer-srcBuffer-parameter\
  `srcBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdCopyBuffer-dstBuffer-parameter\
  `dstBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdCopyBuffer-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkBufferCopy](#VkBufferCopy) structures

- VUID-vkCmdCopyBuffer-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyBuffer-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyBuffer-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyBuffer-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyBuffer-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdCopyBuffer-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-vkCmdCopyBuffer-commonparent\
  Each of `commandBuffer`, `dstBuffer`, and `srcBuffer` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyBuffer is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkBufferCopy` structure is defined as:

    // Provided by VK_VERSION_1_0
    typedef struct VkBufferCopy {
        VkDeviceSize    srcOffset;
        VkDeviceSize    dstOffset;
        VkDeviceSize    size;
    } VkBufferCopy;

- `srcOffset` is the starting offset in bytes from the start of `srcBuffer`.

- `dstOffset` is the starting offset in bytes from the start of `dstBuffer`.

- `size` is the number of bytes to copy.

### Valid Usage

- VUID-VkBufferCopy-size-01988\
  The `size` **must** be greater than `0`

A more extensible version of the copy buffer command is defined below.

To copy data between buffer objects, call:

    // Provided by VK_VERSION_1_3
    void vkCmdCopyBuffer2(
        VkCommandBuffer                             commandBuffer,
        const VkCopyBufferInfo2*                    pCopyBufferInfo);

    // Provided by VK_KHR_copy_commands2
    // Equivalent to vkCmdCopyBuffer2
    void vkCmdCopyBuffer2KHR(
        VkCommandBuffer                             commandBuffer,
        const VkCopyBufferInfo2*                    pCopyBufferInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyBufferInfo` is a pointer to a [VkCopyBufferInfo2](#VkCopyBufferInfo2) structure describing the copy parameters.

Each source region specified by `pCopyBufferInfo->pRegions` is copied from the source buffer to the destination region of the destination buffer.

### Valid Usage

- VUID-vkCmdCopyBuffer2-commandBuffer-01822\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcBuffer` **must** not be a protected buffer

- VUID-vkCmdCopyBuffer2-commandBuffer-01823\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstBuffer` **must** not be a protected buffer

- VUID-vkCmdCopyBuffer2-commandBuffer-01824\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstBuffer` **must** not be an unprotected buffer

### Valid Usage (Implicit)

- VUID-vkCmdCopyBuffer2-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyBuffer2-pCopyBufferInfo-parameter\
  `pCopyBufferInfo` **must** be a valid pointer to a valid [VkCopyBufferInfo2](#VkCopyBufferInfo2) structure

- VUID-vkCmdCopyBuffer2-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyBuffer2-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyBuffer2-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyBuffer2-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyBuffer2-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyBuffer2 is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkCopyBufferInfo2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkCopyBufferInfo2 {
        VkStructureType         sType;
        const void*             pNext;
        VkBuffer                srcBuffer;
        VkBuffer                dstBuffer;
        uint32_t                regionCount;
        const VkBufferCopy2*    pRegions;
    } VkCopyBufferInfo2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkCopyBufferInfo2
    typedef VkCopyBufferInfo2 VkCopyBufferInfo2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcBuffer` is the source buffer.

- `dstBuffer` is the destination buffer.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkBufferCopy2](#VkBufferCopy2) structures specifying the regions to copy.

### Valid Usage

- VUID-VkCopyBufferInfo2-srcOffset-00113\
  The `srcOffset` member of each element of `pRegions` **must** be less than the size of `srcBuffer`

- VUID-VkCopyBufferInfo2-dstOffset-00114\
  The `dstOffset` member of each element of `pRegions` **must** be less than the size of `dstBuffer`

- VUID-VkCopyBufferInfo2-size-00115\
  The `size` member of each element of `pRegions` **must** be less than or equal to the size of `srcBuffer` minus `srcOffset`

- VUID-VkCopyBufferInfo2-size-00116\
  The `size` member of each element of `pRegions` **must** be less than or equal to the size of `dstBuffer` minus `dstOffset`

- VUID-VkCopyBufferInfo2-pRegions-00117\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region

- VUID-VkCopyBufferInfo2-pRegions-12482\
  Each memory location accessed by this command **must** not be accessed by more than one destination region

- VUID-VkCopyBufferInfo2-srcBuffer-00118\
  `srcBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_SRC_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-VkCopyBufferInfo2-srcBuffer-00119\
  If `srcBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyBufferInfo2-dstBuffer-00120\
  `dstBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-VkCopyBufferInfo2-dstBuffer-00121\
  If `dstBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

### Valid Usage (Implicit)

- VUID-VkCopyBufferInfo2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_BUFFER_INFO_2](fundamentals.md#VkStructureType)

- VUID-VkCopyBufferInfo2-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyBufferInfo2-srcBuffer-parameter\
  `srcBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-VkCopyBufferInfo2-dstBuffer-parameter\
  `dstBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-VkCopyBufferInfo2-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkBufferCopy2](#VkBufferCopy2) structures

- VUID-VkCopyBufferInfo2-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-VkCopyBufferInfo2-commonparent\
  Both of `dstBuffer`, and `srcBuffer` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

The `VkBufferCopy2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkBufferCopy2 {
        VkStructureType    sType;
        const void*        pNext;
        VkDeviceSize       srcOffset;
        VkDeviceSize       dstOffset;
        VkDeviceSize       size;
    } VkBufferCopy2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkBufferCopy2
    typedef VkBufferCopy2 VkBufferCopy2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcOffset` is the starting offset in bytes from the start of `srcBuffer`.

- `dstOffset` is the starting offset in bytes from the start of `dstBuffer`.

- `size` is the number of bytes to copy.

### Valid Usage

- VUID-VkBufferCopy2-size-01988\
  The `size` **must** be greater than `0`

### Valid Usage (Implicit)

- VUID-VkBufferCopy2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_BUFFER_COPY_2](fundamentals.md#VkStructureType)

- VUID-VkBufferCopy2-pNext-pNext\
  `pNext` **must** be `NULL`

## Copying Data Between Images {#copies-images}

To copy data between image objects, call:

    // Provided by VK_VERSION_1_0
    void vkCmdCopyImage(
        VkCommandBuffer                             commandBuffer,
        VkImage                                     srcImage,
        VkImageLayout                               srcImageLayout,
        VkImage                                     dstImage,
        VkImageLayout                               dstImageLayout,
        uint32_t                                    regionCount,
        const VkImageCopy*                          pRegions);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `srcImage` is the source image.

- `srcImageLayout` is the current layout of the source image subresource.

- `dstImage` is the destination image.

- `dstImageLayout` is the current layout of the destination image subresource.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkImageCopy](#VkImageCopy) structures specifying the regions to copy.

Each source region specified by `pRegions` is copied from the source image to the destination region of the destination image.

If any region accesses a depth aspect in `dstImage` and the [`VK_EXT_depth_range_unrestricted`](../appendices/extensions.md#VK_EXT_depth_range_unrestricted) extension is not enabled, values copied from `srcImage` outside of the range \[0,1\] will be written as [poison](fundamentals.md#fundamentals-poison) to the destination image.

Copy regions for each image **must** be aligned to a multiple of the texel block extent in each dimension, except at the edges of the image, where region extents **must** match the edge of the image.

The texels in the images are accessed as follows.

Texels at each coordinate (x,y,z,layer) in an image subresource are accessed, where:

: x is in the range \[offset.x, offset.x + extent.width),

: y is in the range \[offset.y, offset.y + extent.height),

: z is in the range \[offset.z, offset.z + extent.depth),

: layer is in the range \[subresource.baseArrayLayer, subresource.baseArrayLayer + subresource.layerCount)

where for `srcImage`, *offset*, *extent*, and *subresource* are `srcOffset`, `extent`, and `srcSubresource` for each region, respectively.

For `dstImage`, *offset*, *extent*, and *subresource* are `dstOffset`, `extent`, and `dstSubresource` for each region, respectively, where `dstOffset` and `extent` are first [size-adjusted](formats.md#formats-size-compatibility) if the format of the destination image has a different [block extent](formats.md#formats-compatibility-classes) than the format of the source image (e.g. one is a compressed format).

[Multi-planar images](formats.md#formats-multiplanar) **can** only be copied on a per-plane basis, and the subresources used in each region when copying to or from such images **must** specify only one plane, though different regions **can** specify different planes. When copying planes of multi-planar images, the format considered is the [compatible format for that plane](formats.md#formats-compatible-planes), rather than the format of the multi-planar image.

Image data **can** be copied between images with different image types. If one image is [VK_IMAGE_TYPE_3D](resources.md#VkImageType) and the other image is [VK_IMAGE_TYPE_2D](resources.md#VkImageType) with multiple layers, then each slice is copied to or from a different layer; `depth` slices in the 3D image correspond to `layerCount` layers in the 2D image, with an effective `depth` of `1` used for the 2D image. If the [`maintenance5`](features.md#features-maintenance5) feature is enabled, all other combinations are allowed and function as if 1D images are 2D images with a height of 1. Otherwise, other combinations of image types are disallowed.

The memory locations accessed by the source and destination images overlap if they [alias each other](resources.md#resources-memory-aliasing), both `srcSubresource` and `dstSubresource` overlap the aliased range, and any of the following are true:

- Their contents are not able to be interpreted in consistent ways

- If the aliased regions are *host-accessible*, their accessed regions defined above overlap, where the memory locations accessed by the texels of a [linear image](../appendices/glossary.md#glossary-linear-resource) are according to its [VkSubresourceLayout](resources.md#VkSubresourceLayout)

- Otherwise, their accessed texel ranges share any of the same texel coordinates

The memory locations of an image overlap if those two ranges share any of the same texel coordinates in the same image aspects.

### Valid Usage

- VUID-vkCmdCopyImage-commandBuffer-01825\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcImage` **must** not be a protected image

- VUID-vkCmdCopyImage-commandBuffer-01826\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be a protected image

- VUID-vkCmdCopyImage-commandBuffer-01827\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be an unprotected image

- VUID-vkCmdCopyImage-commandBuffer-10217\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), and the [`maintenance10`](features.md#features-maintenance10) feature is not enabled, for each element of `pRegions`, where the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits), the `aspectMask` of `dstSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImage-commandBuffer-11782\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `dstSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage-commandBuffer-11783\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `dstSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage-commandBuffer-11784\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `dstSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage-commandBuffer-11785\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `dstSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage-commandBuffer-12449\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and `srcSubresource.aspectMask` or `dstSubresource.aspectMask` of any element of `pRegions` contain [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then both `srcImage` and `dstImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-vkCmdCopyImage-commandBuffer-10218\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), and the [`maintenance10`](features.md#features-maintenance10) feature is not enabled, for each element of `pRegions`, where the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) then the `aspectMask` of `srcSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImage-commandBuffer-11786\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `srcSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage-commandBuffer-11787\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `srcSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage-commandBuffer-11788\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `srcSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage-commandBuffer-11789\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `srcSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

<!-- -->

- VUID-vkCmdCopyImage-pRegions-00124\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, as specified by `pRegions` and accessed according to [Copy Image Addressing](#copies-images-addressing)

- VUID-vkCmdCopyImage-pRegions-12484\
  Each memory location accessed by this command **must** not be accessed by more than one destination region, as specified by `pRegions` and accessed according to [Copy Image Addressing](#copies-images-addressing)

- VUID-vkCmdCopyImage-srcImage-01995\
  The [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_SRC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdCopyImage-srcImageLayout-00128\
  `srcImageLayout` **must** specify the layout of the image subresources of `srcImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-vkCmdCopyImage-srcImageLayout-01917\
  `srcImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-vkCmdCopyImage-srcImage-09460\
  If `srcImage` and `dstImage` are the same, and any element of `pRegions` contains the `srcSubresource` and `dstSubresource` with matching `mipLevel` and overlapping array layers, then the `srcImageLayout` and `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout)

- VUID-vkCmdCopyImage-dstImage-01996\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdCopyImage-dstImageLayout-00133\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-vkCmdCopyImage-dstImageLayout-01395\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-vkCmdCopyImage-srcImage-01548\
  If the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` is not a [multi-planar format](formats.md#formats-multiplanar), the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` **must** be [size-compatible](formats.md#formats-size-compatibility)

- VUID-vkCmdCopyImage-None-01549\
  In a copy to or from a plane of a [multi-planar image](formats.md#formats-multiplanar), the [VkFormat](formats.md#VkFormat) of the image and plane **must** be compatible according to [the description of compatible planes](formats.md#formats-compatible-planes) for the plane being copied

- VUID-vkCmdCopyImage-srcImage-09247\
  If the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` is a [compressed image format](../appendices/compressedtex.md#compressed_image_formats), the formats **must** have the same texel block extent

- VUID-vkCmdCopyImage-srcImage-00136\
  The sample count of `srcImage` and `dstImage` **must** match

- VUID-vkCmdCopyImage-srcOffset-01783\
  The `srcOffset` and `extent` members of each element of `pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-vkCmdCopyImage-dstOffset-01784\
  The `dstOffset` and `extent` members of each element of `pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-vkCmdCopyImage-srcImage-01551\
  If neither `srcImage` nor `dstImage` has a [multi-planar format](formats.md#formats-multiplanar) and the [`maintenance8`](features.md#features-maintenance8) feature is not enabled then for each element of `pRegions`, `srcSubresource.aspectMask` and `dstSubresource.aspectMask` **must** match

- VUID-vkCmdCopyImage-pRegions-12201\
  For each element of `pRegions` where `srcSubresource.aspectMask` and `dstSubresource.aspectMask` each contain at least one of [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), `srcSubresource.aspectMask` and `dstSubresource.aspectMask` **must** match

- VUID-vkCmdCopyImage-srcSubresource-10214\
  If `srcSubresource.aspectMask` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits), then `dstSubresource.aspectMask` **must** not contain both [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) and [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImage-dstSubresource-10215\
  If `dstSubresource.aspectMask` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits), then `srcSubresource.aspectMask` **must** not contain both [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) and [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImage-srcImage-08713\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `srcSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-vkCmdCopyImage-dstImage-08714\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `dstSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-vkCmdCopyImage-srcImage-01556\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar) and the `dstImage` does not have a multi-planar image format, then for each element of `pRegions`, `dstSubresource.aspectMask` **must** be [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImage-dstImage-01557\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar) and the `srcImage` does not have a multi-planar image format, then for each element of `pRegions`, `srcSubresource.aspectMask` **must** be [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImage-srcSubresource-10211\
  If `srcSubresource.aspectMask` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and `dstSubresource.aspectMask` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [VkFormat](formats.md#VkFormat) values of `srcImage` and `dstImage` **must** be compatible according to [the list of compatible depth-stencil and color formats](formats.md#formats-compatible-zs-color)

- VUID-vkCmdCopyImage-srcSubresource-10212\
  If `srcSubresource.aspectMask` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits) and `dstSubresource.aspectMask` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits), then the [VkFormat](formats.md#VkFormat) values of `srcImage` and `dstImage` **must** be compatible according to [the list of compatible depth-stencil and color formats](formats.md#formats-compatible-zs-color)

- VUID-vkCmdCopyImage-apiVersion-07932\
  If the [VK_KHR_maintenance1](../appendices/extensions.md#VK_KHR_maintenance1) extension is not enabled, or [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, and either `srcImage` or `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.baseArrayLayer` and `dstSubresource.baseArrayLayer` **must** both be `0`, and `srcSubresource.layerCount` and `dstSubresource.layerCount` **must** both be `1`

- VUID-vkCmdCopyImage-srcImage-04443\
  If `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.baseArrayLayer` **must** be `0` and `srcSubresource.layerCount` **must** be `1`

- VUID-vkCmdCopyImage-dstImage-04444\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `dstSubresource.baseArrayLayer` **must** be `0` and `dstSubresource.layerCount` **must** be `1`

- VUID-vkCmdCopyImage-aspectMask-00142\
  For each element of `pRegions`, `srcSubresource.aspectMask` **must** specify aspects present in `srcImage`

- VUID-vkCmdCopyImage-aspectMask-00143\
  For each element of `pRegions`, `dstSubresource.aspectMask` **must** specify aspects present in `dstImage`

- VUID-vkCmdCopyImage-srcOffset-00144\
  For each element of `pRegions`, `srcOffset.x` and (`extent.width` + `srcOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `srcSubresource` of `srcImage`

- VUID-vkCmdCopyImage-srcOffset-00145\
  For each element of `pRegions`, `srcOffset.y` and (`extent.height` + `srcOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `srcSubresource` of `srcImage`

- VUID-vkCmdCopyImage-srcImage-00146\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.y` **must** be `0` and `extent.height` **must** be `1`

- VUID-vkCmdCopyImage-srcOffset-00147\
  If `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.z` and (`extent.depth` + `srcOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `srcSubresource` of `srcImage`

- VUID-vkCmdCopyImage-srcImage-01785\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.z` **must** be `0` and `extent.depth` **must** be `1`

- VUID-vkCmdCopyImage-dstImage-01786\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.z` **must** be `0`

- VUID-vkCmdCopyImage-srcImage-10907\
  If either the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` is not a [compressed image format](../appendices/compressedtex.md#compressed_image_formats), and `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** be `1`

- VUID-vkCmdCopyImage-srcImage-01787\
  If `srcImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.z` **must** be `0`

- VUID-vkCmdCopyImage-dstImage-01788\
  If `dstImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.z` **must** be `0`

- VUID-vkCmdCopyImage-apiVersion-07933\
  If the [VK_KHR_maintenance1](../appendices/extensions.md#VK_KHR_maintenance1) extension is not enabled, and [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, `srcImage` and `dstImage` **must** have the same [VkImageType](resources.md#VkImageType)

- VUID-vkCmdCopyImage-apiVersion-08969\
  If the [VK_KHR_maintenance1](../appendices/extensions.md#VK_KHR_maintenance1) extension is not enabled, and [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, `srcImage` or `dstImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** be `1`

- VUID-vkCmdCopyImage-srcImage-07743\
  If `srcImage` and `dstImage` have a different [VkImageType](resources.md#VkImageType), and the [`maintenance5`](features.md#features-maintenance5) feature is not enabled, one **must** be [VK_IMAGE_TYPE_3D](resources.md#VkImageType) and the other **must** be [VK_IMAGE_TYPE_2D](resources.md#VkImageType)

- VUID-vkCmdCopyImage-srcImage-08793\
  If `srcImage` and `dstImage` have the same [VkImageType](resources.md#VkImageType), for each element of `pRegions`, if neither of the `layerCount` members of `srcSubresource` or `dstSubresource` are [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the `layerCount` members of `srcSubresource` or `dstSubresource` **must** match

- VUID-vkCmdCopyImage-srcImage-08794\
  If `srcImage` and `dstImage` have the same [VkImageType](resources.md#VkImageType), and one of the `layerCount` members of `srcSubresource` or `dstSubresource` is [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the other member **must** be either [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS) or equal to the `arrayLayers` member of the [VkImageCreateInfo](resources.md#VkImageCreateInfo) used to create the image minus `baseArrayLayer`

- VUID-vkCmdCopyImage-srcImage-01790\
  If `srcImage` and `dstImage` are both of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** be `1`

- VUID-vkCmdCopyImage-srcImage-01791\
  If `srcImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), and `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** equal `srcSubresource.layerCount`

- VUID-vkCmdCopyImage-dstImage-01792\
  If `dstImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), and `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** equal `dstSubresource.layerCount`

- VUID-vkCmdCopyImage-dstOffset-00150\
  For each element of `pRegions`, `dstOffset.x` and (`extent.width` + `dstOffset.x`), where `extent` is [adjusted for size-compatibility](formats.md#formats-size-compatibility), **must** both be greater than or equal to `0` and less than or equal to the width of the specified `dstSubresource` of `dstImage`

- VUID-vkCmdCopyImage-dstOffset-00151\
  For each element of `pRegions`, `dstOffset.y` and (`extent.height` + `dstOffset.y`), where `extent` is [adjusted for size-compatibility](formats.md#formats-size-compatibility), **must** both be greater than or equal to `0` and less than or equal to the height of the specified `dstSubresource` of `dstImage`

- VUID-vkCmdCopyImage-dstImage-00152\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.y` **must** be `0`

- VUID-vkCmdCopyImage-srcImage-10908\
  If either the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` is not a [compressed image format](../appendices/compressedtex.md#compressed_image_formats), and `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `extent.height` **must** be `1`, where `extent` is [adjusted for size-compatibility](formats.md#formats-size-compatibility)

- VUID-vkCmdCopyImage-dstOffset-00153\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.z` and (`extent.depth` + `dstOffset.z`), where `extent` is [adjusted for size-compatibility](formats.md#formats-size-compatibility), **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `dstSubresource` of `dstImage`

- VUID-vkCmdCopyImage-pRegions-07278\
  For each element of `pRegions`, `srcOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImage-pRegions-07279\
  For each element of `pRegions`, `srcOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImage-pRegions-07280\
  For each element of `pRegions`, `srcOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImage-pRegions-07281\
  For each element of `pRegions`, `dstOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyImage-pRegions-07282\
  For each element of `pRegions`, `dstOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyImage-pRegions-07283\
  For each element of `pRegions`, `dstOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyImage-srcImage-01728\
  For each element of `pRegions`, if the sum of `srcOffset.x` and `extent.width` does not equal the width of the subresource specified by `srcSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImage-srcImage-01729\
  For each element of `pRegions`, if the sum of `srcOffset.y` and `extent.height` does not equal the height of the subresource specified by `srcSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImage-srcImage-01730\
  For each element of `pRegions`, if the sum of `srcOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImage-aspect-06662\
  If the `aspect` member of any element of `pRegions` includes any flag other than [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits) or `srcImage` was not created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdCopyImage-aspect-06663\
  If the `aspect` member of any element of `pRegions` includes any flag other than [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits) or `dstImage` was not created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdCopyImage-aspect-06664\
  If the `aspect` member of any element of `pRegions` includes [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), and `srcImage` was created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdCopyImage-aspect-06665\
  If the `aspect` member of any element of `pRegions` includes [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), and `dstImage` was created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

<!-- -->

- VUID-vkCmdCopyImage-srcImage-07966\
  If `srcImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdCopyImage-srcSubresource-07967\
  The `srcSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-vkCmdCopyImage-srcSubresource-07968\
  If `srcSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `srcSubresource.baseArrayLayer` + `srcSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-vkCmdCopyImage-srcImage-07969\
  `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-vkCmdCopyImage-dstImage-07966\
  If `dstImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdCopyImage-dstSubresource-07967\
  The `dstSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdCopyImage-dstSubresource-07968\
  If `dstSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `dstSubresource.baseArrayLayer` + `dstSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdCopyImage-dstImage-07969\
  `dstImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

### Valid Usage (Implicit)

- VUID-vkCmdCopyImage-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyImage-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-vkCmdCopyImage-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdCopyImage-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-vkCmdCopyImage-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdCopyImage-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkImageCopy](#VkImageCopy) structures

- VUID-vkCmdCopyImage-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyImage-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyImage-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyImage-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyImage-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdCopyImage-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-vkCmdCopyImage-commonparent\
  Each of `commandBuffer`, `dstImage`, and `srcImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyImage is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkImageCopy` structure is defined as:

    // Provided by VK_VERSION_1_0
    typedef struct VkImageCopy {
        VkImageSubresourceLayers    srcSubresource;
        VkOffset3D                  srcOffset;
        VkImageSubresourceLayers    dstSubresource;
        VkOffset3D                  dstOffset;
        VkExtent3D                  extent;
    } VkImageCopy;

- `srcSubresource` and `dstSubresource` are [VkImageSubresourceLayers](#VkImageSubresourceLayers) structures specifying the image subresources of the images used for the source and destination image data, respectively.

- `srcOffset` and `dstOffset` select the initial `x`, `y`, and `z` offsets in texels of the sub-regions of the source and destination image data.

- `extent` is the size in texels of the image to copy in `width`, `height` and `depth`.

### Valid Usage

- VUID-VkImageCopy-apiVersion-07940\
  If the [VK_KHR_sampler_ycbcr_conversion](../appendices/extensions.md#VK_KHR_sampler_ycbcr_conversion) extension is not enabled, and [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, the `aspectMask` member of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageCopy-apiVersion-07941\
  If the [VK_KHR_maintenance1](../appendices/extensions.md#VK_KHR_maintenance1) extension is not enabled, and [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, the `layerCount` member of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageCopy-extent-06668\
  `extent.width` **must** not be 0

- VUID-VkImageCopy-extent-06669\
  `extent.height` **must** not be 0

- VUID-VkImageCopy-extent-06670\
  `extent.depth` **must** not be 0

### Valid Usage (Implicit)

- VUID-VkImageCopy-srcSubresource-parameter\
  `srcSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

- VUID-VkImageCopy-dstSubresource-parameter\
  `dstSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

The `VkImageSubresourceLayers` structure is defined as:

    // Provided by VK_VERSION_1_0
    typedef struct VkImageSubresourceLayers {
        VkImageAspectFlags    aspectMask;
        uint32_t              mipLevel;
        uint32_t              baseArrayLayer;
        uint32_t              layerCount;
    } VkImageSubresourceLayers;

- `aspectMask` is a combination of [VkImageAspectFlagBits](resources.md#VkImageAspectFlagBits), selecting the color, depth and/or stencil aspects to be copied.

- `mipLevel` is the mipmap level to copy.

- `baseArrayLayer` and `layerCount` are the starting layer and number of layers to copy.

### Valid Usage

- VUID-VkImageSubresourceLayers-aspectMask-00167\
  If `aspectMask` contains [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits), it **must** not contain either of [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-VkImageSubresourceLayers-aspectMask-00168\
  `aspectMask` **must** not contain [VK_IMAGE_ASPECT_METADATA_BIT](resources.md#VkImageAspectFlagBits)

- VUID-VkImageSubresourceLayers-aspectMask-02247\
  `aspectMask` **must** not include `VK_IMAGE_ASPECT_MEMORY_PLANE`*`_i_`*`BIT_EXT` for any index *i*

- VUID-VkImageSubresourceLayers-layerCount-09243\
  If the [`maintenance5`](features.md#features-maintenance5) feature is not enabled, `layerCount` **must** not be [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS)

- VUID-VkImageSubresourceLayers-layerCount-01700\
  If `layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), it **must** be greater than 0

### Valid Usage (Implicit)

- VUID-VkImageSubresourceLayers-aspectMask-parameter\
  `aspectMask` **must** be a valid combination of [VkImageAspectFlagBits](resources.md#VkImageAspectFlagBits) values

A more extensible version of the copy image command is defined below.

To copy data between image objects, call:

    // Provided by VK_VERSION_1_3
    void vkCmdCopyImage2(
        VkCommandBuffer                             commandBuffer,
        const VkCopyImageInfo2*                     pCopyImageInfo);

    // Provided by VK_KHR_copy_commands2
    // Equivalent to vkCmdCopyImage2
    void vkCmdCopyImage2KHR(
        VkCommandBuffer                             commandBuffer,
        const VkCopyImageInfo2*                     pCopyImageInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyImageInfo` is a pointer to a [VkCopyImageInfo2](#VkCopyImageInfo2) structure describing the copy parameters.

This command is functionally identical to [vkCmdCopyImage](#vkCmdCopyImage), but includes extensible sub-structures that include `sType` and `pNext` parameters, allowing them to be more easily extended.

### Valid Usage

- VUID-vkCmdCopyImage2-commandBuffer-01825\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcImage` **must** not be a protected image

- VUID-vkCmdCopyImage2-commandBuffer-01826\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be a protected image

- VUID-vkCmdCopyImage2-commandBuffer-01827\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be an unprotected image

- VUID-vkCmdCopyImage2-commandBuffer-10217\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), and the [`maintenance10`](features.md#features-maintenance10) feature is not enabled, for each element of `pCopyImageInfo->pRegions`, where the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits), the `aspectMask` of `dstSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImage2-commandBuffer-11782\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageInfo->pRegions` the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `dstSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage2-commandBuffer-11783\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageInfo->pRegions` the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `dstSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage2-commandBuffer-11784\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageInfo->pRegions` the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `dstSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage2-commandBuffer-11785\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageInfo->pRegions` the `aspectMask` member of `srcSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `dstSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage2-commandBuffer-12449\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and `srcSubresource.aspectMask` or `dstSubresource.aspectMask` of any element of `pCopyImageInfo->pRegions` contain [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then both `srcImage` and `dstImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-vkCmdCopyImage2-commandBuffer-10218\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), and the [`maintenance10`](features.md#features-maintenance10) feature is not enabled, for each element of `pCopyImageInfo->pRegions`, where the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) then the `aspectMask` of `srcSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImage2-commandBuffer-11786\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageInfo->pRegions` the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `srcSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage2-commandBuffer-11787\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageInfo->pRegions` the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `srcSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage2-commandBuffer-11788\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageInfo->pRegions` the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `srcSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImage2-commandBuffer-11789\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageInfo->pRegions` the `aspectMask` member of `dstSubresource` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and the `aspectMask` of `srcSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

### Valid Usage (Implicit)

- VUID-vkCmdCopyImage2-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyImage2-pCopyImageInfo-parameter\
  `pCopyImageInfo` **must** be a valid pointer to a valid [VkCopyImageInfo2](#VkCopyImageInfo2) structure

- VUID-vkCmdCopyImage2-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyImage2-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyImage2-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyImage2-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyImage2-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyImage2 is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkCopyImageInfo2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkCopyImageInfo2 {
        VkStructureType        sType;
        const void*            pNext;
        VkImage                srcImage;
        VkImageLayout          srcImageLayout;
        VkImage                dstImage;
        VkImageLayout          dstImageLayout;
        uint32_t               regionCount;
        const VkImageCopy2*    pRegions;
    } VkCopyImageInfo2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkCopyImageInfo2
    typedef VkCopyImageInfo2 VkCopyImageInfo2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcImage` is the source image.

- `srcImageLayout` is the current layout of the source image subresource.

- `dstImage` is the destination image.

- `dstImageLayout` is the current layout of the destination image subresource.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkImageCopy2](#VkImageCopy2) structures specifying the regions to copy.

### Valid Usage

- VUID-VkCopyImageInfo2-pRegions-00124\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, as specified by `pRegions` and accessed according to [Copy Image Addressing](#copies-images-addressing)

- VUID-VkCopyImageInfo2-pRegions-12484\
  Each memory location accessed by this command **must** not be accessed by more than one destination region, as specified by `pRegions` and accessed according to [Copy Image Addressing](#copies-images-addressing)

- VUID-VkCopyImageInfo2-srcImage-01995\
  The [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_SRC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkCopyImageInfo2-srcImageLayout-00128\
  `srcImageLayout` **must** specify the layout of the image subresources of `srcImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-VkCopyImageInfo2-srcImageLayout-01917\
  `srcImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-VkCopyImageInfo2-srcImage-09460\
  If `srcImage` and `dstImage` are the same, and any element of `pRegions` contains the `srcSubresource` and `dstSubresource` with matching `mipLevel` and overlapping array layers, then the `srcImageLayout` and `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout)

- VUID-VkCopyImageInfo2-dstImage-01996\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkCopyImageInfo2-dstImageLayout-00133\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-VkCopyImageInfo2-dstImageLayout-01395\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-VkCopyImageInfo2-srcImage-01548\
  If the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` is not a [multi-planar format](formats.md#formats-multiplanar), the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` **must** be [size-compatible](formats.md#formats-size-compatibility)

- VUID-VkCopyImageInfo2-None-01549\
  In a copy to or from a plane of a [multi-planar image](formats.md#formats-multiplanar), the [VkFormat](formats.md#VkFormat) of the image and plane **must** be compatible according to [the description of compatible planes](formats.md#formats-compatible-planes) for the plane being copied

- VUID-VkCopyImageInfo2-srcImage-09247\
  If the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` is a [compressed image format](../appendices/compressedtex.md#compressed_image_formats), the formats **must** have the same texel block extent

- VUID-VkCopyImageInfo2-srcImage-00136\
  The sample count of `srcImage` and `dstImage` **must** match

- VUID-VkCopyImageInfo2-srcOffset-01783\
  The `srcOffset` and `extent` members of each element of `pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-VkCopyImageInfo2-dstOffset-01784\
  The `dstOffset` and `extent` members of each element of `pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-VkCopyImageInfo2-srcImage-01551\
  If neither `srcImage` nor `dstImage` has a [multi-planar format](formats.md#formats-multiplanar) and the [`maintenance8`](features.md#features-maintenance8) feature is not enabled then for each element of `pRegions`, `srcSubresource.aspectMask` and `dstSubresource.aspectMask` **must** match

- VUID-VkCopyImageInfo2-pRegions-12201\
  For each element of `pRegions` where `srcSubresource.aspectMask` and `dstSubresource.aspectMask` each contain at least one of [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), `srcSubresource.aspectMask` and `dstSubresource.aspectMask` **must** match

- VUID-VkCopyImageInfo2-srcSubresource-10214\
  If `srcSubresource.aspectMask` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits), then `dstSubresource.aspectMask` **must** not contain both [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) and [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-VkCopyImageInfo2-dstSubresource-10215\
  If `dstSubresource.aspectMask` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits), then `srcSubresource.aspectMask` **must** not contain both [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) and [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-VkCopyImageInfo2-srcImage-08713\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `srcSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-VkCopyImageInfo2-dstImage-08714\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `dstSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-VkCopyImageInfo2-srcImage-01556\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar) and the `dstImage` does not have a multi-planar image format, then for each element of `pRegions`, `dstSubresource.aspectMask` **must** be [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits)

- VUID-VkCopyImageInfo2-dstImage-01557\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar) and the `srcImage` does not have a multi-planar image format, then for each element of `pRegions`, `srcSubresource.aspectMask` **must** be [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits)

- VUID-VkCopyImageInfo2-srcSubresource-10211\
  If `srcSubresource.aspectMask` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits) and `dstSubresource.aspectMask` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [VkFormat](formats.md#VkFormat) values of `srcImage` and `dstImage` **must** be compatible according to [the list of compatible depth-stencil and color formats](formats.md#formats-compatible-zs-color)

- VUID-VkCopyImageInfo2-srcSubresource-10212\
  If `srcSubresource.aspectMask` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits) and `dstSubresource.aspectMask` is [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits), then the [VkFormat](formats.md#VkFormat) values of `srcImage` and `dstImage` **must** be compatible according to [the list of compatible depth-stencil and color formats](formats.md#formats-compatible-zs-color)

- VUID-VkCopyImageInfo2-apiVersion-07932\
  If the [VK_KHR_maintenance1](../appendices/extensions.md#VK_KHR_maintenance1) extension is not enabled, or [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, and either `srcImage` or `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.baseArrayLayer` and `dstSubresource.baseArrayLayer` **must** both be `0`, and `srcSubresource.layerCount` and `dstSubresource.layerCount` **must** both be `1`

- VUID-VkCopyImageInfo2-srcImage-04443\
  If `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.baseArrayLayer` **must** be `0` and `srcSubresource.layerCount` **must** be `1`

- VUID-VkCopyImageInfo2-dstImage-04444\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `dstSubresource.baseArrayLayer` **must** be `0` and `dstSubresource.layerCount` **must** be `1`

- VUID-VkCopyImageInfo2-aspectMask-00142\
  For each element of `pRegions`, `srcSubresource.aspectMask` **must** specify aspects present in `srcImage`

- VUID-VkCopyImageInfo2-aspectMask-00143\
  For each element of `pRegions`, `dstSubresource.aspectMask` **must** specify aspects present in `dstImage`

- VUID-VkCopyImageInfo2-srcOffset-00144\
  For each element of `pRegions`, `srcOffset.x` and (`extent.width` + `srcOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `srcSubresource` of `srcImage`

- VUID-VkCopyImageInfo2-srcOffset-00145\
  For each element of `pRegions`, `srcOffset.y` and (`extent.height` + `srcOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `srcSubresource` of `srcImage`

- VUID-VkCopyImageInfo2-srcImage-00146\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.y` **must** be `0` and `extent.height` **must** be `1`

- VUID-VkCopyImageInfo2-srcOffset-00147\
  If `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.z` and (`extent.depth` + `srcOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `srcSubresource` of `srcImage`

- VUID-VkCopyImageInfo2-srcImage-01785\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.z` **must** be `0` and `extent.depth` **must** be `1`

- VUID-VkCopyImageInfo2-dstImage-01786\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.z` **must** be `0`

- VUID-VkCopyImageInfo2-srcImage-10907\
  If either the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` is not a [compressed image format](../appendices/compressedtex.md#compressed_image_formats), and `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** be `1`

- VUID-VkCopyImageInfo2-srcImage-01787\
  If `srcImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.z` **must** be `0`

- VUID-VkCopyImageInfo2-dstImage-01788\
  If `dstImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.z` **must** be `0`

- VUID-VkCopyImageInfo2-apiVersion-07933\
  If the [VK_KHR_maintenance1](../appendices/extensions.md#VK_KHR_maintenance1) extension is not enabled, and [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, `srcImage` and `dstImage` **must** have the same [VkImageType](resources.md#VkImageType)

- VUID-VkCopyImageInfo2-apiVersion-08969\
  If the [VK_KHR_maintenance1](../appendices/extensions.md#VK_KHR_maintenance1) extension is not enabled, and [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, `srcImage` or `dstImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** be `1`

- VUID-VkCopyImageInfo2-srcImage-07743\
  If `srcImage` and `dstImage` have a different [VkImageType](resources.md#VkImageType), and the [`maintenance5`](features.md#features-maintenance5) feature is not enabled, one **must** be [VK_IMAGE_TYPE_3D](resources.md#VkImageType) and the other **must** be [VK_IMAGE_TYPE_2D](resources.md#VkImageType)

- VUID-VkCopyImageInfo2-srcImage-08793\
  If `srcImage` and `dstImage` have the same [VkImageType](resources.md#VkImageType), for each element of `pRegions`, if neither of the `layerCount` members of `srcSubresource` or `dstSubresource` are [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the `layerCount` members of `srcSubresource` or `dstSubresource` **must** match

- VUID-VkCopyImageInfo2-srcImage-08794\
  If `srcImage` and `dstImage` have the same [VkImageType](resources.md#VkImageType), and one of the `layerCount` members of `srcSubresource` or `dstSubresource` is [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the other member **must** be either [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS) or equal to the `arrayLayers` member of the [VkImageCreateInfo](resources.md#VkImageCreateInfo) used to create the image minus `baseArrayLayer`

- VUID-VkCopyImageInfo2-srcImage-01790\
  If `srcImage` and `dstImage` are both of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** be `1`

- VUID-VkCopyImageInfo2-srcImage-01791\
  If `srcImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), and `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** equal `srcSubresource.layerCount`

- VUID-VkCopyImageInfo2-dstImage-01792\
  If `dstImage` is of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType), and `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `extent.depth` **must** equal `dstSubresource.layerCount`

- VUID-VkCopyImageInfo2-dstOffset-00150\
  For each element of `pRegions`, `dstOffset.x` and (`extent.width` + `dstOffset.x`), where `extent` is [adjusted for size-compatibility](formats.md#formats-size-compatibility), **must** both be greater than or equal to `0` and less than or equal to the width of the specified `dstSubresource` of `dstImage`

- VUID-VkCopyImageInfo2-dstOffset-00151\
  For each element of `pRegions`, `dstOffset.y` and (`extent.height` + `dstOffset.y`), where `extent` is [adjusted for size-compatibility](formats.md#formats-size-compatibility), **must** both be greater than or equal to `0` and less than or equal to the height of the specified `dstSubresource` of `dstImage`

- VUID-VkCopyImageInfo2-dstImage-00152\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.y` **must** be `0`

- VUID-VkCopyImageInfo2-srcImage-10908\
  If either the [VkFormat](formats.md#VkFormat) of each of `srcImage` and `dstImage` is not a [compressed image format](../appendices/compressedtex.md#compressed_image_formats), and `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `extent.height` **must** be `1`, where `extent` is [adjusted for size-compatibility](formats.md#formats-size-compatibility)

- VUID-VkCopyImageInfo2-dstOffset-00153\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.z` and (`extent.depth` + `dstOffset.z`), where `extent` is [adjusted for size-compatibility](formats.md#formats-size-compatibility), **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `dstSubresource` of `dstImage`

- VUID-VkCopyImageInfo2-pRegions-07278\
  For each element of `pRegions`, `srcOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageInfo2-pRegions-07279\
  For each element of `pRegions`, `srcOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageInfo2-pRegions-07280\
  For each element of `pRegions`, `srcOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageInfo2-pRegions-07281\
  For each element of `pRegions`, `dstOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageInfo2-pRegions-07282\
  For each element of `pRegions`, `dstOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageInfo2-pRegions-07283\
  For each element of `pRegions`, `dstOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageInfo2-srcImage-01728\
  For each element of `pRegions`, if the sum of `srcOffset.x` and `extent.width` does not equal the width of the subresource specified by `srcSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageInfo2-srcImage-01729\
  For each element of `pRegions`, if the sum of `srcOffset.y` and `extent.height` does not equal the height of the subresource specified by `srcSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageInfo2-srcImage-01730\
  For each element of `pRegions`, if the sum of `srcOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageInfo2-aspect-06662\
  If the `aspect` member of any element of `pRegions` includes any flag other than [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits) or `srcImage` was not created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageInfo2-aspect-06663\
  If the `aspect` member of any element of `pRegions` includes any flag other than [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits) or `dstImage` was not created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageInfo2-aspect-06664\
  If the `aspect` member of any element of `pRegions` includes [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), and `srcImage` was created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageInfo2-aspect-06665\
  If the `aspect` member of any element of `pRegions` includes [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), and `dstImage` was created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

<!-- -->

- VUID-VkCopyImageInfo2-srcImage-07966\
  If `srcImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyImageInfo2-srcSubresource-07967\
  The `srcSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkCopyImageInfo2-srcSubresource-07968\
  If `srcSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `srcSubresource.baseArrayLayer` + `srcSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkCopyImageInfo2-srcImage-07969\
  `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-VkCopyImageInfo2-dstImage-07966\
  If `dstImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyImageInfo2-dstSubresource-07967\
  The `dstSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyImageInfo2-dstSubresource-07968\
  If `dstSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `dstSubresource.baseArrayLayer` + `dstSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyImageInfo2-dstImage-07969\
  `dstImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

### Valid Usage (Implicit)

- VUID-VkCopyImageInfo2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_IMAGE_INFO_2](fundamentals.md#VkStructureType)

- VUID-VkCopyImageInfo2-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyImageInfo2-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyImageInfo2-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkCopyImageInfo2-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyImageInfo2-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkCopyImageInfo2-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkImageCopy2](#VkImageCopy2) structures

- VUID-VkCopyImageInfo2-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-VkCopyImageInfo2-commonparent\
  Both of `dstImage`, and `srcImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

The `VkImageCopy2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkImageCopy2 {
        VkStructureType             sType;
        const void*                 pNext;
        VkImageSubresourceLayers    srcSubresource;
        VkOffset3D                  srcOffset;
        VkImageSubresourceLayers    dstSubresource;
        VkOffset3D                  dstOffset;
        VkExtent3D                  extent;
    } VkImageCopy2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkImageCopy2
    typedef VkImageCopy2 VkImageCopy2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcSubresource` and `dstSubresource` are [VkImageSubresourceLayers](#VkImageSubresourceLayers) structures specifying the image subresources of the images used for the source and destination image data, respectively.

- `srcOffset` and `dstOffset` select the initial `x`, `y`, and `z` offsets in texels of the sub-regions of the source and destination image data.

- `extent` is the size in texels of the image to copy in `width`, `height` and `depth`.

### Valid Usage

- VUID-VkImageCopy2-apiVersion-07940\
  If the [VK_KHR_sampler_ycbcr_conversion](../appendices/extensions.md#VK_KHR_sampler_ycbcr_conversion) extension is not enabled, and [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, the `aspectMask` member of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageCopy2-apiVersion-07941\
  If the [VK_KHR_maintenance1](../appendices/extensions.md#VK_KHR_maintenance1) extension is not enabled, and [VkPhysicalDeviceProperties](devsandqueues.md#VkPhysicalDeviceProperties)::`apiVersion` is less than Vulkan 1.1, the `layerCount` member of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageCopy2-extent-06668\
  `extent.width` **must** not be 0

- VUID-VkImageCopy2-extent-06669\
  `extent.height` **must** not be 0

- VUID-VkImageCopy2-extent-06670\
  `extent.depth` **must** not be 0

### Valid Usage (Implicit)

- VUID-VkImageCopy2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_IMAGE_COPY_2](fundamentals.md#VkStructureType)

- VUID-VkImageCopy2-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkImageCopy2-srcSubresource-parameter\
  `srcSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

- VUID-VkImageCopy2-dstSubresource-parameter\
  `dstSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

## Copying Data Between Memory Ranges and Images {#copies-memory-ranges-images}

To copy data from an image to memory ranges, call:

    // Provided by VK_KHR_device_address_commands
    void vkCmdCopyMemoryToImageKHR(
        VkCommandBuffer                             commandBuffer,
        const VkCopyDeviceMemoryImageInfoKHR*       pCopyMemoryInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyMemoryInfo` is a pointer to a [VkCopyDeviceMemoryImageInfoKHR](#VkCopyDeviceMemoryImageInfoKHR) structure describing the copies to perform.

### Valid Usage

- VUID-vkCmdCopyMemoryToImageKHR-commandBuffer-13102\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, the `addressCopyFlags` member of all elements of `pCopyMemoryInfo->pRegions` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-vkCmdCopyMemoryToImageKHR-commandBuffer-13103\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `pCopyMemoryInfo->image` **must** not have been created with [VK_IMAGE_CREATE_PROTECTED_BIT](resources.md#VkImageCreateFlagBits)

- VUID-vkCmdCopyMemoryToImageKHR-commandBuffer-13104\
  If the [`maintenance11`](features.md#features-maintenance11) feature is not enabled, and the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) or [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), the `addressRange.pname`:address member of any element of `pCopyMemoryInfo->pRegions` **must** be a multiple of 4

- VUID-vkCmdCopyMemoryToImageKHR-imageOffset-13105\
  The `imageOffset` and `imageExtent` members of each element of `pCopyMemoryInfo->pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-vkCmdCopyMemoryToImageKHR-commandBuffer-13106\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), for each element of `pCopyMemoryInfo->pRegions`, the `aspectMask` member of `imageSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

<!-- -->

- VUID-vkCmdCopyMemoryToImageKHR-imageLayout-13019\
  The `imageLayout` member of each element of `pCopyMemoryInfo->pRegions` **must** be [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout)

- VUID-vkCmdCopyMemoryToImageKHR-pCopyMemoryInfo-13020\
  `pCopyMemoryInfo->image` **must** have been created with [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits)

- VUID-vkCmdCopyMemoryToImageKHR-commandBuffer-13021\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `pCopyMemoryInfo->image` **must** have been created with [VK_IMAGE_CREATE_PROTECTED_BIT](resources.md#VkImageCreateFlagBits)

- VUID-vkCmdCopyMemoryToImageKHR-None-13022\
  If [VK_EXT_depth_range_unrestricted](../appendices/extensions.md#VK_EXT_depth_range_unrestricted) is not enabled, for each element of `pCopyMemoryInfo->pRegions` whose `imageSubresource` contains a depth aspect, each data element in its `addressRange` **must** be in the range \[0,1\]

- VUID-vkCmdCopyMemoryToImageKHR-addressRange-13128\
  At least one buffer containing the total address range specified by the `addressRange` member of each element of `pCopyMemoryInfo->pRegions` **must** have been created with [VK_BUFFER_USAGE_TRANSFER_SRC_BIT](resources.md#VkBufferUsageFlagBits)

### Valid Usage (Implicit)

- VUID-vkCmdCopyMemoryToImageKHR-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyMemoryToImageKHR-pCopyMemoryInfo-parameter\
  If `pCopyMemoryInfo` is not `NULL`, `pCopyMemoryInfo` **must** be a valid pointer to a valid [VkCopyDeviceMemoryImageInfoKHR](#VkCopyDeviceMemoryImageInfoKHR) structure

- VUID-vkCmdCopyMemoryToImageKHR-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyMemoryToImageKHR-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyMemoryToImageKHR-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyMemoryToImageKHR-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyMemoryToImageKHR-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_TRANSFER_BIT                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyMemoryToImageKHR is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To copy data from an image to memory ranges, call:

    // Provided by VK_KHR_device_address_commands
    void vkCmdCopyImageToMemoryKHR(
        VkCommandBuffer                             commandBuffer,
        const VkCopyDeviceMemoryImageInfoKHR*       pCopyMemoryInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyMemoryInfo` is a pointer to a [VkCopyDeviceMemoryImageInfoKHR](#VkCopyDeviceMemoryImageInfoKHR) structure describing the copies to perform.

### Valid Usage

- VUID-vkCmdCopyImageToMemoryKHR-commandBuffer-13102\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, the `addressCopyFlags` member of all elements of `pCopyMemoryInfo->pRegions` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-vkCmdCopyImageToMemoryKHR-commandBuffer-13103\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `pCopyMemoryInfo->image` **must** not have been created with [VK_IMAGE_CREATE_PROTECTED_BIT](resources.md#VkImageCreateFlagBits)

- VUID-vkCmdCopyImageToMemoryKHR-commandBuffer-13104\
  If the [`maintenance11`](features.md#features-maintenance11) feature is not enabled, and the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) or [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), the `addressRange.pname`:address member of any element of `pCopyMemoryInfo->pRegions` **must** be a multiple of 4

- VUID-vkCmdCopyImageToMemoryKHR-imageOffset-13105\
  The `imageOffset` and `imageExtent` members of each element of `pCopyMemoryInfo->pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-vkCmdCopyImageToMemoryKHR-commandBuffer-13106\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), for each element of `pCopyMemoryInfo->pRegions`, the `aspectMask` member of `imageSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

<!-- -->

- VUID-vkCmdCopyImageToMemoryKHR-imageLayout-13023\
  The `imageLayout` member of each element of `pCopyMemoryInfo->pRegions` **must** be [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL](resources.md#VkImageLayout)

- VUID-vkCmdCopyImageToMemoryKHR-pCopyMemoryInfo-13024\
  `pCopyMemoryInfo->image` **must** have been created with [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits)

- VUID-vkCmdCopyImageToMemoryKHR-commandBuffer-13025\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, the `addressFlags` member of all elements of `pCopyMemoryInfo->pRegions` **must** include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-vkCmdCopyImageToMemoryKHR-addressRange-13129\
  At least one buffer containing the total address range specified by the `addressRange` member of each element of `pCopyMemoryInfo->pRegions` **must** have been created with [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits)

### Valid Usage (Implicit)

- VUID-vkCmdCopyImageToMemoryKHR-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyImageToMemoryKHR-pCopyMemoryInfo-parameter\
  If `pCopyMemoryInfo` is not `NULL`, `pCopyMemoryInfo` **must** be a valid pointer to a valid [VkCopyDeviceMemoryImageInfoKHR](#VkCopyDeviceMemoryImageInfoKHR) structure

- VUID-vkCmdCopyImageToMemoryKHR-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyImageToMemoryKHR-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyImageToMemoryKHR-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyImageToMemoryKHR-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyImageToMemoryKHR-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_TRANSFER_BIT                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyImageToMemoryKHR is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkCopyDeviceMemoryImageInfoKHR` structure is defined as:

    // Provided by VK_KHR_device_address_commands
    typedef struct VkCopyDeviceMemoryImageInfoKHR {
        VkStructureType                      sType;
        const void*                          pNext;
        VkImage                              image;
        uint32_t                             regionCount;
        const VkDeviceMemoryImageCopyKHR*    pRegions;
    } VkCopyDeviceMemoryImageInfoKHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `image` is the base image accessed by the copy command.

- `regionCount` is the number of copies to be performed.

- `pRegions` is a pointer to an array of [VkDeviceMemoryImageCopyKHR](#VkDeviceMemoryImageCopyKHR) structures describing individual copy operations between an image and a memory range.

### Valid Usage

- VUID-VkCopyDeviceMemoryImageInfoKHR-addressRange-13027\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, as specified in `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyDeviceMemoryImageInfoKHR-pRegions-12473\
  Each memory location accessed by this command **must** not be accessed by more than one destination region, as specified by `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageLayout-13028\
  The `imageLayout` member of each element of `pRegions` **must** specify the layout of the image subresource specified for that element of `pRegions` at the time this command is executed on a [VkDevice](devsandqueues.md#VkDevice)

<!-- -->

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07966\
  If `image` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageSubresource-07967\
  The `imageSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `image` was created

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageSubresource-07968\
  If `imageSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `imageSubresource.baseArrayLayer` + `imageSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `image` was created

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07969\
  `image` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07973\
  `image` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

<!-- -->

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07979\
  If `image` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.y` **must** be `0` and `imageExtent.height` **must** be `1`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageOffset-09104\
  For each element of `pRegions`, `imageOffset.z` and (`imageExtent.depth` + `imageOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `imageSubresource` of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07980\
  If `image` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.z` **must** be `0` and `imageExtent.depth` **must** be `1`

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07274\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageOffset-10051\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.x` does not equal the width of the subresource specified by `imageSubresource`, `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07275\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageOffset-10052\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.y` does not equal the height of the subresource specified by `imageSubresource`, `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07276\
  For each element of `pRegions`, `imageOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-00207\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.x` and `extent.width` does not equal the width of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageOffset-10053\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageOffset-10054\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageOffset-10055\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.x` and `extent.height` does not equal the width of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-00208\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.y` and `extent.height` does not equal the height of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageOffset-10056\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.y` and `extent.width` does not equal the height of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageOffset-10057\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageOffset-10058\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-00209\
  For each element of `pRegions`, if the sum of `imageOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-imageSubresource-09105\
  For each element of `pRegions`, `imageSubresource.aspectMask` **must** specify aspects present in `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07981\
  If `image` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `imageSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-07983\
  If `image` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each element of `pRegions`, `imageSubresource.baseArrayLayer` **must** be `0` and `imageSubresource.layerCount` **must** be `1`

<!-- -->

- VUID-VkCopyDeviceMemoryImageInfoKHR-addressRowLength-09106\
  For each element of `pRegions`, `addressRowLength` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-addressImageHeight-09107\
  For each element of `pRegions`, `addressImageHeight` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-addressRowLength-09108\
  For each element of `pRegions`, `addressRowLength` divided by the [texel block extent width](formats.md#formats-compatibility-classes) and then multiplied by the texel block size of `image` **must** be less than or equal to 2^31^-1

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-13029\
  If `image` does not have either a depth/stencil format or a [multi-planar format](formats.md#formats-requiring-sampler-ycbcr-conversion), then for each element of `pRegions`, `addressRange.address` **must** be a multiple of the [texel block size](formats.md#formats-compatibility-classes)

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-13030\
  If `image` has a [multi-planar format](formats.md#formats-requiring-sampler-ycbcr-conversion), then for each element of `pRegions`, `addressRange.address` **must** be a multiple of the element size of the compatible format for the format and the `aspectMask` of the `imageSubresource` as defined in [Compatible Formats of Planes of Multi-Planar Formats](formats.md#formats-compatible-planes)

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-13031\
  If `image` has a depth/stencil format, the `addressRange.address` member of any element of `pRegions` **must** be a multiple of `4`

- VUID-VkCopyDeviceMemoryImageInfoKHR-pRegions-13032\
  The image region specified by each element of `pRegions` that does not contain [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain **must** be contained within the specified `imageSubresource` of `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-pRegions-13033\
  If the image region specified by each element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, the [rotated image region](#copies-buffers-images-rotation-addressing) **must** be contained within `image`

- VUID-VkCopyDeviceMemoryImageInfoKHR-pRegions-13034\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `image` **must** have a 1x1x1 [texel block extent](formats.md#formats-compatibility-classes)

- VUID-VkCopyDeviceMemoryImageInfoKHR-pRegions-13035\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `image` **must** be of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType)

- VUID-VkCopyDeviceMemoryImageInfoKHR-pRegions-13036\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `image` **must** not have a [multi-planar format](formats.md#formats-requiring-sampler-ycbcr-conversion)

### Valid Usage (Implicit)

- VUID-VkCopyDeviceMemoryImageInfoKHR-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_DEVICE_MEMORY_IMAGE_INFO_KHR](fundamentals.md#VkStructureType)

- VUID-VkCopyDeviceMemoryImageInfoKHR-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyDeviceMemoryImageInfoKHR-image-parameter\
  `image` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyDeviceMemoryImageInfoKHR-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkDeviceMemoryImageCopyKHR](#VkDeviceMemoryImageCopyKHR) structures

- VUID-VkCopyDeviceMemoryImageInfoKHR-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

The `VkDeviceMemoryImageCopyKHR` structure is defined as:

    // Provided by VK_KHR_device_address_commands
    typedef struct VkDeviceMemoryImageCopyKHR {
        VkStructureType             sType;
        const void*                 pNext;
        VkDeviceAddressRangeKHR     addressRange;
        VkAddressCommandFlagsKHR    addressFlags;
        uint32_t                    addressRowLength;
        uint32_t                    addressImageHeight;
        VkImageSubresourceLayers    imageSubresource;
        VkImageLayout               imageLayout;
        VkOffset3D                  imageOffset;
        VkExtent3D                  imageExtent;
    } VkDeviceMemoryImageCopyKHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `addressRange` is a [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) structure defining the address range accessed by the copy operation.

- `addressFlags` is a [VkAddressCommandFlagsKHR](fundamentals.md#VkAddressCommandFlagsKHR) value defining the copy flags for the source address range.

- `addressRowLength` specifies the total number of texels in the address range representing a row of texels in the x dimension. Each new row of pixels in the copy will be read at an offset increment by this number of texels.

- `addressImageHeight` specifies the total number of rows of texels in the address range representing a 2D slice of texels in the x and y dimensions. Each new 2D slice of pixels in the copy will be read at an offset increment by this number of rows of texels.

- `imageSubresource` is a [VkImageSubresourceLayers](#VkImageSubresourceLayers) used to specify the specific image subresources of the image used for the source or destination image data.

- `imageLayout` is the [VkImageLayout](resources.md#VkImageLayout) of the image subresource accessed by this copy.

- `imageOffset` selects the initial `x`, `y`, `z` offsets in texels of the sub-region of the source or destination image data.

- `imageExtent` is the size in texels of the image to copy in `width`, `height` and `depth`.

This structure defines a copy operation where `srcRange.size` bytes will be copied from `srcRange.address` to `dstRange.address`.

### Valid Usage

- VUID-VkDeviceMemoryImageCopyKHR-addressRange-13097\
  If the range specified by `addressRange` is not bound completely to memory when accessed, `addressFlags` **must** not include [VK_ADDRESS_COMMAND_FULLY_BOUND_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryImageCopyKHR-addressRange-13098\
  If the buffer from which the range specified by `addressRange` was queried was created with [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `addressFlags` **must** include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryImageCopyKHR-addressRange-13099\
  If the buffer from which the range specified by `addressRange` was queried was created without [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `addressFlags` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryImageCopyKHR-addressFlags-13100\
  `addressFlags` **must** not include both [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryImageCopyKHR-addressRange-13122\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `addressRange`, was created with [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `addressFlags` **must** include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryImageCopyKHR-addressRange-13123\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `addressRange`, was created without [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `addressFlags` **must** not include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryImageCopyKHR-addressFlags-13101\
  `addressFlags` **must** not include both [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryImageCopyKHR-addressRange-13124\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `addressRange`, was created with [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `addressFlags` **must** include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryImageCopyKHR-addressRange-13125\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `addressRange`, was created without [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `addressFlags` **must** not include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkDeviceMemoryImageCopyKHR-size-13037\
  The `size` member of `addressRange` **must** be large enough to contain all address locations that are accessed by this copy according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

<!-- -->

- VUID-VkDeviceMemoryImageCopyKHR-addressRowLength-09101\
  `addressRowLength` **must** be `0`, or greater than or equal to the `width` member of `imageExtent`

- VUID-VkDeviceMemoryImageCopyKHR-addressImageHeight-09102\
  `addressImageHeight` **must** be `0`, or greater than or equal to the `height` member of `imageExtent`

- VUID-VkDeviceMemoryImageCopyKHR-aspectMask-09103\
  The `aspectMask` member of `imageSubresource` **must** only have a single bit set

- VUID-VkDeviceMemoryImageCopyKHR-imageExtent-06659\
  `imageExtent.width` **must** not be 0

- VUID-VkDeviceMemoryImageCopyKHR-imageExtent-06660\
  `imageExtent.height` **must** not be 0

- VUID-VkDeviceMemoryImageCopyKHR-imageExtent-06661\
  `imageExtent.depth` **must** not be 0

### Valid Usage (Implicit)

- VUID-VkDeviceMemoryImageCopyKHR-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_DEVICE_MEMORY_IMAGE_COPY_KHR](fundamentals.md#VkStructureType)

- VUID-VkDeviceMemoryImageCopyKHR-pNext-pNext\
  `pNext` **must** be `NULL` or a pointer to a valid instance of [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)

- VUID-VkDeviceMemoryImageCopyKHR-sType-unique\
  The `sType` value of each structure in the `pNext` chain **must** be unique

- VUID-VkDeviceMemoryImageCopyKHR-addressFlags-parameter\
  If `addressFlags` is not `0`, `addressFlags` **must** be a valid combination of [VkAddressCommandFlagBitsKHR](fundamentals.md#VkAddressCommandFlagBitsKHR) values

- VUID-VkDeviceMemoryImageCopyKHR-imageSubresource-parameter\
  `imageSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

- VUID-VkDeviceMemoryImageCopyKHR-imageLayout-parameter\
  `imageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

## Copying Data Between Buffers and Images {#copies-buffers-images}

Data **can** be copied between buffers and images, enabling applications to load and store data between images and application-defined offsets in buffer memory.

When copying between an address or a buffer and an image, texels in the image and bytes in memory are accessed as follows.

Texels at each coordinate (x,y,z,layer) in an image subresource are accessed, where:

: x is in the range \[`imageOffset.x`, `imageOffset.x` + `imageExtent.width`),

: y is in the range \[`imageOffset.y`, `imageOffset.y` + `imageExtent.height`),

: z is in the range \[`imageOffset.z`, `imageOffset.z` + `imageExtent.depth`),

: layer is in the range \[`imageSubresource.baseArrayLayer`, `imageSubresource.baseArrayLayer` + `imageSubresource.layerCount`)

For each (x,y,z,layer) coordinate in the image, bytes in memory are accessed at offsets in the range \[texelOffset, texelOffset + blockSize), where:

: texelOffset = baseAddress + (⌊(x - imageOffset.x) / blockWidth⌋ × blockSize) + (⌊(y - imageOffset.y) / blockHeight⌋ × rowExtent) + (⌊(z - imageOffset.z) / blockDepth⌋ × sliceExtent) + ((layer - `imageSubresource.baseArrayLayer`) × layerExtent)

: rowExtent = ⌈ max(`bufferRowLength`, `imageExtent.width`) / blockWidth ⌉ × blockSize

: sliceExtent = ⌈ max(`bufferImageHeight`, `imageExtent.height`) / blockHeight ⌉ × rowExtent

: layerExtent = ⌈ `imageExtent.depth` / blockDepth ⌉ × sliceExtent

and where blockSize, blockWidth, blockHeight, and blockDepth are the [texel block size and extents](formats.md#formats-compatibility-classes) of the image's format, and baseAddress is either the supplied address for the copy, or the address of the buffer plus any supplied `bufferOffset` value.

### Image Rotation Addressing {#copies-buffers-images-rotation-addressing}

If a rotation is specified by [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM), the 2D region of the image being addressed is rotated around the offset, and texels at each coordinate (x\',y\',z\',layer) are accessed in the image subresource instead, where:

- If [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) is specified, no rotation is performed:

  : x\' is in the same range as x

  : y\' is in the same range as y

- If [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) is specified:

  : x\' is in the range \[`imageOffset.x` - `imageExtent.height`, `imageOffset.x`)

  : y\' is in the range \[`imageOffset.y`, `imageOffset.y` + `imageExtent.width`)

- If [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) is specified:

  : x\' is in the range \[`imageOffset.x` - `imageExtent.width`, `imageOffset.x`)

  : y\' is in the range \[`imageOffset.y` - `imageExtent.height`, `imageOffset.y`)

- If [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) is specified:

  : x\' is in the range \[`imageOffset.x`, `imageOffset.x` + `imageExtent.height`)

  : y\' is in the range \[`imageOffset.y` - `imageExtent.width`, `imageOffset.y`)

Buffer addressing calculations are unaffected by this rotation.

When copying between a buffer and the depth or stencil aspect of an image, data in the buffer is assumed to be laid out as separate planes rather than interleaved. Addressing calculations are thus performed for a different format than the base image, according to the aspect, as described in the following table:

  Base Format                                            Depth Aspect Format                                    Stencil Aspect Format
  ------------------------------------------------------ ------------------------------------------------------ ------------------------------------------
  [VK_FORMAT_D16_UNORM](formats.md#VkFormat)             [VK_FORMAT_D16_UNORM](formats.md#VkFormat)             \-
  [VK_FORMAT_X8_D24_UNORM_PACK32](formats.md#VkFormat)   [VK_FORMAT_X8_D24_UNORM_PACK32](formats.md#VkFormat)   \-
  [VK_FORMAT_D32_SFLOAT](formats.md#VkFormat)            [VK_FORMAT_D32_SFLOAT](formats.md#VkFormat)            \-
  [VK_FORMAT_S8_UINT](formats.md#VkFormat)               \-                                                     [VK_FORMAT_S8_UINT](formats.md#VkFormat)
  [VK_FORMAT_D16_UNORM_S8_UINT](formats.md#VkFormat)     [VK_FORMAT_D16_UNORM](formats.md#VkFormat)             [VK_FORMAT_S8_UINT](formats.md#VkFormat)
  [VK_FORMAT_D24_UNORM_S8_UINT](formats.md#VkFormat)     [VK_FORMAT_X8_D24_UNORM_PACK32](formats.md#VkFormat)   [VK_FORMAT_S8_UINT](formats.md#VkFormat)
  [VK_FORMAT_D32_SFLOAT_S8_UINT](formats.md#VkFormat)    [VK_FORMAT_D32_SFLOAT](formats.md#VkFormat)            [VK_FORMAT_S8_UINT](formats.md#VkFormat)

  : Table 1. Depth/Stencil Aspect Copy

When copying between a buffer and any plane of a [multi-planar image](formats.md#formats-multiplanar), addressing calculations are performed using the [compatible format for that plane](formats.md#formats-compatible-planes), rather than the format of the multi-planar image.

Each texel block is copied from one resource to the other according to the above addressing equations.

The memory locations accessed by a buffer and image overlap if they [alias each other](resources.md#resources-memory-aliasing), the `imageSubresource` overlaps the aliased range, and either: \* their contents are not interpreted in consistent ways, or \* their accessed regions defined above overlap, where the memory locations accessed by the texels of a [linear image](../appendices/glossary.md#glossary-linear-resource) are according to its [VkSubresourceLayout](resources.md#VkSubresourceLayout)

The memory locations of an image overlap if those two ranges share any of the same texel coordinates in the same image aspects.

To copy data from a buffer object to an image object, call:

    // Provided by VK_VERSION_1_0
    void vkCmdCopyBufferToImage(
        VkCommandBuffer                             commandBuffer,
        VkBuffer                                    srcBuffer,
        VkImage                                     dstImage,
        VkImageLayout                               dstImageLayout,
        uint32_t                                    regionCount,
        const VkBufferImageCopy*                    pRegions);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `srcBuffer` is the source buffer.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the copy.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkBufferImageCopy](#VkBufferImageCopy) structures specifying the regions to copy.

Each source region specified by `pRegions` is copied from the source buffer to the destination region of the destination image according to the [addressing calculations](#copies-buffers-images-addressing) for each resource. If any region accesses a depth aspect in `dstImage` and the [`VK_EXT_depth_range_unrestricted`](../appendices/extensions.md#VK_EXT_depth_range_unrestricted) extension is not enabled, values copied from `srcBuffer` outside of the range \[0,1\] will be written as [poison](fundamentals.md#fundamentals-poison) to the destination image.

Copy regions for the image **must** be aligned to a multiple of the texel block extent in each dimension, except at the edges of the image, where region extents **must** match the edge of the image.

#### Valid Usage

- VUID-vkCmdCopyBufferToImage-dstImage-07966\
  If `dstImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdCopyBufferToImage-imageSubresource-07967\
  The `imageSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdCopyBufferToImage-imageSubresource-07968\
  If `imageSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `imageSubresource.baseArrayLayer` + `imageSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdCopyBufferToImage-dstImage-07969\
  `dstImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-vkCmdCopyBufferToImage-imageSubresource-07971\
  For each element of `pRegions`, `imageOffset.x` and (`imageExtent.width` + `imageOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `imageSubresource` of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageSubresource-07972\
  For each element of `pRegions`, `imageOffset.y` and (`imageExtent.height` + `imageOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `imageSubresource` of `dstImage`

<!-- -->

- VUID-vkCmdCopyBufferToImage-dstImage-07973\
  `dstImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

<!-- -->

- VUID-vkCmdCopyBufferToImage-commandBuffer-01828\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcBuffer` **must** not be a protected buffer

- VUID-vkCmdCopyBufferToImage-commandBuffer-01829\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be a protected image

- VUID-vkCmdCopyBufferToImage-commandBuffer-01830\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be an unprotected image

- VUID-vkCmdCopyBufferToImage-commandBuffer-07737\
  If the [`maintenance11`](features.md#features-maintenance11) feature is not enabled, and the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) or [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), the `bufferOffset` member of any element of `pRegions` **must** be a multiple of `4`

- VUID-vkCmdCopyBufferToImage-imageOffset-07738\
  The `imageOffset` and `imageExtent` members of each element of `pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-vkCmdCopyBufferToImage-commandBuffer-07739\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), and the [`maintenance10`](features.md#features-maintenance10) feature is not enabled, for each element of `pRegions`, the `aspectMask` member of `imageSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyBufferToImage-commandBuffer-11778\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyBufferToImage-commandBuffer-11779\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyBufferToImage-commandBuffer-11780\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyBufferToImage-commandBuffer-11781\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

<!-- -->

- VUID-vkCmdCopyBufferToImage-pRegions-00171\
  `srcBuffer` **must** be large enough to contain all buffer locations that are accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing), for each element of `pRegions`

- VUID-vkCmdCopyBufferToImage-pRegions-00173\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, as specified in `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-vkCmdCopyBufferToImage-pRegions-12483\
  Each memory location accessed by this command **must** not be accessed by more than one destination region, as specified by `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-vkCmdCopyBufferToImage-srcBuffer-00174\
  `srcBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_SRC_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdCopyBufferToImage-dstImage-01997\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdCopyBufferToImage-srcBuffer-00176\
  If `srcBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdCopyBufferToImage-dstImage-00177\
  `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdCopyBufferToImage-dstImageLayout-00180\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-vkCmdCopyBufferToImage-dstImageLayout-01396\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-vkCmdCopyBufferToImage-pRegions-07931\
  If [VK_EXT_depth_range_unrestricted](../appendices/extensions.md#VK_EXT_depth_range_unrestricted) is not enabled, for each element of `pRegions` whose `imageSubresource` contains a depth aspect, the data in `srcBuffer` **must** be in the range \[0,1\]

<!-- -->

- VUID-vkCmdCopyBufferToImage-dstImage-07979\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.y` **must** be `0` and `imageExtent.height` **must** be `1`

- VUID-vkCmdCopyBufferToImage-imageOffset-09104\
  For each element of `pRegions`, `imageOffset.z` and (`imageExtent.depth` + `imageOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `imageSubresource` of `dstImage`

- VUID-vkCmdCopyBufferToImage-dstImage-07980\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.z` **must** be `0` and `imageExtent.depth` **must** be `1`

- VUID-vkCmdCopyBufferToImage-dstImage-07274\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageOffset-10051\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.x` does not equal the width of the subresource specified by `imageSubresource`, `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-dstImage-07275\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageOffset-10052\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.y` does not equal the height of the subresource specified by `imageSubresource`, `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-dstImage-07276\
  For each element of `pRegions`, `imageOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-dstImage-00207\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.x` and `extent.width` does not equal the width of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageOffset-10053\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageOffset-10054\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageOffset-10055\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.x` and `extent.height` does not equal the width of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-dstImage-00208\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.y` and `extent.height` does not equal the height of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageOffset-10056\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.y` and `extent.width` does not equal the height of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageOffset-10057\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageOffset-10058\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-dstImage-00209\
  For each element of `pRegions`, if the sum of `imageOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-imageSubresource-09105\
  For each element of `pRegions`, `imageSubresource.aspectMask` **must** specify aspects present in `dstImage`

- VUID-vkCmdCopyBufferToImage-dstImage-07981\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `imageSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-vkCmdCopyBufferToImage-dstImage-07983\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each element of `pRegions`, `imageSubresource.baseArrayLayer` **must** be `0` and `imageSubresource.layerCount` **must** be `1`

<!-- -->

- VUID-vkCmdCopyBufferToImage-bufferRowLength-09106\
  For each element of `pRegions`, `bufferRowLength` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-bufferImageHeight-09107\
  For each element of `pRegions`, `bufferImageHeight` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyBufferToImage-bufferRowLength-09108\
  For each element of `pRegions`, `bufferRowLength` divided by the [texel block extent width](formats.md#formats-compatibility-classes) and then multiplied by the texel block size of `dstImage` **must** be less than or equal to 2^31^-1

<!-- -->

- VUID-vkCmdCopyBufferToImage-dstImage-07975\
  If `dstImage` does not have either a depth/stencil format or a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `bufferOffset` **must** be a multiple of the [texel block size](formats.md#formats-compatibility-classes)

- VUID-vkCmdCopyBufferToImage-dstImage-07976\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `bufferOffset` **must** be a multiple of the element size of the compatible format for the format and the `aspectMask` of the `imageSubresource` as defined in [Compatible Formats of Planes of Multi-Planar Formats](formats.md#formats-compatible-planes)

- VUID-vkCmdCopyBufferToImage-dstImage-07978\
  If `dstImage` has a depth/stencil format, the `bufferOffset` member of any element of `pRegions` **must** be a multiple of `4`

#### Valid Usage (Implicit)

- VUID-vkCmdCopyBufferToImage-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyBufferToImage-srcBuffer-parameter\
  `srcBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdCopyBufferToImage-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-vkCmdCopyBufferToImage-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdCopyBufferToImage-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkBufferImageCopy](#VkBufferImageCopy) structures

- VUID-vkCmdCopyBufferToImage-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyBufferToImage-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyBufferToImage-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyBufferToImage-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyBufferToImage-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdCopyBufferToImage-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-vkCmdCopyBufferToImage-commonparent\
  Each of `commandBuffer`, `dstImage`, and `srcBuffer` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

#### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

#### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

#### Conditional Rendering

vkCmdCopyBufferToImage is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To copy data from an image object to a buffer object, call:

    // Provided by VK_VERSION_1_0
    void vkCmdCopyImageToBuffer(
        VkCommandBuffer                             commandBuffer,
        VkImage                                     srcImage,
        VkImageLayout                               srcImageLayout,
        VkBuffer                                    dstBuffer,
        uint32_t                                    regionCount,
        const VkBufferImageCopy*                    pRegions);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `srcImage` is the source image.

- `srcImageLayout` is the layout of the source image subresources for the copy.

- `dstBuffer` is the destination buffer.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkBufferImageCopy](#VkBufferImageCopy) structures specifying the regions to copy.

Each source region specified by `pRegions` is copied from the source image to the destination region of the destination buffer according to the [addressing calculations](#copies-buffers-images-addressing) for each resource.

Copy regions for the image **must** be aligned to a multiple of the texel block extent in each dimension, except at the edges of the image, where region extents **must** match the edge of the image.

#### Valid Usage

- VUID-vkCmdCopyImageToBuffer-srcImage-07966\
  If `srcImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdCopyImageToBuffer-imageSubresource-07967\
  The `imageSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-vkCmdCopyImageToBuffer-imageSubresource-07968\
  If `imageSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `imageSubresource.baseArrayLayer` + `imageSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-vkCmdCopyImageToBuffer-srcImage-07969\
  `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-vkCmdCopyImageToBuffer-imageSubresource-07971\
  For each element of `pRegions`, `imageOffset.x` and (`imageExtent.width` + `imageOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `imageSubresource` of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageSubresource-07972\
  For each element of `pRegions`, `imageOffset.y` and (`imageExtent.height` + `imageOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `imageSubresource` of `srcImage`

<!-- -->

- VUID-vkCmdCopyImageToBuffer-srcImage-07973\
  `srcImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

<!-- -->

- VUID-vkCmdCopyImageToBuffer-commandBuffer-01831\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcImage` **must** not be a protected image

- VUID-vkCmdCopyImageToBuffer-commandBuffer-01832\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstBuffer` **must** not be a protected buffer

- VUID-vkCmdCopyImageToBuffer-commandBuffer-01833\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstBuffer` **must** not be an unprotected buffer

- VUID-vkCmdCopyImageToBuffer-commandBuffer-07746\
  If the [`maintenance11`](features.md#features-maintenance11) feature is not enabled, and the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) or [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), the `bufferOffset` member of any element of `pRegions` **must** be a multiple of `4`

- VUID-vkCmdCopyImageToBuffer-imageOffset-07747\
  The `imageOffset` and `imageExtent` members of each element of `pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-vkCmdCopyImageToBuffer-commandBuffer-10216\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), and the [`maintenance10`](features.md#features-maintenance10) feature is not enabled, for each element of `pRegions`, the `aspectMask` member of `imageSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImageToBuffer-commandBuffer-11790\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImageToBuffer-commandBuffer-11791\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImageToBuffer-commandBuffer-11792\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImageToBuffer-commandBuffer-11793\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

<!-- -->

- VUID-vkCmdCopyImageToBuffer-pRegions-00183\
  `dstBuffer` **must** be large enough to contain all buffer locations that are accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing), for each element of `pRegions`

- VUID-vkCmdCopyImageToBuffer-pRegions-00184\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, as specified in `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-vkCmdCopyImageToBuffer-pRegions-12485\
  Each memory location accessed by this command **must** not be accessed by more than one destination region, as specified by `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-vkCmdCopyImageToBuffer-srcImage-00186\
  `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdCopyImageToBuffer-srcImage-01998\
  The [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_SRC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdCopyImageToBuffer-dstBuffer-00191\
  `dstBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdCopyImageToBuffer-dstBuffer-00192\
  If `dstBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdCopyImageToBuffer-srcImageLayout-00189\
  `srcImageLayout` **must** specify the layout of the image subresources of `srcImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-vkCmdCopyImageToBuffer-srcImageLayout-01397\
  `srcImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

<!-- -->

- VUID-vkCmdCopyImageToBuffer-srcImage-07979\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.y` **must** be `0` and `imageExtent.height` **must** be `1`

- VUID-vkCmdCopyImageToBuffer-imageOffset-09104\
  For each element of `pRegions`, `imageOffset.z` and (`imageExtent.depth` + `imageOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `imageSubresource` of `srcImage`

- VUID-vkCmdCopyImageToBuffer-srcImage-07980\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.z` **must** be `0` and `imageExtent.depth` **must** be `1`

- VUID-vkCmdCopyImageToBuffer-srcImage-07274\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageOffset-10051\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.x` does not equal the width of the subresource specified by `imageSubresource`, `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-srcImage-07275\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageOffset-10052\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.y` does not equal the height of the subresource specified by `imageSubresource`, `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-srcImage-07276\
  For each element of `pRegions`, `imageOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-srcImage-00207\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.x` and `extent.width` does not equal the width of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageOffset-10053\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageOffset-10054\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageOffset-10055\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.x` and `extent.height` does not equal the width of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-srcImage-00208\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.y` and `extent.height` does not equal the height of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageOffset-10056\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.y` and `extent.width` does not equal the height of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageOffset-10057\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageOffset-10058\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-srcImage-00209\
  For each element of `pRegions`, if the sum of `imageOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-imageSubresource-09105\
  For each element of `pRegions`, `imageSubresource.aspectMask` **must** specify aspects present in `srcImage`

- VUID-vkCmdCopyImageToBuffer-srcImage-07981\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `imageSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-vkCmdCopyImageToBuffer-srcImage-07983\
  If `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each element of `pRegions`, `imageSubresource.baseArrayLayer` **must** be `0` and `imageSubresource.layerCount` **must** be `1`

<!-- -->

- VUID-vkCmdCopyImageToBuffer-bufferRowLength-09106\
  For each element of `pRegions`, `bufferRowLength` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-bufferImageHeight-09107\
  For each element of `pRegions`, `bufferImageHeight` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-vkCmdCopyImageToBuffer-bufferRowLength-09108\
  For each element of `pRegions`, `bufferRowLength` divided by the [texel block extent width](formats.md#formats-compatibility-classes) and then multiplied by the texel block size of `srcImage` **must** be less than or equal to 2^31^-1

<!-- -->

- VUID-vkCmdCopyImageToBuffer-srcImage-07975\
  If `srcImage` does not have either a depth/stencil format or a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `bufferOffset` **must** be a multiple of the [texel block size](formats.md#formats-compatibility-classes)

- VUID-vkCmdCopyImageToBuffer-srcImage-07976\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `bufferOffset` **must** be a multiple of the element size of the compatible format for the format and the `aspectMask` of the `imageSubresource` as defined in [Compatible Formats of Planes of Multi-Planar Formats](formats.md#formats-compatible-planes)

- VUID-vkCmdCopyImageToBuffer-srcImage-07978\
  If `srcImage` has a depth/stencil format, the `bufferOffset` member of any element of `pRegions` **must** be a multiple of `4`

#### Valid Usage (Implicit)

- VUID-vkCmdCopyImageToBuffer-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyImageToBuffer-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-vkCmdCopyImageToBuffer-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdCopyImageToBuffer-dstBuffer-parameter\
  `dstBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdCopyImageToBuffer-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkBufferImageCopy](#VkBufferImageCopy) structures

- VUID-vkCmdCopyImageToBuffer-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyImageToBuffer-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyImageToBuffer-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyImageToBuffer-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyImageToBuffer-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdCopyImageToBuffer-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-vkCmdCopyImageToBuffer-commonparent\
  Each of `commandBuffer`, `dstBuffer`, and `srcImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

#### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

#### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

#### Conditional Rendering

vkCmdCopyImageToBuffer is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

For both [vkCmdCopyBufferToImage](#vkCmdCopyBufferToImage) and [vkCmdCopyImageToBuffer](#vkCmdCopyImageToBuffer), each element of `pRegions` is a structure defined as:

    // Provided by VK_VERSION_1_0
    typedef struct VkBufferImageCopy {
        VkDeviceSize                bufferOffset;
        uint32_t                    bufferRowLength;
        uint32_t                    bufferImageHeight;
        VkImageSubresourceLayers    imageSubresource;
        VkOffset3D                  imageOffset;
        VkExtent3D                  imageExtent;
    } VkBufferImageCopy;

- `bufferOffset` is the offset in bytes from the start of the buffer object where the image data is copied from or to.

- `bufferRowLength` and `bufferImageHeight` specify in texels a subregion of a larger two- or three-dimensional image in buffer memory, and control the addressing calculations. If either of these values is zero, that aspect of the buffer memory is considered to be tightly packed according to the `imageExtent`.

- `imageSubresource` is a [VkImageSubresourceLayers](#VkImageSubresourceLayers) used to specify the specific image subresources of the image used for the source or destination image data.

- `imageOffset` selects the initial `x`, `y`, `z` offsets in texels of the sub-region of the source or destination image data.

- `imageExtent` is the size in texels of the image to copy in `width`, `height` and `depth`.

#### Valid Usage

- VUID-VkBufferImageCopy-bufferRowLength-09101\
  `bufferRowLength` **must** be `0`, or greater than or equal to the `width` member of `imageExtent`

- VUID-VkBufferImageCopy-bufferImageHeight-09102\
  `bufferImageHeight` **must** be `0`, or greater than or equal to the `height` member of `imageExtent`

- VUID-VkBufferImageCopy-aspectMask-09103\
  The `aspectMask` member of `imageSubresource` **must** only have a single bit set

- VUID-VkBufferImageCopy-imageExtent-06659\
  `imageExtent.width` **must** not be 0

- VUID-VkBufferImageCopy-imageExtent-06660\
  `imageExtent.height` **must** not be 0

- VUID-VkBufferImageCopy-imageExtent-06661\
  `imageExtent.depth` **must** not be 0

#### Valid Usage (Implicit)

- VUID-VkBufferImageCopy-imageSubresource-parameter\
  `imageSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

More extensible versions of the commands to copy between buffers and images are defined below.

To copy data from a buffer object to an image object, call:

    // Provided by VK_VERSION_1_3
    void vkCmdCopyBufferToImage2(
        VkCommandBuffer                             commandBuffer,
        const VkCopyBufferToImageInfo2*             pCopyBufferToImageInfo);

    // Provided by VK_KHR_copy_commands2
    // Equivalent to vkCmdCopyBufferToImage2
    void vkCmdCopyBufferToImage2KHR(
        VkCommandBuffer                             commandBuffer,
        const VkCopyBufferToImageInfo2*             pCopyBufferToImageInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyBufferToImageInfo` is a pointer to a [VkCopyBufferToImageInfo2](#VkCopyBufferToImageInfo2) structure describing the copy parameters.

This command is functionally identical to [vkCmdCopyBufferToImage](#vkCmdCopyBufferToImage), but includes extensible sub-structures that include `sType` and `pNext` parameters, allowing them to be more easily extended.

#### Valid Usage

- VUID-vkCmdCopyBufferToImage2-commandBuffer-01828\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcBuffer` **must** not be a protected buffer

- VUID-vkCmdCopyBufferToImage2-commandBuffer-01829\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be a protected image

- VUID-vkCmdCopyBufferToImage2-commandBuffer-01830\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be an unprotected image

- VUID-vkCmdCopyBufferToImage2-commandBuffer-07737\
  If the [`maintenance11`](features.md#features-maintenance11) feature is not enabled, and the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) or [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), the `bufferOffset` member of any element of `pCopyBufferToImageInfo->pRegions` **must** be a multiple of `4`

- VUID-vkCmdCopyBufferToImage2-imageOffset-07738\
  The `imageOffset` and `imageExtent` members of each element of `pCopyBufferToImageInfo->pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-vkCmdCopyBufferToImage2-commandBuffer-07739\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), and the [`maintenance10`](features.md#features-maintenance10) feature is not enabled, for each element of `pCopyBufferToImageInfo->pRegions`, the `aspectMask` member of `imageSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyBufferToImage2-commandBuffer-11778\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyBufferToImageInfo->pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyBufferToImage2-commandBuffer-11779\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyBufferToImageInfo->pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyBufferToImage2-commandBuffer-11780\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyBufferToImageInfo->pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyBufferToImage2-commandBuffer-11781\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyBufferToImageInfo->pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

#### Valid Usage (Implicit)

- VUID-vkCmdCopyBufferToImage2-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyBufferToImage2-pCopyBufferToImageInfo-parameter\
  `pCopyBufferToImageInfo` **must** be a valid pointer to a valid [VkCopyBufferToImageInfo2](#VkCopyBufferToImageInfo2) structure

- VUID-vkCmdCopyBufferToImage2-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyBufferToImage2-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyBufferToImage2-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyBufferToImage2-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyBufferToImage2-videocoding\
  This command **must** only be called outside of a video coding scope

#### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

#### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

#### Conditional Rendering

vkCmdCopyBufferToImage2 is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkCopyBufferToImageInfo2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkCopyBufferToImageInfo2 {
        VkStructureType              sType;
        const void*                  pNext;
        VkBuffer                     srcBuffer;
        VkImage                      dstImage;
        VkImageLayout                dstImageLayout;
        uint32_t                     regionCount;
        const VkBufferImageCopy2*    pRegions;
    } VkCopyBufferToImageInfo2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkCopyBufferToImageInfo2
    typedef VkCopyBufferToImageInfo2 VkCopyBufferToImageInfo2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcBuffer` is the source buffer.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the copy.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkBufferImageCopy2](#VkBufferImageCopy2) structures specifying the regions to copy.

#### Valid Usage

- VUID-VkCopyBufferToImageInfo2-pRegions-04565\
  The image region specified by each element of `pRegions` that does not contain [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain **must** be contained within the specified `imageSubresource` of `dstImage`

- VUID-VkCopyBufferToImageInfo2KHR-pRegions-04554\
  If the image region specified by each element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, the [rotated destination region](#copies-buffers-images-rotation-addressing) **must** be contained within `dstImage`

- VUID-VkCopyBufferToImageInfo2KHR-pRegions-04555\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `dstImage` **must** have a 1x1x1 [texel block extent](formats.md#formats-compatibility-classes)

- VUID-VkCopyBufferToImageInfo2KHR-pRegions-06203\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `dstImage` **must** be of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType)

- VUID-VkCopyBufferToImageInfo2KHR-pRegions-06204\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `dstImage` **must** not have a [multi-planar format](formats.md#formats-multiplanar)

<!-- -->

- VUID-VkCopyBufferToImageInfo2-pRegions-00171\
  `srcBuffer` **must** be large enough to contain all buffer locations that are accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing), for each element of `pRegions`

- VUID-VkCopyBufferToImageInfo2-pRegions-00173\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, as specified in `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyBufferToImageInfo2-pRegions-12483\
  Each memory location accessed by this command **must** not be accessed by more than one destination region, as specified by `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyBufferToImageInfo2-srcBuffer-00174\
  `srcBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_SRC_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-VkCopyBufferToImageInfo2-dstImage-01997\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkCopyBufferToImageInfo2-srcBuffer-00176\
  If `srcBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyBufferToImageInfo2-dstImage-00177\
  `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyBufferToImageInfo2-dstImageLayout-00180\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-VkCopyBufferToImageInfo2-dstImageLayout-01396\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-VkCopyBufferToImageInfo2-pRegions-07931\
  If [VK_EXT_depth_range_unrestricted](../appendices/extensions.md#VK_EXT_depth_range_unrestricted) is not enabled, for each element of `pRegions` whose `imageSubresource` contains a depth aspect, the data in `srcBuffer` **must** be in the range \[0,1\]

<!-- -->

- VUID-VkCopyBufferToImageInfo2-dstImage-07966\
  If `dstImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyBufferToImageInfo2-imageSubresource-07967\
  The `imageSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyBufferToImageInfo2-imageSubresource-07968\
  If `imageSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `imageSubresource.baseArrayLayer` + `imageSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyBufferToImageInfo2-dstImage-07969\
  `dstImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-VkCopyBufferToImageInfo2-dstImage-07973\
  `dstImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

<!-- -->

- VUID-VkCopyBufferToImageInfo2-dstImage-07979\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.y` **must** be `0` and `imageExtent.height` **must** be `1`

- VUID-VkCopyBufferToImageInfo2-imageOffset-09104\
  For each element of `pRegions`, `imageOffset.z` and (`imageExtent.depth` + `imageOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `imageSubresource` of `dstImage`

- VUID-VkCopyBufferToImageInfo2-dstImage-07980\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.z` **must** be `0` and `imageExtent.depth` **must** be `1`

- VUID-VkCopyBufferToImageInfo2-dstImage-07274\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-imageOffset-10051\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.x` does not equal the width of the subresource specified by `imageSubresource`, `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-dstImage-07275\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-imageOffset-10052\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.y` does not equal the height of the subresource specified by `imageSubresource`, `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-dstImage-07276\
  For each element of `pRegions`, `imageOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-dstImage-00207\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.x` and `extent.width` does not equal the width of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-imageOffset-10053\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-imageOffset-10054\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-imageOffset-10055\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.x` and `extent.height` does not equal the width of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-dstImage-00208\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.y` and `extent.height` does not equal the height of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-imageOffset-10056\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.y` and `extent.width` does not equal the height of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-imageOffset-10057\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-imageOffset-10058\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-dstImage-00209\
  For each element of `pRegions`, if the sum of `imageOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-imageSubresource-09105\
  For each element of `pRegions`, `imageSubresource.aspectMask` **must** specify aspects present in `dstImage`

- VUID-VkCopyBufferToImageInfo2-dstImage-07981\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `imageSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-VkCopyBufferToImageInfo2-dstImage-07983\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each element of `pRegions`, `imageSubresource.baseArrayLayer` **must** be `0` and `imageSubresource.layerCount` **must** be `1`

<!-- -->

- VUID-VkCopyBufferToImageInfo2-bufferRowLength-09106\
  For each element of `pRegions`, `bufferRowLength` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-bufferImageHeight-09107\
  For each element of `pRegions`, `bufferImageHeight` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyBufferToImageInfo2-bufferRowLength-09108\
  For each element of `pRegions`, `bufferRowLength` divided by the [texel block extent width](formats.md#formats-compatibility-classes) and then multiplied by the texel block size of `dstImage` **must** be less than or equal to 2^31^-1

<!-- -->

- VUID-VkCopyBufferToImageInfo2-dstImage-07975\
  If `dstImage` does not have either a depth/stencil format or a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `bufferOffset` **must** be a multiple of the [texel block size](formats.md#formats-compatibility-classes)

- VUID-VkCopyBufferToImageInfo2-dstImage-07976\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `bufferOffset` **must** be a multiple of the element size of the compatible format for the format and the `aspectMask` of the `imageSubresource` as defined in [Compatible Formats of Planes of Multi-Planar Formats](formats.md#formats-compatible-planes)

- VUID-VkCopyBufferToImageInfo2-dstImage-07978\
  If `dstImage` has a depth/stencil format, the `bufferOffset` member of any element of `pRegions` **must** be a multiple of `4`

- VUID-VkCopyBufferToImageInfo2-pRegions-06223\
  For each element of `pRegions` not containing `VkCopyCommandTransformInfoQCOM` in its `pNext` chain, `imageOffset.x` and (`imageExtent.width` + `imageOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `imageSubresource` of `dstImage`

- VUID-VkCopyBufferToImageInfo2-pRegions-06224\
  For each element of `pRegions` not containing `VkCopyCommandTransformInfoQCOM` in its `pNext` chain, `imageOffset.y` and (`imageExtent.height` + `imageOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `imageSubresource` of `dstImage`

#### Valid Usage (Implicit)

- VUID-VkCopyBufferToImageInfo2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_BUFFER_TO_IMAGE_INFO_2](fundamentals.md#VkStructureType)

- VUID-VkCopyBufferToImageInfo2-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyBufferToImageInfo2-srcBuffer-parameter\
  `srcBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-VkCopyBufferToImageInfo2-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyBufferToImageInfo2-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkCopyBufferToImageInfo2-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkBufferImageCopy2](#VkBufferImageCopy2) structures

- VUID-VkCopyBufferToImageInfo2-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-VkCopyBufferToImageInfo2-commonparent\
  Both of `dstImage`, and `srcBuffer` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

To copy data from an image object to a buffer object, call:

    // Provided by VK_VERSION_1_3
    void vkCmdCopyImageToBuffer2(
        VkCommandBuffer                             commandBuffer,
        const VkCopyImageToBufferInfo2*             pCopyImageToBufferInfo);

    // Provided by VK_KHR_copy_commands2
    // Equivalent to vkCmdCopyImageToBuffer2
    void vkCmdCopyImageToBuffer2KHR(
        VkCommandBuffer                             commandBuffer,
        const VkCopyImageToBufferInfo2*             pCopyImageToBufferInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyImageToBufferInfo` is a pointer to a [VkCopyImageToBufferInfo2](#VkCopyImageToBufferInfo2) structure describing the copy parameters.

This command is functionally identical to [vkCmdCopyImageToBuffer](#vkCmdCopyImageToBuffer), but includes extensible sub-structures that include `sType` and `pNext` parameters, allowing them to be more easily extended.

#### Valid Usage

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-01831\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcImage` **must** not be a protected image

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-01832\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstBuffer` **must** not be a protected buffer

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-01833\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstBuffer` **must** not be an unprotected buffer

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-07746\
  If the [`maintenance11`](features.md#features-maintenance11) feature is not enabled, and the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) or [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), the `bufferOffset` member of any element of `pCopyImageToBufferInfo->pRegions` **must** be a multiple of `4`

- VUID-vkCmdCopyImageToBuffer2-imageOffset-07747\
  The `imageOffset` and `imageExtent` members of each element of `pCopyImageToBufferInfo->pRegions` **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-10216\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), and the [`maintenance10`](features.md#features-maintenance10) feature is not enabled, for each element of `pCopyImageToBufferInfo->pRegions`, the `aspectMask` member of `imageSubresource` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-11790\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageToBufferInfo->pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-11791\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageToBufferInfo->pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_DEPTH_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-11792\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) but does support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageToBufferInfo->pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_COMPUTE_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-11793\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) and [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), but does support [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits), and in any element of `pCopyImageToBufferInfo->pRegions` the `aspectMask` member of `imageSubresource` is [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_2_STENCIL_COPY_ON_TRANSFER_QUEUE_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

#### Valid Usage (Implicit)

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyImageToBuffer2-pCopyImageToBufferInfo-parameter\
  `pCopyImageToBufferInfo` **must** be a valid pointer to a valid [VkCopyImageToBufferInfo2](#VkCopyImageToBufferInfo2) structure

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyImageToBuffer2-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyImageToBuffer2-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyImageToBuffer2-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyImageToBuffer2-videocoding\
  This command **must** only be called outside of a video coding scope

#### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

#### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

#### Conditional Rendering

vkCmdCopyImageToBuffer2 is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkCopyImageToBufferInfo2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkCopyImageToBufferInfo2 {
        VkStructureType              sType;
        const void*                  pNext;
        VkImage                      srcImage;
        VkImageLayout                srcImageLayout;
        VkBuffer                     dstBuffer;
        uint32_t                     regionCount;
        const VkBufferImageCopy2*    pRegions;
    } VkCopyImageToBufferInfo2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkCopyImageToBufferInfo2
    typedef VkCopyImageToBufferInfo2 VkCopyImageToBufferInfo2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcImage` is the source image.

- `srcImageLayout` is the layout of the source image subresources for the copy.

- `dstBuffer` is the destination buffer.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkBufferImageCopy2](#VkBufferImageCopy2) structures specifying the regions to copy.

#### Valid Usage

- VUID-VkCopyImageToBufferInfo2-pRegions-04566\
  The image region specified by each element of `pRegions` that does not contain [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain **must** be contained within the specified `imageSubresource` of `srcImage`

- VUID-VkCopyImageToBufferInfo2KHR-pRegions-04557\
  If the image region specified by each element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, the [rotated source region](#copies-buffers-images-rotation-addressing) **must** be contained within `srcImage`

- VUID-VkCopyImageToBufferInfo2KHR-pRegions-04558\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `srcImage` **must** have a 1x1x1 [texel block extent](formats.md#formats-compatibility-classes)

- VUID-VkCopyImageToBufferInfo2KHR-pRegions-06205\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `srcImage` **must** be of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType)

- VUID-VkCopyImageToBufferInfo2KHR-pRegions-06206\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `srcImage` **must** not have a [multi-planar format](formats.md#formats-multiplanar)

<!-- -->

- VUID-VkCopyImageToBufferInfo2-pRegions-00183\
  `dstBuffer` **must** be large enough to contain all buffer locations that are accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing), for each element of `pRegions`

- VUID-VkCopyImageToBufferInfo2-pRegions-00184\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, as specified in `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyImageToBufferInfo2-pRegions-12485\
  Each memory location accessed by this command **must** not be accessed by more than one destination region, as specified by `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyImageToBufferInfo2-srcImage-00186\
  `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToBufferInfo2-srcImage-01998\
  The [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_SRC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkCopyImageToBufferInfo2-dstBuffer-00191\
  `dstBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-VkCopyImageToBufferInfo2-dstBuffer-00192\
  If `dstBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyImageToBufferInfo2-srcImageLayout-00189\
  `srcImageLayout` **must** specify the layout of the image subresources of `srcImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-VkCopyImageToBufferInfo2-srcImageLayout-01397\
  `srcImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

<!-- -->

- VUID-VkCopyImageToBufferInfo2-srcImage-07966\
  If `srcImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyImageToBufferInfo2-imageSubresource-07967\
  The `imageSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkCopyImageToBufferInfo2-imageSubresource-07968\
  If `imageSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `imageSubresource.baseArrayLayer` + `imageSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkCopyImageToBufferInfo2-srcImage-07969\
  `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-VkCopyImageToBufferInfo2-srcImage-07973\
  `srcImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

<!-- -->

- VUID-VkCopyImageToBufferInfo2-srcImage-07979\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.y` **must** be `0` and `imageExtent.height` **must** be `1`

- VUID-VkCopyImageToBufferInfo2-imageOffset-09104\
  For each element of `pRegions`, `imageOffset.z` and (`imageExtent.depth` + `imageOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `imageSubresource` of `srcImage`

- VUID-VkCopyImageToBufferInfo2-srcImage-07980\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.z` **must** be `0` and `imageExtent.depth` **must** be `1`

- VUID-VkCopyImageToBufferInfo2-srcImage-07274\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageOffset-10051\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.x` does not equal the width of the subresource specified by `imageSubresource`, `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-srcImage-07275\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageOffset-10052\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.y` does not equal the height of the subresource specified by `imageSubresource`, `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-srcImage-07276\
  For each element of `pRegions`, `imageOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-srcImage-00207\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.x` and `extent.width` does not equal the width of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageOffset-10053\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageOffset-10054\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageOffset-10055\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.x` and `extent.height` does not equal the width of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-srcImage-00208\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.y` and `extent.height` does not equal the height of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageOffset-10056\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.y` and `extent.width` does not equal the height of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageOffset-10057\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageOffset-10058\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-srcImage-00209\
  For each element of `pRegions`, if the sum of `imageOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageSubresource-09105\
  For each element of `pRegions`, `imageSubresource.aspectMask` **must** specify aspects present in `srcImage`

- VUID-VkCopyImageToBufferInfo2-srcImage-07981\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `imageSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-VkCopyImageToBufferInfo2-srcImage-07983\
  If `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each element of `pRegions`, `imageSubresource.baseArrayLayer` **must** be `0` and `imageSubresource.layerCount` **must** be `1`

<!-- -->

- VUID-VkCopyImageToBufferInfo2-bufferRowLength-09106\
  For each element of `pRegions`, `bufferRowLength` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-bufferImageHeight-09107\
  For each element of `pRegions`, `bufferImageHeight` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToBufferInfo2-bufferRowLength-09108\
  For each element of `pRegions`, `bufferRowLength` divided by the [texel block extent width](formats.md#formats-compatibility-classes) and then multiplied by the texel block size of `srcImage` **must** be less than or equal to 2^31^-1

<!-- -->

- VUID-VkCopyImageToBufferInfo2-srcImage-07975\
  If `srcImage` does not have either a depth/stencil format or a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `bufferOffset` **must** be a multiple of the [texel block size](formats.md#formats-compatibility-classes)

- VUID-VkCopyImageToBufferInfo2-srcImage-07976\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `bufferOffset` **must** be a multiple of the element size of the compatible format for the format and the `aspectMask` of the `imageSubresource` as defined in [Compatible Formats of Planes of Multi-Planar Formats](formats.md#formats-compatible-planes)

- VUID-VkCopyImageToBufferInfo2-srcImage-07978\
  If `srcImage` has a depth/stencil format, the `bufferOffset` member of any element of `pRegions` **must** be a multiple of `4`

- VUID-VkCopyImageToBufferInfo2-imageOffset-00197\
  For each element of `pRegions` not containing `VkCopyCommandTransformInfoQCOM` in its `pNext` chain, `imageOffset.x` and (`imageExtent.width` + `imageOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `imageSubresource` of `srcImage`

- VUID-VkCopyImageToBufferInfo2-imageOffset-00198\
  For each element of `pRegions` not containing `VkCopyCommandTransformInfoQCOM` in its `pNext` chain, `imageOffset.y` and (`imageExtent.height` + `imageOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `imageSubresource` of `srcImage`

#### Valid Usage (Implicit)

- VUID-VkCopyImageToBufferInfo2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_IMAGE_TO_BUFFER_INFO_2](fundamentals.md#VkStructureType)

- VUID-VkCopyImageToBufferInfo2-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyImageToBufferInfo2-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyImageToBufferInfo2-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkCopyImageToBufferInfo2-dstBuffer-parameter\
  `dstBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-VkCopyImageToBufferInfo2-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkBufferImageCopy2](#VkBufferImageCopy2) structures

- VUID-VkCopyImageToBufferInfo2-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-VkCopyImageToBufferInfo2-commonparent\
  Both of `dstBuffer`, and `srcImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

For both [vkCmdCopyBufferToImage2](#vkCmdCopyBufferToImage2) and [vkCmdCopyImageToBuffer2](#vkCmdCopyImageToBuffer2), each element of `pRegions` is a structure defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkBufferImageCopy2 {
        VkStructureType             sType;
        const void*                 pNext;
        VkDeviceSize                bufferOffset;
        uint32_t                    bufferRowLength;
        uint32_t                    bufferImageHeight;
        VkImageSubresourceLayers    imageSubresource;
        VkOffset3D                  imageOffset;
        VkExtent3D                  imageExtent;
    } VkBufferImageCopy2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkBufferImageCopy2
    typedef VkBufferImageCopy2 VkBufferImageCopy2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `bufferOffset` is the offset in bytes from the start of the buffer object where the image data is copied from or to.

- `bufferRowLength` and `bufferImageHeight` specify in texels a subregion of a larger two- or three-dimensional image in buffer memory, and control the addressing calculations. If either of these values is zero, that aspect of the buffer memory is considered to be tightly packed according to the `imageExtent`.

- `imageSubresource` is a [VkImageSubresourceLayers](#VkImageSubresourceLayers) used to specify the specific image subresources of the image used for the source or destination image data.

- `imageOffset` selects the initial `x`, `y`, `z` offsets in texels of the sub-region of the source or destination image data.

- `imageExtent` is the size in texels of the image to copy in `width`, `height` and `depth`.

This structure is functionally identical to [VkBufferImageCopy](#VkBufferImageCopy), but adds `sType` and `pNext` parameters, allowing it to be more easily extended.

#### Valid Usage

- VUID-VkBufferImageCopy2-bufferRowLength-09101\
  `bufferRowLength` **must** be `0`, or greater than or equal to the `width` member of `imageExtent`

- VUID-VkBufferImageCopy2-bufferImageHeight-09102\
  `bufferImageHeight` **must** be `0`, or greater than or equal to the `height` member of `imageExtent`

- VUID-VkBufferImageCopy2-aspectMask-09103\
  The `aspectMask` member of `imageSubresource` **must** only have a single bit set

- VUID-VkBufferImageCopy2-imageExtent-06659\
  `imageExtent.width` **must** not be 0

- VUID-VkBufferImageCopy2-imageExtent-06660\
  `imageExtent.height` **must** not be 0

- VUID-VkBufferImageCopy2-imageExtent-06661\
  `imageExtent.depth` **must** not be 0

#### Valid Usage (Implicit)

- VUID-VkBufferImageCopy2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_BUFFER_IMAGE_COPY_2](fundamentals.md#VkStructureType)

- VUID-VkBufferImageCopy2-pNext-pNext\
  `pNext` **must** be `NULL` or a pointer to a valid instance of [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)

- VUID-VkBufferImageCopy2-sType-unique\
  The `sType` value of each structure in the `pNext` chain **must** be unique

- VUID-VkBufferImageCopy2-imageSubresource-parameter\
  `imageSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

The `VkCopyCommandTransformInfoQCOM` structure is defined as:

    // Provided by VK_QCOM_rotated_copy_commands
    typedef struct VkCopyCommandTransformInfoQCOM {
        VkStructureType                  sType;
        const void*                      pNext;
        VkSurfaceTransformFlagBitsKHR    transform;
    } VkCopyCommandTransformInfoQCOM;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `transform` is a [VkSurfaceTransformFlagBitsKHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) value describing the transform to be applied.

Including this structure in the `pNext` chain of [VkBufferImageCopy2](#VkBufferImageCopy2) defines a rotation to be performed when copying between an image and a buffer. Including this structure in the `pNext` chain of [VkBlitImageInfo2](#VkBlitImageInfo2) defines a rotation to be performed when blitting between two images. If this structure is not specified in either case, the implementation behaves as if it was specified with a `transform` equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR).

Specifying a transform for a copy between an image and a buffer [rotates the region accessed in the image around the offset](#copies-buffers-images-rotation-addressing). Specifying a transform for a blit performs a similar transform as described in [Image Blits with Scaling and Rotation](#copies-images-scaling-rotation).

Rotations other than [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) **can** only be specified for single-plane 2D images with a 1x1x1 [texel block extent](formats.md#formats-compatibility-classes).

#### Valid Usage

- VUID-VkCopyCommandTransformInfoQCOM-transform-04560\
  `transform` **must** be [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR)

#### Valid Usage (Implicit)

- VUID-VkCopyCommandTransformInfoQCOM-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_COMMAND_TRANSFORM_INFO_QCOM](fundamentals.md#VkStructureType)

#### Structure Chaining

[Extends the structures](fundamentals.md#fundamentals-validusage-pNext)

: - [VkBufferImageCopy2](#VkBufferImageCopy2)

  - [VkDeviceMemoryImageCopyKHR](#VkDeviceMemoryImageCopyKHR)

  - [VkImageBlit2](#VkImageBlit2)

The following commands can be used to copy between host memory and images. Bytes in host memory and texels in images are accessed as specified in [Copying Data Between Buffers and Images](#copies-buffers-images), with buffers replaced with host memory.

To copy data from host memory to an image object, call:

    // Provided by VK_VERSION_1_4
    VkResult vkCopyMemoryToImage(
        VkDevice                                    device,
        const VkCopyMemoryToImageInfo*              pCopyMemoryToImageInfo);

    // Provided by VK_EXT_host_image_copy
    // Equivalent to vkCopyMemoryToImage
    VkResult vkCopyMemoryToImageEXT(
        VkDevice                                    device,
        const VkCopyMemoryToImageInfo*              pCopyMemoryToImageInfo);

- `device` is the device which owns `pCopyMemoryToImageInfo->dstImage`.

- `pCopyMemoryToImageInfo` is a pointer to a [VkCopyMemoryToImageInfo](#VkCopyMemoryToImageInfo) structure describing the copy parameters.

This command is functionally similar to [vkCmdCopyBufferToImage2](#vkCmdCopyBufferToImage2), except it is executed on the host and reads from host memory instead of a buffer. The memory of `pCopyMemoryToImageInfo->dstImage` is accessed by the host as if [coherent](memory.md#memory-coherent).

  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Because queue submissions [automatically make host memory visible to the device](synchronization.md#synchronization-submission-host-writes), there would not be a need for a memory barrier before using the results of this copy operation on the device.
  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

#### Valid Usage (Implicit)

- VUID-vkCopyMemoryToImage-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkCopyMemoryToImage-pCopyMemoryToImageInfo-parameter\
  `pCopyMemoryToImageInfo` **must** be a valid pointer to a valid [VkCopyMemoryToImageInfo](#VkCopyMemoryToImageInfo) structure

#### Return Codes

[Success](fundamentals.md#fundamentals-successcodes)

: - [VK_SUCCESS](fundamentals.md#VkResult)

[Failure](fundamentals.md#fundamentals-errorcodes)

: - [VK_ERROR_INITIALIZATION_FAILED](fundamentals.md#VkResult)

  - [VK_ERROR_MEMORY_MAP_FAILED](fundamentals.md#VkResult)

  - [VK_ERROR_OUT_OF_DEVICE_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_OUT_OF_HOST_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_UNKNOWN](fundamentals.md#VkResult)

  - [VK_ERROR_VALIDATION_FAILED](fundamentals.md#VkResult)

The `VkCopyMemoryToImageInfo` structure is defined as:

    // Provided by VK_VERSION_1_4
    typedef struct VkCopyMemoryToImageInfo {
        VkStructureType               sType;
        const void*                   pNext;
        VkHostImageCopyFlags          flags;
        VkImage                       dstImage;
        VkImageLayout                 dstImageLayout;
        uint32_t                      regionCount;
        const VkMemoryToImageCopy*    pRegions;
    } VkCopyMemoryToImageInfo;

    // Provided by VK_EXT_host_image_copy
    // Equivalent to VkCopyMemoryToImageInfo
    typedef VkCopyMemoryToImageInfo VkCopyMemoryToImageInfoEXT;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `flags` is a bitmask of [VkHostImageCopyFlagBits](#VkHostImageCopyFlagBits) values describing additional copy parameters.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the copy.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkMemoryToImageCopy](#VkMemoryToImageCopy) structures specifying the regions to copy.

`vkCopyMemoryToImage` does not check whether the device memory associated with `dstImage` is currently in use before performing the copy. The application **must** guarantee that any previously submitted command that reads from or writes to the copy regions has completed before the host performs the copy.

Copy regions for the image **must** be aligned to a multiple of the texel block extent in each dimension, except at the edges of the image, where region extents **must** match the edge of the image.

#### Valid Usage

- VUID-VkCopyMemoryToImageInfo-dstImage-09109\
  If `dstImage` is sparse then all memory ranges accessed by the copy command **must** be bound as described in [Binding Resource Memory](sparsemem.md#sparsememory-resource-binding)

- VUID-VkCopyMemoryToImageInfo-dstImage-09111\
  If the stencil aspect of `dstImage` is accessed, and `dstImage` was not created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `dstImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyMemoryToImageInfo-dstImage-09112\
  If the stencil aspect of `dstImage` is accessed, and `dstImage` was created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `dstImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyMemoryToImageInfo-dstImage-09113\
  If non-stencil aspects of `dstImage` are accessed, `dstImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyMemoryToImageInfo-imageOffset-09114\
  If `flags` contains [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), the `x`, `y`, and `z` members of the `imageOffset` member of each element of `pRegions` **must** be `0`

- VUID-VkCopyMemoryToImageInfo-dstImage-09115\
  If `flags` contains [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), the `imageExtent` member of each element of `pRegions` **must** equal the extents of `dstImage` identified by `imageSubresource`

<!-- -->

- VUID-VkCopyMemoryToImageInfo-dstImage-07966\
  If `dstImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyMemoryToImageInfo-imageSubresource-07967\
  The `imageSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyMemoryToImageInfo-imageSubresource-07968\
  If `imageSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `imageSubresource.baseArrayLayer` + `imageSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyMemoryToImageInfo-dstImage-07969\
  `dstImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-VkCopyMemoryToImageInfo-imageSubresource-07971\
  For each element of `pRegions`, `imageOffset.x` and (`imageExtent.width` + `imageOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `imageSubresource` of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageSubresource-07972\
  For each element of `pRegions`, `imageOffset.y` and (`imageExtent.height` + `imageOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `imageSubresource` of `dstImage`

<!-- -->

- VUID-VkCopyMemoryToImageInfo-dstImage-07973\
  `dstImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

<!-- -->

- VUID-VkCopyMemoryToImageInfo-dstImage-07979\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.y` **must** be `0` and `imageExtent.height` **must** be `1`

- VUID-VkCopyMemoryToImageInfo-imageOffset-09104\
  For each element of `pRegions`, `imageOffset.z` and (`imageExtent.depth` + `imageOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `imageSubresource` of `dstImage`

- VUID-VkCopyMemoryToImageInfo-dstImage-07980\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.z` **must** be `0` and `imageExtent.depth` **must** be `1`

- VUID-VkCopyMemoryToImageInfo-dstImage-07274\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageOffset-10051\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.x` does not equal the width of the subresource specified by `imageSubresource`, `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-dstImage-07275\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageOffset-10052\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.y` does not equal the height of the subresource specified by `imageSubresource`, `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-dstImage-07276\
  For each element of `pRegions`, `imageOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-dstImage-00207\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.x` and `extent.width` does not equal the width of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageOffset-10053\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageOffset-10054\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageOffset-10055\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.x` and `extent.height` does not equal the width of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-dstImage-00208\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.y` and `extent.height` does not equal the height of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageOffset-10056\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.y` and `extent.width` does not equal the height of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageOffset-10057\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageOffset-10058\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-dstImage-00209\
  For each element of `pRegions`, if the sum of `imageOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-imageSubresource-09105\
  For each element of `pRegions`, `imageSubresource.aspectMask` **must** specify aspects present in `dstImage`

- VUID-VkCopyMemoryToImageInfo-dstImage-07981\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `imageSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-VkCopyMemoryToImageInfo-dstImage-07983\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each element of `pRegions`, `imageSubresource.baseArrayLayer` **must** be `0` and `imageSubresource.layerCount` **must** be `1`

<!-- -->

- VUID-VkCopyMemoryToImageInfo-memoryRowLength-09106\
  For each element of `pRegions`, `memoryRowLength` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-memoryImageHeight-09107\
  For each element of `pRegions`, `memoryImageHeight` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageInfo-memoryRowLength-09108\
  For each element of `pRegions`, `memoryRowLength` divided by the [texel block extent width](formats.md#formats-compatibility-classes) and then multiplied by the texel block size of `dstImage` **must** be less than or equal to 2^31^-1

- VUID-VkCopyMemoryToImageInfo-pRegions-09062\
  Each memory location accessed by this command **must** not be accessed in both a source region and a destination region, as specified in `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyMemoryToImageInfo-pRegions-12474\
  Each memory location accessed by this command **must** not be accessed in more than one destination region, as specified by `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyMemoryToImageInfo-dstImageLayout-09059\
  `dstImageLayout` **must** specify the current layout of the image subresources of `dstImage` specified in `pRegions`

- VUID-VkCopyMemoryToImageInfo-dstImageLayout-09060\
  `dstImageLayout` **must** be one of the image layouts returned in [VkPhysicalDeviceHostImageCopyProperties](limits.md#VkPhysicalDeviceHostImageCopyProperties)::`pCopyDstLayouts`

- VUID-VkCopyMemoryToImageInfo-flags-09393\
  If `flags` includes [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), for each region in `pRegions`, `memoryRowLength` and `memoryImageHeight` **must** both be 0

#### Valid Usage (Implicit)

- VUID-VkCopyMemoryToImageInfo-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_MEMORY_TO_IMAGE_INFO](fundamentals.md#VkStructureType)

- VUID-VkCopyMemoryToImageInfo-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyMemoryToImageInfo-flags-parameter\
  If `flags` is not `0`, `flags` **must** be a valid combination of [VkHostImageCopyFlagBits](#VkHostImageCopyFlagBits) values

- VUID-VkCopyMemoryToImageInfo-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyMemoryToImageInfo-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkCopyMemoryToImageInfo-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkMemoryToImageCopy](#VkMemoryToImageCopy) structures

- VUID-VkCopyMemoryToImageInfo-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

Each element of [VkCopyMemoryToImageInfo](#VkCopyMemoryToImageInfo)::`pRegions` is a structure defined as:

    // Provided by VK_VERSION_1_4
    typedef struct VkMemoryToImageCopy {
        VkStructureType             sType;
        const void*                 pNext;
        const void*                 pHostPointer;
        uint32_t                    memoryRowLength;
        uint32_t                    memoryImageHeight;
        VkImageSubresourceLayers    imageSubresource;
        VkOffset3D                  imageOffset;
        VkExtent3D                  imageExtent;
    } VkMemoryToImageCopy;

    // Provided by VK_EXT_host_image_copy
    // Equivalent to VkMemoryToImageCopy
    typedef VkMemoryToImageCopy VkMemoryToImageCopyEXT;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `pHostPointer` is the host memory address which is the source of the copy.

- `memoryRowLength` and `memoryImageHeight` specify in texels a subregion of a larger two- or three-dimensional image in host memory, and control the addressing calculations. If either of these values is zero, that aspect of the host memory is considered to be tightly packed according to the `imageExtent`.

- `imageSubresource` is a [VkImageSubresourceLayers](#VkImageSubresourceLayers) used to specify the specific image subresources of the image used for the source or destination image data.

- `imageOffset` selects the initial `x`, `y`, `z` offsets in texels of the sub-region of the destination image data.

- `imageExtent` is the size in texels of the image to copy in `width`, `height` and `depth`.

This structure is functionally similar to [VkBufferImageCopy2](#VkBufferImageCopy2), except it defines host memory as the source of copy instead of a buffer. In particular, the same data packing rules and restrictions as that structure apply here as well.

#### Valid Usage

- VUID-VkMemoryToImageCopy-pHostPointer-09061\
  `pHostPointer` **must** point to memory that is large enough to contain all memory locations that are accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

<!-- -->

- VUID-VkMemoryToImageCopy-memoryRowLength-09101\
  `memoryRowLength` **must** be `0`, or greater than or equal to the `width` member of `imageExtent`

- VUID-VkMemoryToImageCopy-memoryImageHeight-09102\
  `memoryImageHeight` **must** be `0`, or greater than or equal to the `height` member of `imageExtent`

- VUID-VkMemoryToImageCopy-aspectMask-09103\
  The `aspectMask` member of `imageSubresource` **must** only have a single bit set

- VUID-VkMemoryToImageCopy-imageExtent-06659\
  `imageExtent.width` **must** not be 0

- VUID-VkMemoryToImageCopy-imageExtent-06660\
  `imageExtent.height` **must** not be 0

- VUID-VkMemoryToImageCopy-imageExtent-06661\
  `imageExtent.depth` **must** not be 0

#### Valid Usage (Implicit)

- VUID-VkMemoryToImageCopy-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_MEMORY_TO_IMAGE_COPY](fundamentals.md#VkStructureType)

- VUID-VkMemoryToImageCopy-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkMemoryToImageCopy-pHostPointer-parameter\
  `pHostPointer` **must** be a pointer value

- VUID-VkMemoryToImageCopy-imageSubresource-parameter\
  `imageSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

To copy data from an image object to host memory, call:

    // Provided by VK_VERSION_1_4
    VkResult vkCopyImageToMemory(
        VkDevice                                    device,
        const VkCopyImageToMemoryInfo*              pCopyImageToMemoryInfo);

    // Provided by VK_EXT_host_image_copy
    // Equivalent to vkCopyImageToMemory
    VkResult vkCopyImageToMemoryEXT(
        VkDevice                                    device,
        const VkCopyImageToMemoryInfo*              pCopyImageToMemoryInfo);

- `device` is the device which owns `pCopyImageToMemoryInfo->srcImage`.

- `pCopyImageToMemoryInfo` is a pointer to a [VkCopyImageToMemoryInfo](#VkCopyImageToMemoryInfo) structure describing the copy parameters.

This command is functionally similar to [vkCmdCopyImageToBuffer2](#vkCmdCopyImageToBuffer2), except it is executed on the host and writes to host memory instead of a buffer. The memory of `pCopyImageToMemoryInfo->srcImage` is accessed by the host as if [coherent](memory.md#memory-coherent).

  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     If the device has written to the image memory, it is not automatically made available to the host. Before this copy command can be called, a memory barrier for this image **must** have been issued on the device with the second [synchronization scope](synchronization.md#synchronization-dependencies-scopes) including [VK_PIPELINE_STAGE_HOST_BIT](synchronization.md#VkPipelineStageFlagBits) and [VK_ACCESS_HOST_READ_BIT](synchronization.md#VkAccessFlagBits).
  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

#### Valid Usage (Implicit)

- VUID-vkCopyImageToMemory-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkCopyImageToMemory-pCopyImageToMemoryInfo-parameter\
  `pCopyImageToMemoryInfo` **must** be a valid pointer to a valid [VkCopyImageToMemoryInfo](#VkCopyImageToMemoryInfo) structure

#### Return Codes

[Success](fundamentals.md#fundamentals-successcodes)

: - [VK_SUCCESS](fundamentals.md#VkResult)

[Failure](fundamentals.md#fundamentals-errorcodes)

: - [VK_ERROR_INITIALIZATION_FAILED](fundamentals.md#VkResult)

  - [VK_ERROR_MEMORY_MAP_FAILED](fundamentals.md#VkResult)

  - [VK_ERROR_OUT_OF_DEVICE_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_OUT_OF_HOST_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_UNKNOWN](fundamentals.md#VkResult)

  - [VK_ERROR_VALIDATION_FAILED](fundamentals.md#VkResult)

The `VkCopyImageToMemoryInfo` structure is defined as:

    // Provided by VK_VERSION_1_4
    typedef struct VkCopyImageToMemoryInfo {
        VkStructureType               sType;
        const void*                   pNext;
        VkHostImageCopyFlags          flags;
        VkImage                       srcImage;
        VkImageLayout                 srcImageLayout;
        uint32_t                      regionCount;
        const VkImageToMemoryCopy*    pRegions;
    } VkCopyImageToMemoryInfo;

    // Provided by VK_EXT_host_image_copy
    // Equivalent to VkCopyImageToMemoryInfo
    typedef VkCopyImageToMemoryInfo VkCopyImageToMemoryInfoEXT;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `flags` is a bitmask of [VkHostImageCopyFlagBits](#VkHostImageCopyFlagBits) values describing additional copy parameters.

- `srcImage` is the source image.

- `srcImageLayout` is the layout of the source image subresources for the copy.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkImageToMemoryCopy](#VkImageToMemoryCopy) structures specifying the regions to copy.

`vkCopyImageToMemory` does not check whether the device memory associated with `srcImage` is currently in use before performing the copy. The application **must** guarantee that any previously submitted command that writes to the copy regions has completed before the host performs the copy.

Copy regions for the image **must** be aligned to a multiple of the texel block extent in each dimension, except at the edges of the image, where region extents **must** match the edge of the image.

#### Valid Usage

- VUID-VkCopyImageToMemoryInfo-srcImage-09109\
  If `srcImage` is sparse then all memory ranges accessed by the copy command **must** be bound as described in [Binding Resource Memory](sparsemem.md#sparsememory-resource-binding)

- VUID-VkCopyImageToMemoryInfo-srcImage-09111\
  If the stencil aspect of `srcImage` is accessed, and `srcImage` was not created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToMemoryInfo-srcImage-09112\
  If the stencil aspect of `srcImage` is accessed, and `srcImage` was created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToMemoryInfo-srcImage-09113\
  If non-stencil aspects of `srcImage` are accessed, `srcImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToMemoryInfo-imageOffset-09114\
  If `flags` contains [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), the `x`, `y`, and `z` members of the `imageOffset` member of each element of `pRegions` **must** be `0`

- VUID-VkCopyImageToMemoryInfo-srcImage-09115\
  If `flags` contains [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), the `imageExtent` member of each element of `pRegions` **must** equal the extents of `srcImage` identified by `imageSubresource`

<!-- -->

- VUID-VkCopyImageToMemoryInfo-srcImage-07966\
  If `srcImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyImageToMemoryInfo-imageSubresource-07967\
  The `imageSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkCopyImageToMemoryInfo-imageSubresource-07968\
  If `imageSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `imageSubresource.baseArrayLayer` + `imageSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkCopyImageToMemoryInfo-srcImage-07969\
  `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-VkCopyImageToMemoryInfo-imageSubresource-07971\
  For each element of `pRegions`, `imageOffset.x` and (`imageExtent.width` + `imageOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `imageSubresource` of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageSubresource-07972\
  For each element of `pRegions`, `imageOffset.y` and (`imageExtent.height` + `imageOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `imageSubresource` of `srcImage`

<!-- -->

- VUID-VkCopyImageToMemoryInfo-srcImage-07973\
  `srcImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

<!-- -->

- VUID-VkCopyImageToMemoryInfo-srcImage-07979\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.y` **must** be `0` and `imageExtent.height` **must** be `1`

- VUID-VkCopyImageToMemoryInfo-imageOffset-09104\
  For each element of `pRegions`, `imageOffset.z` and (`imageExtent.depth` + `imageOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `imageSubresource` of `srcImage`

- VUID-VkCopyImageToMemoryInfo-srcImage-07980\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `imageOffset.z` **must** be `0` and `imageExtent.depth` **must** be `1`

- VUID-VkCopyImageToMemoryInfo-srcImage-07274\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageOffset-10051\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.x` does not equal the width of the subresource specified by `imageSubresource`, `imageOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-srcImage-07275\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageOffset-10052\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `imageOffset.y` does not equal the height of the subresource specified by `imageSubresource`, `imageOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-srcImage-07276\
  For each element of `pRegions`, `imageOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-srcImage-00207\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.x` and `extent.width` does not equal the width of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageOffset-10053\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageOffset-10054\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.x` and `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageOffset-10055\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.x` and `extent.height` does not equal the width of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-srcImage-00208\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `imageOffset.y` and `extent.height` does not equal the height of the subresource specified by `imageSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageOffset-10056\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `imageOffset.y` and `extent.width` does not equal the height of the subresource specified by `imageSubresource`, `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageOffset-10057\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageOffset-10058\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `imageOffset.y` and `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-srcImage-00209\
  For each element of `pRegions`, if the sum of `imageOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-imageSubresource-09105\
  For each element of `pRegions`, `imageSubresource.aspectMask` **must** specify aspects present in `srcImage`

- VUID-VkCopyImageToMemoryInfo-srcImage-07981\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `imageSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-VkCopyImageToMemoryInfo-srcImage-07983\
  If `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each element of `pRegions`, `imageSubresource.baseArrayLayer` **must** be `0` and `imageSubresource.layerCount` **must** be `1`

<!-- -->

- VUID-VkCopyImageToMemoryInfo-memoryRowLength-09106\
  For each element of `pRegions`, `memoryRowLength` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-memoryImageHeight-09107\
  For each element of `pRegions`, `memoryImageHeight` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToMemoryInfo-memoryRowLength-09108\
  For each element of `pRegions`, `memoryRowLength` divided by the [texel block extent width](formats.md#formats-compatibility-classes) and then multiplied by the texel block size of `srcImage` **must** be less than or equal to 2^31^-1

- VUID-VkImageToMemoryCopy-pRegions-09067\
  Each memory location accessed by this command **must** not be accessed in both a source region and a destination region, as specified in `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyImageToMemoryInfo-pRegions-12475\
  Each memory location accessed by this command **must** not be accessed in more than one destination region, as specified by `pRegions` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyImageToMemoryInfo-srcImageLayout-09064\
  `srcImageLayout` **must** specify the current layout of the image subresources of `srcImage` specified in `pRegions`

- VUID-VkCopyImageToMemoryInfo-srcImageLayout-09065\
  `srcImageLayout` **must** be one of the image layouts returned in [VkPhysicalDeviceHostImageCopyProperties](limits.md#VkPhysicalDeviceHostImageCopyProperties)::`pCopySrcLayouts`

- VUID-VkCopyImageToMemoryInfo-flags-09394\
  If `flags` includes [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), for each region in `pRegions`, `memoryRowLength` and `memoryImageHeight` **must** both be 0

#### Valid Usage (Implicit)

- VUID-VkCopyImageToMemoryInfo-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_IMAGE_TO_MEMORY_INFO](fundamentals.md#VkStructureType)

- VUID-VkCopyImageToMemoryInfo-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyImageToMemoryInfo-flags-parameter\
  If `flags` is not `0`, `flags` **must** be a valid combination of [VkHostImageCopyFlagBits](#VkHostImageCopyFlagBits) values

- VUID-VkCopyImageToMemoryInfo-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyImageToMemoryInfo-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkCopyImageToMemoryInfo-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkImageToMemoryCopy](#VkImageToMemoryCopy) structures

- VUID-VkCopyImageToMemoryInfo-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

Each element of [VkCopyImageToMemoryInfo](#VkCopyImageToMemoryInfo)::`pRegions` is a structure defined as:

    // Provided by VK_VERSION_1_4
    typedef struct VkImageToMemoryCopy {
        VkStructureType             sType;
        const void*                 pNext;
        void*                       pHostPointer;
        uint32_t                    memoryRowLength;
        uint32_t                    memoryImageHeight;
        VkImageSubresourceLayers    imageSubresource;
        VkOffset3D                  imageOffset;
        VkExtent3D                  imageExtent;
    } VkImageToMemoryCopy;

    // Provided by VK_EXT_host_image_copy
    // Equivalent to VkImageToMemoryCopy
    typedef VkImageToMemoryCopy VkImageToMemoryCopyEXT;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `pHostPointer` is the host memory address which is the destination of the copy.

- `memoryRowLength` and `memoryImageHeight` specify in texels a subregion of a larger two- or three-dimensional image in host memory, and control the addressing calculations. If either of these values is zero, that aspect of the host memory is considered to be tightly packed according to the `imageExtent`.

- `imageSubresource` is a [VkImageSubresourceLayers](#VkImageSubresourceLayers) used to specify the specific image subresources of the image used for the source or destination image data.

- `imageOffset` selects the initial `x`, `y`, `z` offsets in texels of the sub-region of the source image data.

- `imageExtent` is the size in texels of the image to copy in `width`, `height` and `depth`.

This structure is functionally similar to [VkBufferImageCopy2](#VkBufferImageCopy2), except it defines host memory as the target of copy instead of a buffer. In particular, the same data packing rules and restrictions as that structure apply here as well.

#### Valid Usage

- VUID-VkImageToMemoryCopy-pHostPointer-09066\
  `pHostPointer` **must** point to memory that is large enough to contain all memory locations that are accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

<!-- -->

- VUID-VkImageToMemoryCopy-memoryRowLength-09101\
  `memoryRowLength` **must** be `0`, or greater than or equal to the `width` member of `imageExtent`

- VUID-VkImageToMemoryCopy-memoryImageHeight-09102\
  `memoryImageHeight` **must** be `0`, or greater than or equal to the `height` member of `imageExtent`

- VUID-VkImageToMemoryCopy-aspectMask-09103\
  The `aspectMask` member of `imageSubresource` **must** only have a single bit set

- VUID-VkImageToMemoryCopy-imageExtent-06659\
  `imageExtent.width` **must** not be 0

- VUID-VkImageToMemoryCopy-imageExtent-06660\
  `imageExtent.height` **must** not be 0

- VUID-VkImageToMemoryCopy-imageExtent-06661\
  `imageExtent.depth` **must** not be 0

#### Valid Usage (Implicit)

- VUID-VkImageToMemoryCopy-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_IMAGE_TO_MEMORY_COPY](fundamentals.md#VkStructureType)

- VUID-VkImageToMemoryCopy-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkImageToMemoryCopy-pHostPointer-parameter\
  `pHostPointer` **must** be a pointer value

- VUID-VkImageToMemoryCopy-imageSubresource-parameter\
  `imageSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

Bits which **can** be set in [VkCopyMemoryToImageInfo](#VkCopyMemoryToImageInfo)::`flags`, [VkCopyImageToMemoryInfo](#VkCopyImageToMemoryInfo)::`flags`, and [VkCopyImageToImageInfo](#VkCopyImageToImageInfo)::`flags`, specifying additional copy parameters are:

    // Provided by VK_VERSION_1_4
    typedef enum VkHostImageCopyFlagBits {
        VK_HOST_IMAGE_COPY_MEMCPY_BIT = 0x00000001,
      // VK_HOST_IMAGE_COPY_MEMCPY is a legacy alias
        VK_HOST_IMAGE_COPY_MEMCPY = VK_HOST_IMAGE_COPY_MEMCPY_BIT,
      // Provided by VK_EXT_host_image_copy
        VK_HOST_IMAGE_COPY_MEMCPY_BIT_EXT = VK_HOST_IMAGE_COPY_MEMCPY_BIT,
      // Provided by VK_EXT_host_image_copy
      // VK_HOST_IMAGE_COPY_MEMCPY_EXT is a legacy alias
        VK_HOST_IMAGE_COPY_MEMCPY_EXT = VK_HOST_IMAGE_COPY_MEMCPY_BIT,
    } VkHostImageCopyFlagBits;

    // Provided by VK_EXT_host_image_copy
    // Equivalent to VkHostImageCopyFlagBits
    typedef VkHostImageCopyFlagBits VkHostImageCopyFlagBitsEXT;

- [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT) specifies that no memory layout swizzling is to be applied during data copy. For copies between memory and images, this flag indicates that image data in host memory is swizzled in exactly the same way as the image data on the device. Using this flag indicates that the implementations **may** use a simple memory copy to transfer the data between the host memory and the device memory. The format of the swizzled data in host memory is platform dependent and is not defined in the Specification.

<!-- -->

    // Provided by VK_VERSION_1_4
    typedef VkFlags VkHostImageCopyFlags;

    // Provided by VK_EXT_host_image_copy
    // Equivalent to VkHostImageCopyFlags
    typedef VkHostImageCopyFlags VkHostImageCopyFlagsEXT;

`VkHostImageCopyFlags` is a bitmask type for setting a mask of zero or more [VkHostImageCopyFlagBits](#VkHostImageCopyFlagBits).

To copy data from an image object to another image object using the host, call:

    // Provided by VK_VERSION_1_4
    VkResult vkCopyImageToImage(
        VkDevice                                    device,
        const VkCopyImageToImageInfo*               pCopyImageToImageInfo);

    // Provided by VK_EXT_host_image_copy
    // Equivalent to vkCopyImageToImage
    VkResult vkCopyImageToImageEXT(
        VkDevice                                    device,
        const VkCopyImageToImageInfo*               pCopyImageToImageInfo);

- `device` is the device which owns `pCopyImageToImageInfo->srcImage` and `pCopyImageToImageInfo->dstImage`.

- `pCopyImageToImageInfo` is a pointer to a [VkCopyImageToImageInfo](#VkCopyImageToImageInfo) structure describing the copy parameters.

This command is functionally similar to [vkCmdCopyImage2](#vkCmdCopyImage2), except it is executed on the host. The memory of `pCopyImageToImageInfo->srcImage` and `pCopyImageToImageInfo->dstImage` is accessed by the host as if [coherent](memory.md#memory-coherent).

+-----------------------------------+----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+
|                                   | If the device has written to the memory of `pCopyImageToImageInfo->srcImage`, it is not automatically made available to the host. Before this copy command can be called, a memory barrier for this image **must** have been issued on the device with the second [synchronization scope](synchronization.md#synchronization-dependencies-scopes) including [VK_PIPELINE_STAGE_HOST_BIT](synchronization.md#VkPipelineStageFlagBits) and [VK_ACCESS_HOST_READ_BIT](synchronization.md#VkAccessFlagBits). |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
|                                   | Because queue submissions [automatically make host memory visible to the device](synchronization.md#synchronization-submission-host-writes), there would not be a need for a memory barrier before using the results of this copy operation in `pCopyImageToImageInfo->dstImage` on the device.                                                                                                                                                                                                          |
+-----------------------------------+----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+

#### Valid Usage (Implicit)

- VUID-vkCopyImageToImage-device-parameter\
  `device` **must** be a valid [VkDevice](devsandqueues.md#VkDevice) handle

- VUID-vkCopyImageToImage-pCopyImageToImageInfo-parameter\
  `pCopyImageToImageInfo` **must** be a valid pointer to a valid [VkCopyImageToImageInfo](#VkCopyImageToImageInfo) structure

#### Return Codes

[Success](fundamentals.md#fundamentals-successcodes)

: - [VK_SUCCESS](fundamentals.md#VkResult)

[Failure](fundamentals.md#fundamentals-errorcodes)

: - [VK_ERROR_INITIALIZATION_FAILED](fundamentals.md#VkResult)

  - [VK_ERROR_MEMORY_MAP_FAILED](fundamentals.md#VkResult)

  - [VK_ERROR_OUT_OF_DEVICE_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_OUT_OF_HOST_MEMORY](fundamentals.md#VkResult)

  - [VK_ERROR_UNKNOWN](fundamentals.md#VkResult)

  - [VK_ERROR_VALIDATION_FAILED](fundamentals.md#VkResult)

The `VkCopyImageToImageInfo` structure is defined as:

    // Provided by VK_VERSION_1_4
    typedef struct VkCopyImageToImageInfo {
        VkStructureType         sType;
        const void*             pNext;
        VkHostImageCopyFlags    flags;
        VkImage                 srcImage;
        VkImageLayout           srcImageLayout;
        VkImage                 dstImage;
        VkImageLayout           dstImageLayout;
        uint32_t                regionCount;
        const VkImageCopy2*     pRegions;
    } VkCopyImageToImageInfo;

    // Provided by VK_EXT_host_image_copy
    // Equivalent to VkCopyImageToImageInfo
    typedef VkCopyImageToImageInfo VkCopyImageToImageInfoEXT;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `flags` is a bitmask of [VkHostImageCopyFlagBits](#VkHostImageCopyFlagBits) values describing additional copy parameters.

- `srcImage` is the source image.

- `srcImageLayout` is the layout of the source image subresources for the copy.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the copy.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkImageCopy2](#VkImageCopy2) structures specifying the regions to copy.

`vkCopyImageToImage` does not check whether the device memory associated with `srcImage` or `dstImage` is currently in use before performing the copy. The application **must** guarantee that any previously submitted command that writes to the copy regions has completed before the host performs the copy.

#### Valid Usage

- VUID-VkCopyImageToImageInfo-srcImage-09069\
  `srcImage` and `dstImage` **must** have been created with identical image creation parameters

- VUID-VkCopyImageToImageInfo-pRegions-12476\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, as specified by `pRegions` and accessed according to [Copy Image Addressing](#copies-images-addressing)

- VUID-VkCopyImageToImageInfo-pRegions-12477\
  Each memory location accessed by this command **must** not be accessed by more than one destination region, as specified by `pRegions` and accessed according to [Copy Image Addressing](#copies-images-addressing)

<!-- -->

- VUID-VkCopyImageToImageInfo-srcImage-09109\
  If `srcImage` is sparse then all memory ranges accessed by the copy command **must** be bound as described in [Binding Resource Memory](sparsemem.md#sparsememory-resource-binding)

- VUID-VkCopyImageToImageInfo-srcImage-09111\
  If the stencil aspect of `srcImage` is accessed, and `srcImage` was not created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToImageInfo-srcImage-09112\
  If the stencil aspect of `srcImage` is accessed, and `srcImage` was created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `srcImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToImageInfo-srcImage-09113\
  If non-stencil aspects of `srcImage` are accessed, `srcImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToImageInfo-srcOffset-09114\
  If `flags` contains [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), the `x`, `y`, and `z` members of the `srcOffset` member of each element of `pRegions` **must** be `0`

- VUID-VkCopyImageToImageInfo-srcImage-09115\
  If `flags` contains [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), the `extent` member of each element of `pRegions` **must** equal the extents of `srcImage` identified by `srcSubresource`

<!-- -->

- VUID-VkCopyImageToImageInfo-srcImage-07966\
  If `srcImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyImageToImageInfo-srcSubresource-07967\
  The `srcSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkCopyImageToImageInfo-srcSubresource-07968\
  If `srcSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `srcSubresource.baseArrayLayer` + `srcSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkCopyImageToImageInfo-srcImage-07969\
  `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-VkCopyImageToImageInfo-srcSubresource-07971\
  For each element of `pRegions`, `srcOffset.x` and (`extent.width` + `srcOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `srcSubresource` of `srcImage`

- VUID-VkCopyImageToImageInfo-srcSubresource-07972\
  For each element of `pRegions`, `srcOffset.y` and (`extent.height` + `srcOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `srcSubresource` of `srcImage`

<!-- -->

- VUID-VkCopyImageToImageInfo-srcImage-07979\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.y` **must** be `0` and `extent.height` **must** be `1`

- VUID-VkCopyImageToImageInfo-srcOffset-09104\
  For each element of `pRegions`, `srcOffset.z` and (`extent.depth` + `srcOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `srcSubresource` of `srcImage`

- VUID-VkCopyImageToImageInfo-srcImage-07980\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.z` **must** be `0` and `extent.depth` **must** be `1`

- VUID-VkCopyImageToImageInfo-srcImage-07274\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `srcOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcOffset-10051\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `srcOffset.x` does not equal the width of the subresource specified by `srcSubresource`, `srcOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcImage-07275\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `srcOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcOffset-10052\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `srcOffset.y` does not equal the height of the subresource specified by `srcSubresource`, `srcOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcImage-07276\
  For each element of `pRegions`, `srcOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcImage-00207\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `srcOffset.x` and `extent.width` does not equal the width of the subresource specified by `srcSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcOffset-10053\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `srcOffset.x` and `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcOffset-10054\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `srcOffset.x` and `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcOffset-10055\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `srcOffset.x` and `extent.height` does not equal the width of the subresource specified by `srcSubresource`, `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcImage-00208\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `srcOffset.y` and `extent.height` does not equal the height of the subresource specified by `srcSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcOffset-10056\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `srcOffset.y` and `extent.width` does not equal the height of the subresource specified by `srcSubresource`, `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcOffset-10057\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `srcOffset.y` and `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcOffset-10058\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `srcOffset.y` and `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcImage-00209\
  For each element of `pRegions`, if the sum of `srcOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `srcImage`

- VUID-VkCopyImageToImageInfo-srcSubresource-09105\
  For each element of `pRegions`, `srcSubresource.aspectMask` **must** specify aspects present in `srcImage`

- VUID-VkCopyImageToImageInfo-srcImage-07981\
  If `srcImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `srcSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-VkCopyImageToImageInfo-srcImage-07983\
  If `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each element of `pRegions`, `srcSubresource.baseArrayLayer` **must** be `0` and `srcSubresource.layerCount` **must** be `1`

<!-- -->

- VUID-VkCopyImageToImageInfo-dstImage-09109\
  If `dstImage` is sparse then all memory ranges accessed by the copy command **must** be bound as described in [Binding Resource Memory](sparsemem.md#sparsememory-resource-binding)

- VUID-VkCopyImageToImageInfo-dstImage-09111\
  If the stencil aspect of `dstImage` is accessed, and `dstImage` was not created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `dstImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToImageInfo-dstImage-09112\
  If the stencil aspect of `dstImage` is accessed, and `dstImage` was created with [separate stencil usage](resources.md#VkImageStencilUsageCreateInfo), `dstImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToImageInfo-dstImage-09113\
  If non-stencil aspects of `dstImage` are accessed, `dstImage` **must** have been created with the [VK_IMAGE_USAGE_HOST_TRANSFER_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyImageToImageInfo-dstOffset-09114\
  If `flags` contains [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), the `x`, `y`, and `z` members of the `dstOffset` member of each element of `pRegions` **must** be `0`

- VUID-VkCopyImageToImageInfo-dstImage-09115\
  If `flags` contains [VK_HOST_IMAGE_COPY_MEMCPY_BIT](#VkHostImageCopyFlagBitsEXT), the `extent` member of each element of `pRegions` **must** equal the extents of `dstImage` identified by `dstSubresource`

<!-- -->

- VUID-VkCopyImageToImageInfo-dstImage-07966\
  If `dstImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkCopyImageToImageInfo-dstSubresource-07967\
  The `dstSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyImageToImageInfo-dstSubresource-07968\
  If `dstSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `dstSubresource.baseArrayLayer` + `dstSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyImageToImageInfo-dstImage-07969\
  `dstImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

<!-- -->

- VUID-VkCopyImageToImageInfo-dstSubresource-07971\
  For each element of `pRegions`, `dstOffset.x` and (`extent.width` + `dstOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `dstSubresource` of `dstImage`

- VUID-VkCopyImageToImageInfo-dstSubresource-07972\
  For each element of `pRegions`, `dstOffset.y` and (`extent.height` + `dstOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `dstSubresource` of `dstImage`

<!-- -->

- VUID-VkCopyImageToImageInfo-dstImage-07979\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.y` **must** be `0` and `extent.height` **must** be `1`

- VUID-VkCopyImageToImageInfo-dstOffset-09104\
  For each element of `pRegions`, `dstOffset.z` and (`extent.depth` + `dstOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `dstSubresource` of `dstImage`

- VUID-VkCopyImageToImageInfo-dstImage-07980\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.z` **must** be `0` and `extent.depth` **must** be `1`

- VUID-VkCopyImageToImageInfo-dstImage-07274\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `dstOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstOffset-10051\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `dstOffset.x` does not equal the width of the subresource specified by `dstSubresource`, `dstOffset.x` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstImage-07275\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), `dstOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstOffset-10052\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR) or [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and `dstOffset.y` does not equal the height of the subresource specified by `dstSubresource`, `dstOffset.y` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstImage-07276\
  For each element of `pRegions`, `dstOffset.z` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstImage-00207\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `dstOffset.x` and `extent.width` does not equal the width of the subresource specified by `dstSubresource`, `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstOffset-10053\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `dstOffset.x` and `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstOffset-10054\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `dstOffset.x` and `extent.width` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstOffset-10055\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `dstOffset.x` and `extent.height` does not equal the width of the subresource specified by `dstSubresource`, `extent.height` **must** be a multiple of the [texel block extent width](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstImage-00208\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), and the sum of `dstOffset.y` and `extent.height` does not equal the height of the subresource specified by `dstSubresource`, `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstOffset-10056\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the sum of `dstOffset.y` and `extent.width` does not equal the height of the subresource specified by `dstSubresource`, `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstOffset-10057\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `dstOffset.y` and `extent.height` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstOffset-10058\
  For each element of `pRegions`, if [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)::`transform` is equal to [VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR](VK_KHR_surface/wsi.md#VkSurfaceTransformFlagBitsKHR), the difference of `dstOffset.y` and `extent.width` **must** be a multiple of the [texel block extent height](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstImage-00209\
  For each element of `pRegions`, if the sum of `dstOffset.z` and `extent.depth` does not equal the depth of the subresource specified by `srcSubresource`, `extent.depth` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyImageToImageInfo-dstSubresource-09105\
  For each element of `pRegions`, `dstSubresource.aspectMask` **must** specify aspects present in `dstImage`

- VUID-VkCopyImageToImageInfo-dstImage-07981\
  If `dstImage` has a [multi-planar format](formats.md#formats-multiplanar), then for each element of `pRegions`, `dstSubresource.aspectMask` **must** be a single valid [multi-planar aspect mask](formats.md#formats-multiplanar-image-aspect) bit

- VUID-VkCopyImageToImageInfo-dstImage-07983\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each element of `pRegions`, `dstSubresource.baseArrayLayer` **must** be `0` and `dstSubresource.layerCount` **must** be `1`

- VUID-VkCopyImageToImageInfo-srcImageLayout-09070\
  `srcImageLayout` **must** specify the current layout of the image subresources of `srcImage` specified in `pRegions`

- VUID-VkCopyImageToImageInfo-dstImageLayout-09071\
  `dstImageLayout` **must** specify the current layout of the image subresources of `dstImage` specified in `pRegions`

- VUID-VkCopyImageToImageInfo-srcImageLayout-09072\
  `srcImageLayout` **must** be one of the image layouts returned in [VkPhysicalDeviceHostImageCopyProperties](limits.md#VkPhysicalDeviceHostImageCopyProperties)::`pCopySrcLayouts`

- VUID-VkCopyImageToImageInfo-dstImageLayout-09073\
  `dstImageLayout` **must** be one of the image layouts returned in [VkPhysicalDeviceHostImageCopyProperties](limits.md#VkPhysicalDeviceHostImageCopyProperties)::`pCopyDstLayouts`

#### Valid Usage (Implicit)

- VUID-VkCopyImageToImageInfo-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_IMAGE_TO_IMAGE_INFO](fundamentals.md#VkStructureType)

- VUID-VkCopyImageToImageInfo-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyImageToImageInfo-flags-parameter\
  If `flags` is not `0`, `flags` **must** be a valid combination of [VkHostImageCopyFlagBits](#VkHostImageCopyFlagBits) values

- VUID-VkCopyImageToImageInfo-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyImageToImageInfo-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkCopyImageToImageInfo-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyImageToImageInfo-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkCopyImageToImageInfo-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkImageCopy2](#VkImageCopy2) structures

- VUID-VkCopyImageToImageInfo-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-VkCopyImageToImageInfo-commonparent\
  Both of `dstImage`, and `srcImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

## Indirect Copies

An application can use indirect copies when the copy parameters are not known during the command buffer creation time.

To copy data between two memory regions by specifying copy parameters indirectly in memory, call:

    // Provided by VK_KHR_copy_memory_indirect
    void vkCmdCopyMemoryIndirectKHR(
        VkCommandBuffer                             commandBuffer,
        const VkCopyMemoryIndirectInfoKHR*          pCopyMemoryIndirectInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyMemoryIndirectInfo` is a pointer to a [VkCopyMemoryIndirectInfoKHR](#VkCopyMemoryIndirectInfoKHR) structure containing the copy parameters, including the number of copies to execute and a strided array of [VkCopyMemoryIndirectCommandKHR](#VkCopyMemoryIndirectCommandKHR) structures.

Each region specified in the memory referenced by `pCopyMemoryIndirectInfo->copyAddressRange` is copied from the source region to the specified destination region.

### Valid Usage

- VUID-vkCmdCopyMemoryIndirectKHR-indirectMemoryCopy-10935\
  The [`indirectMemoryCopy`](features.md#features-indirectMemoryCopy) feature **must** be enabled

- VUID-vkCmdCopyMemoryIndirectKHR-commandBuffer-10936\
  The [VkCommandPool](cmdbuffers.md#VkCommandPool) that `commandBuffer` was allocated from **must** support at least one of the queue types specified in [VkPhysicalDeviceCopyMemoryIndirectPropertiesKHR](limits.md#VkPhysicalDeviceCopyMemoryIndirectPropertiesKHR)::`supportedQueues`

- VUID-vkCmdCopyMemoryIndirectKHR-commandBuffer-10937\
  `commandBuffer` must not be a protected command buffer

### Valid Usage (Implicit)

- VUID-vkCmdCopyMemoryIndirectKHR-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyMemoryIndirectKHR-pCopyMemoryIndirectInfo-parameter\
  `pCopyMemoryIndirectInfo` **must** be a valid pointer to a valid [VkCopyMemoryIndirectInfoKHR](#VkCopyMemoryIndirectInfoKHR) structure

- VUID-vkCmdCopyMemoryIndirectKHR-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyMemoryIndirectKHR-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyMemoryIndirectKHR-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyMemoryIndirectKHR-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyMemoryIndirectKHR-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyMemoryIndirectKHR is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The [VkCopyMemoryIndirectInfoKHR](#VkCopyMemoryIndirectInfoKHR) structure is defined as:

    // Provided by VK_KHR_copy_memory_indirect
    typedef struct VkCopyMemoryIndirectInfoKHR {
        VkStructureType                   sType;
        const void*                       pNext;
        VkAddressCopyFlagsKHR             srcCopyFlags;
        VkAddressCopyFlagsKHR             dstCopyFlags;
        uint32_t                          copyCount;
        VkStridedDeviceAddressRangeKHR    copyAddressRange;
    } VkCopyMemoryIndirectInfoKHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcCopyFlags` is a [VkAddressCopyFlagsKHR](#VkAddressCopyFlagsKHR) value defining the copy flags for the source address range.

- `dstCopyFlags` is a [VkAddressCopyFlagsKHR](#VkAddressCopyFlagsKHR) value defining the copy flags for the destination address range.

- `copyCount` is the number of copies to execute, and **can** be zero.

- `copyAddressRange` is a memory region specifying the copy parameters. It is laid out as an array of [VkCopyMemoryIndirectCommandKHR](#VkCopyMemoryIndirectCommandKHR) structures.

### Valid Usage

- VUID-VkCopyMemoryIndirectInfoKHR-srcCopyFlags-10938\
  If `srcCopyFlags` contains [VK_ADDRESS_COPY_SPARSE_BIT_KHR](#VkAddressCopyFlagBitsKHR), the source memory regions accessed **must** be [bound to memory](sparsemem.md#sparsememory)

- VUID-VkCopyMemoryIndirectInfoKHR-dstCopyFlags-10939\
  If `dstCopyFlags` contains [VK_ADDRESS_COPY_SPARSE_BIT_KHR](#VkAddressCopyFlagBitsKHR), the destination memory regions accessed **must** be [bound to memory](sparsemem.md#sparsememory)

- VUID-VkCopyMemoryIndirectInfoKHR-srcCopyFlags-10940\
  `srcCopyFlags` **must** not contain [VK_ADDRESS_COPY_PROTECTED_BIT_KHR](#VkAddressCopyFlagBitsKHR)

- VUID-VkCopyMemoryIndirectInfoKHR-dstCopyFlags-10941\
  `dstCopyFlags` **must** not contain [VK_ADDRESS_COPY_PROTECTED_BIT_KHR](#VkAddressCopyFlagBitsKHR)

- VUID-VkCopyMemoryIndirectInfoKHR-copyAddressRange-10942\
  `copyAddressRange.address` **must** be 4 byte aligned

- VUID-VkCopyMemoryIndirectInfoKHR-copyAddressRange-10943\
  `copyAddressRange.stride` **must** be a multiple of `4` and **must** be greater than or equal to sizeof([VkCopyMemoryIndirectCommandKHR](#VkCopyMemoryIndirectCommandKHR))

- VUID-VkCopyMemoryIndirectInfoKHR-copyCount-10944\
  `copyCount` **must** be less than or equal to `copyAddressRange.size` / `copyAddressRange.stride`

- VUID-VkCopyMemoryIndirectInfoKHR-copyAddressRange-10945\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, and **must** not be accessed by more than one destination region, as specified in `copyAddressRange`

- VUID-VkCopyMemoryIndirectInfoKHR-copyAddressRange-12210\
  `copyAddressRange` **must** be a device address range allocated to the application from a buffer created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

### Valid Usage (Implicit)

- VUID-VkCopyMemoryIndirectInfoKHR-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_MEMORY_INDIRECT_INFO_KHR](fundamentals.md#VkStructureType)

- VUID-VkCopyMemoryIndirectInfoKHR-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyMemoryIndirectInfoKHR-srcCopyFlags-parameter\
  If `srcCopyFlags` is not `0`, `srcCopyFlags` **must** be a valid combination of [VkAddressCopyFlagBitsKHR](#VkAddressCopyFlagBitsKHR) values

- VUID-VkCopyMemoryIndirectInfoKHR-dstCopyFlags-parameter\
  If `dstCopyFlags` is not `0`, `dstCopyFlags` **must** be a valid combination of [VkAddressCopyFlagBitsKHR](#VkAddressCopyFlagBitsKHR) values

The structure describing source and destination memory regions, `VkCopyMemoryIndirectCommandKHR` is defined as:

    // Provided by VK_KHR_copy_memory_indirect
    typedef struct VkCopyMemoryIndirectCommandKHR {
        VkDeviceAddress    srcAddress;
        VkDeviceAddress    dstAddress;
        VkDeviceSize       size;
    } VkCopyMemoryIndirectCommandKHR;

    // Provided by VK_NV_copy_memory_indirect
    // Equivalent to VkCopyMemoryIndirectCommandKHR
    typedef VkCopyMemoryIndirectCommandKHR VkCopyMemoryIndirectCommandNV;

- `srcAddress` is the starting address of the source device memory to copy from.

- `dstAddress` is the starting address of the destination device memory to copy to.

- `size` is the size of the copy in bytes.

### Valid Usage

- VUID-VkCopyMemoryIndirectCommandKHR-srcAddress-10958\
  The `srcAddress` **must** be 4 byte aligned

- VUID-VkCopyMemoryIndirectCommandKHR-dstAddress-10959\
  The `dstAddress` **must** be 4 byte aligned

- VUID-VkCopyMemoryIndirectCommandKHR-size-10960\
  The `size` **must** be 4 byte aligned

- VUID-VkCopyMemoryIndirectCommandKHR-srcAddress-10961\
  The memory in range \[`srcAddress`, `srcAddress` + `size` - 1\] **must** be within the bounds of the memory allocation backing `srcAddress`

- VUID-VkCopyMemoryIndirectCommandKHR-dstAddress-10962\
  The memory in range \[`dstAddress`, `dstAddress` + `size` - 1\] **must** be within the bounds of the memory allocation backing `dstAddress`

- VUID-VkCopyMemoryIndirectCommandKHR-srcAddress-12211\
  The range of memory defined by `srcAddress` and `size` **must** be a device address range allocated to the application from a buffer created with the [VK_BUFFER_USAGE_TRANSFER_SRC_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-VkCopyMemoryIndirectCommandKHR-dstAddress-12212\
  The range of memory defined by `dstAddress` and `size` **must** be a device address range allocated to the application from a buffer created with the [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

### Valid Usage (Implicit)

- VUID-VkCopyMemoryIndirectCommandKHR-srcAddress-parameter\
  `srcAddress` **must** be a valid `VkDeviceAddress` value

- VUID-VkCopyMemoryIndirectCommandKHR-dstAddress-parameter\
  `dstAddress` **must** be a valid `VkDeviceAddress` value

Bits which **can** be set in a [VkAddressCopyFlagsKHR](#VkAddressCopyFlagsKHR) mask are:

    // Provided by VK_KHR_copy_memory_indirect
    typedef enum VkAddressCopyFlagBitsKHR {
        VK_ADDRESS_COPY_DEVICE_LOCAL_BIT_KHR = 0x00000001,
        VK_ADDRESS_COPY_SPARSE_BIT_KHR = 0x00000002,
        VK_ADDRESS_COPY_PROTECTED_BIT_KHR = 0x00000004,
    } VkAddressCopyFlagBitsKHR;

- [VK_ADDRESS_COPY_DEVICE_LOCAL_BIT_KHR](#VkAddressCopyFlagBitsKHR) specifies that the address range is expected to be resident in device local memory. Specifying this value is optional, but **may** lead to improved performance if set accurately.

- [VK_ADDRESS_COPY_PROTECTED_BIT_KHR](#VkAddressCopyFlagBitsKHR) specifies that the address range is allocated from protected memory.

- [VK_ADDRESS_COPY_SPARSE_BIT_KHR](#VkAddressCopyFlagBitsKHR) specifies that the address range may not be fully bound to physical memory when accessed.

<!-- -->

    // Provided by VK_KHR_copy_memory_indirect
    typedef VkFlags VkAddressCopyFlagsKHR;

`VkAddressCopyFlagsKHR` is a bitmask type for setting a mask of zero or more [VkAddressCopyFlagBitsKHR](#VkAddressCopyFlagBitsKHR).

To copy data between two memory regions by specifying copy parameters indirectly in memory, call:

    // Provided by VK_NV_copy_memory_indirect
    void vkCmdCopyMemoryIndirectNV(
        VkCommandBuffer                             commandBuffer,
        VkDeviceAddress                             copyBufferAddress,
        uint32_t                                    copyCount,
        uint32_t                                    stride);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `copyBufferAddress` is the memory address specifying the copy parameters. It is laid out as an array of [VkCopyMemoryIndirectCommandNV](#VkCopyMemoryIndirectCommandNV) structures.

- `copyCount` is the number of copies to execute, and **can** be zero.

- `stride` is the stride in bytes between successive sets of copy parameters.

Each region read from `copyBufferAddress` is copied from the source region to the specified destination region.

### Valid Usage

- VUID-vkCmdCopyMemoryIndirectNV-None-07653\
  The [`indirectCopy`](features.md#features-indirectCopy) feature **must** be enabled

- VUID-vkCmdCopyMemoryIndirectNV-copyBufferAddress-07654\
  `copyBufferAddress` **must** be 4 byte aligned

- VUID-vkCmdCopyMemoryIndirectNV-stride-07655\
  `stride` **must** be a multiple of `4` and **must** be greater than or equal to sizeof([VkCopyMemoryIndirectCommandNV](#VkCopyMemoryIndirectCommandNV))

- VUID-vkCmdCopyMemoryIndirectNV-commandBuffer-07656\
  The [VkCommandPool](cmdbuffers.md#VkCommandPool) that `commandBuffer` was allocated from **must** support at least one of the queue types specified in [VkPhysicalDeviceCopyMemoryIndirectPropertiesKHR](limits.md#VkPhysicalDeviceCopyMemoryIndirectPropertiesKHR)::`supportedQueues`

- VUID-vkCmdCopyMemoryIndirectNV-copyBufferAddress-10946\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, and **must** not be accessed by more than one destination region, as specified in `copyBufferAddress`

### Valid Usage (Implicit)

- VUID-vkCmdCopyMemoryIndirectNV-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyMemoryIndirectNV-copyBufferAddress-parameter\
  `copyBufferAddress` **must** be a valid `VkDeviceAddress` value

- VUID-vkCmdCopyMemoryIndirectNV-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyMemoryIndirectNV-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyMemoryIndirectNV-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyMemoryIndirectNV-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyMemoryIndirectNV-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyMemoryIndirectNV is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To copy data from a memory region to an image object by specifying copy parameters in memory, call:

    // Provided by VK_KHR_copy_memory_indirect
    void vkCmdCopyMemoryToImageIndirectKHR(
        VkCommandBuffer                             commandBuffer,
        const VkCopyMemoryToImageIndirectInfoKHR*   pCopyMemoryToImageIndirectInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyMemoryToImageIndirectInfo` is a pointer to a [VkCopyMemoryToImageIndirectInfoKHR](#VkCopyMemoryToImageIndirectInfoKHR) structure which contains the copy parameters, including the number of copies to execute and a strided array of [VkCopyMemoryToImageIndirectCommandKHR](#VkCopyMemoryToImageIndirectCommandKHR) structures.

Each region specified in the memory referenced by `pCopyMemoryToImageIndirectInfo->copyAddressRange` is copied from the source region to an image region in the destination image. If the destination image is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), the starting slice and number of slices to copy are specified in `pImageSubresources->baseArrayLayer` and `pImageSubresources->layerCount` respectively as `imageOffset` and `imageExtent` from [VkCopyMemoryToImageIndirectCommandKHR](#VkCopyMemoryToImageIndirectCommandKHR) are only available at device execution time.

### Valid Usage

- VUID-vkCmdCopyMemoryToImageIndirectKHR-indirectMemoryToImageCopy-10947\
  The [`indirectMemoryToImageCopy`](features.md#features-indirectMemoryToImageCopy) feature **must** be enabled

- VUID-vkCmdCopyMemoryToImageIndirectKHR-commandBuffer-10948\
  The [VkCommandPool](cmdbuffers.md#VkCommandPool) that `commandBuffer` was allocated from **must** support at least one of the queue types specified in [VkPhysicalDeviceCopyMemoryIndirectPropertiesKHR](limits.md#VkPhysicalDeviceCopyMemoryIndirectPropertiesKHR)::`supportedQueues`

- VUID-vkCmdCopyMemoryToImageIndirectKHR-commandBuffer-10949\
  `commandBuffer` must not be a protected command buffer

### Valid Usage (Implicit)

- VUID-vkCmdCopyMemoryToImageIndirectKHR-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyMemoryToImageIndirectKHR-pCopyMemoryToImageIndirectInfo-parameter\
  `pCopyMemoryToImageIndirectInfo` **must** be a valid pointer to a valid [VkCopyMemoryToImageIndirectInfoKHR](#VkCopyMemoryToImageIndirectInfoKHR) structure

- VUID-vkCmdCopyMemoryToImageIndirectKHR-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyMemoryToImageIndirectKHR-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyMemoryToImageIndirectKHR-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyMemoryToImageIndirectKHR-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyMemoryToImageIndirectKHR-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyMemoryToImageIndirectKHR is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The [VkCopyMemoryToImageIndirectInfoKHR](#VkCopyMemoryToImageIndirectInfoKHR) structure is defined as:

    // Provided by VK_KHR_copy_memory_indirect
    typedef struct VkCopyMemoryToImageIndirectInfoKHR {
        VkStructureType                    sType;
        const void*                        pNext;
        VkAddressCopyFlagsKHR              srcCopyFlags;
        uint32_t                           copyCount;
        VkStridedDeviceAddressRangeKHR     copyAddressRange;
        VkImage                            dstImage;
        VkImageLayout                      dstImageLayout;
        const VkImageSubresourceLayers*    pImageSubresources;
    } VkCopyMemoryToImageIndirectInfoKHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcCopyFlags` is a [VkAddressCopyFlagsKHR](#VkAddressCopyFlagsKHR) value defining the copy flags for the source address range.

- `copyCount` is the number of copies to execute, and **can** be zero.

- `copyAddressRange` is a memory region specifying the copy parameters. It is laid out as an array of [VkCopyMemoryToImageIndirectCommandKHR](#VkCopyMemoryToImageIndirectCommandKHR) structures.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the copy.

- `pImageSubresources` is a pointer to an array of `copyCount` [VkImageSubresourceLayers](#VkImageSubresourceLayers) structures, specifying the image subresources of the destination image data for the copy operation.

### Valid Usage

- VUID-VkCopyMemoryToImageIndirectInfoKHR-srcCopyFlags-10950\
  If `srcCopyFlags` contains [VK_ADDRESS_COPY_SPARSE_BIT_KHR](#VkAddressCopyFlagBitsKHR), the source memory regions accessed **must** be [bound to memory](sparsemem.md#sparsememory)

- VUID-VkCopyMemoryToImageIndirectInfoKHR-copyCount-10951\
  `copyCount` **must** be less than or equal to `copyAddressRange.size` / `copyAddressRange.stride`

- VUID-VkCopyMemoryToImageIndirectInfoKHR-copyAddressRange-10952\
  `copyAddressRange.address` **must** be 4 byte aligned

- VUID-VkCopyMemoryToImageIndirectInfoKHR-copyAddressRange-10953\
  `copyAddressRange.stride` **must** be a multiple of `4` and **must** be greater than or equal to sizeof([VkCopyMemoryToImageIndirectCommandKHR](#VkCopyMemoryToImageIndirectCommandKHR))

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-10955\
  The format features of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_COPY_IMAGE_INDIRECT_DST_BIT_KHR](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-VkCopyMemoryToImageIndirectInfoKHR-copyAddressRange-12213\
  `copyAddressRange` **must** be a device address range allocated to the application from a buffer created with the [VK_BUFFER_USAGE_INDIRECT_BUFFER_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

<!-- -->

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-07661\
  `dstImage` **must** not be a protected image

- VUID-VkCopyMemoryToImageIndirectInfoKHR-aspectMask-07662\
  The `aspectMask` member for every subresource in `pImageSubresources` **must** only have a single bit set

- VUID-VkCopyMemoryToImageIndirectInfoKHR-aspectMask-12287\
  The `aspectMask` member for every subresource in `pImageSubresources` **must** specify an aspect present in `dstImage`

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-07664\
  `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-07665\
  If `dstImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

<!-- -->

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-07973\
  `dstImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImageLayout-07667\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` at the time this command is executed on a `VkDevice`

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImageLayout-07669\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-VkCopyMemoryToImageIndirectInfoKHR-mipLevel-07670\
  The specified `mipLevel` of each region in `pImageSubresources` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-12288\
  If `dstImage` is not of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and the specified `layerCount` of each region in `pImageSubresources` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the specified `baseArrayLayer` + `layerCount` of each region in `pImageSubresources` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-12289\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and the specified `layerCount` of each region in `pImageSubresources` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), for each destination region, (`imageSubresource.baseArrayLayer` + `imageSubresource.layerCount`) **must** be less than or equal to the depth of the specified subresource

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-12290\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and the specified `layerCount` of each region in `pImageSubresources` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), for each destination region, if (`imageSubresource.baseArrayLayer` + `imageSubresource.layerCount`) does not equal the depth of the specified subresource, `imageSubresource.layerCount` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-12291\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each destination region, `imageSubresource.baseArrayLayer` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-12292\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each destination region, `imageSubresource.baseArrayLayer` **must** be less than the depth of the specified subresource

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-07673\
  `dstImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

- VUID-VkCopyMemoryToImageIndirectInfoKHR-commandBuffer-07674\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), for each region, the `aspectMask` member of `pImageSubresources` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-10974\
  The format features of `dstImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkCopyMemoryToImageIndirectInfoKHR-copyAddressRange-10975\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, and **must** not be accessed by more than one destination region, as specified in `copyAddressRange` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

### Valid Usage (Implicit)

- VUID-VkCopyMemoryToImageIndirectInfoKHR-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_MEMORY_TO_IMAGE_INDIRECT_INFO_KHR](fundamentals.md#VkStructureType)

- VUID-VkCopyMemoryToImageIndirectInfoKHR-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyMemoryToImageIndirectInfoKHR-srcCopyFlags-parameter\
  If `srcCopyFlags` is not `0`, `srcCopyFlags` **must** be a valid combination of [VkAddressCopyFlagBitsKHR](#VkAddressCopyFlagBitsKHR) values

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkCopyMemoryToImageIndirectInfoKHR-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkCopyMemoryToImageIndirectInfoKHR-pImageSubresources-parameter\
  `pImageSubresources` **must** be a valid pointer to an array of `copyCount` valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structures

- VUID-VkCopyMemoryToImageIndirectInfoKHR-copyCount-arraylength\
  `copyCount` **must** be greater than `0`

The structure describing source and destination memory regions, `VkCopyMemoryToImageIndirectCommandKHR` is defined as:

    // Provided by VK_KHR_copy_memory_indirect
    typedef struct VkCopyMemoryToImageIndirectCommandKHR {
        VkDeviceAddress             srcAddress;
        uint32_t                    bufferRowLength;
        uint32_t                    bufferImageHeight;
        VkImageSubresourceLayers    imageSubresource;
        VkOffset3D                  imageOffset;
        VkExtent3D                  imageExtent;
    } VkCopyMemoryToImageIndirectCommandKHR;

    // Provided by VK_NV_copy_memory_indirect
    // Equivalent to VkCopyMemoryToImageIndirectCommandKHR
    typedef VkCopyMemoryToImageIndirectCommandKHR VkCopyMemoryToImageIndirectCommandNV;

- `srcAddress` is the starting address of the source device memory to copy from.

- `bufferRowLength` and `bufferImageHeight` specify in texels a subregion of a larger two- or three-dimensional image in buffer memory, and control the addressing calculations. If either of these values is zero, that aspect of the buffer memory is considered to be tightly packed according to the `imageExtent`.

- `imageSubresource` is a [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure used to specify the specific image subresources of the image used for the destination image data, which **must** match the value specified in the corresponding index of the `pCopyMemoryToImageIndirectInfo->pImageSubresources` array of [vkCmdCopyMemoryToImageIndirectKHR](#vkCmdCopyMemoryToImageIndirectKHR) during command recording.

- `imageOffset` selects the initial `x`, `y`, `z` offsets in texels of the sub-region of the destination image data.

- `imageExtent` is the size in texels of the destination image in `width`, `height` and `depth`.

### Valid Usage

- VUID-VkCopyMemoryToImageIndirectCommandKHR-srcAddress-10963\
  The `srcAddress` **must** be 4 byte aligned

- VUID-VkCopyMemoryToImageIndirectCommandKHR-dstImage-12282\
  If `dstImage` does not have either a depth/stencil format or a [multi-planar format](formats.md#formats-requiring-sampler-ycbcr-conversion), `srcAddress` **must** be a multiple of the [texel block size](formats.md#formats-compatibility-classes)

- VUID-VkCopyMemoryToImageIndirectCommandKHR-dstImage-12283\
  If `dstImage` has a [multi-planar format](formats.md#formats-requiring-sampler-ycbcr-conversion), `srcAddress` **must** be a multiple of the element size of the compatible format for the format and the `aspectMask` of the `imageSubresource` as defined in [Compatible Formats of Planes of Multi-Planar Formats](formats.md#formats-compatible-planes)

- VUID-VkCopyMemoryToImageIndirectCommandKHR-bufferRowLength-10964\
  `bufferRowLength` **must** be `0`, or greater than or equal to the `width` member of `imageExtent`

- VUID-VkCopyMemoryToImageIndirectCommandKHR-bufferImageHeight-10965\
  `bufferImageHeight` **must** be `0`, or greater than or equal to the `height` member of `imageExtent`

- VUID-VkCopyMemoryToImageIndirectCommandKHR-imageOffset-10966\
  `imageOffset` **must** specify a valid offset in the destination image

- VUID-VkCopyMemoryToImageIndirectCommandKHR-imageExtent-10967\
  `imageExtent` **must** specify a valid region in the destination image and **can** be `0`

- VUID-VkCopyMemoryToImageIndirectCommandKHR-srcAddress-10968\
  The memory allocation backing `srcAddress` **must** be large enough to contain all locations that are accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

- VUID-VkCopyMemoryToImageIndirectCommandKHR-imageOffset-10969\
  The `imageOffset` and `imageExtent` region **must** respect the image transfer granularity requirements of `commandBuffer`'s command pool's queue family, as described in [VkQueueFamilyProperties](devsandqueues.md#VkQueueFamilyProperties)

- VUID-VkCopyMemoryToImageIndirectCommandKHR-imageOffset-10970\
  For each destination region, `imageOffset.x` and (`imageExtent.width` + `imageOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified subresource

- VUID-VkCopyMemoryToImageIndirectCommandKHR-imageOffset-10971\
  For each destination region, `imageOffset.y` and (`imageExtent.height` + `imageOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified subresource

- VUID-VkCopyMemoryToImageIndirectCommandKHR-imageSubresource-12284\
  The members of `imageSubresource` **must** be identical to the members of the [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure specified in the corresponding index of the `pCopyMemoryToImageIndirectInfo->pImageSubresources` array of [vkCmdCopyMemoryToImageIndirectKHR](#vkCmdCopyMemoryToImageIndirectKHR) during command recording

- VUID-VkCopyMemoryToImageIndirectCommandKHR-dstImage-12285\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), `imageOffset.y` **must** be `0` and `imageExtent.height` **must** be `1`

- VUID-VkCopyMemoryToImageIndirectCommandKHR-dstImage-12286\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), `imageOffset.z` **must** be `0` and `imageExtent.depth` **must** be `1`

- VUID-VkCopyMemoryToImageIndirectCommandKHR-srcAddress-12214\
  `srcAddress` **must** be a device address allocated to the application from a buffer created with the [VK_BUFFER_USAGE_TRANSFER_SRC_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

### Valid Usage (Implicit)

- VUID-VkCopyMemoryToImageIndirectCommandKHR-srcAddress-parameter\
  `srcAddress` **must** be a valid `VkDeviceAddress` value

- VUID-VkCopyMemoryToImageIndirectCommandKHR-imageSubresource-parameter\
  `imageSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

To copy data from a memory region to an image object by specifying copy parameters in memory, call:

    // Provided by VK_NV_copy_memory_indirect
    void vkCmdCopyMemoryToImageIndirectNV(
        VkCommandBuffer                             commandBuffer,
        VkDeviceAddress                             copyBufferAddress,
        uint32_t                                    copyCount,
        uint32_t                                    stride,
        VkImage                                     dstImage,
        VkImageLayout                               dstImageLayout,
        const VkImageSubresourceLayers*             pImageSubresources);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `copyBufferAddress` is the address specifying the copy parameters which are laid out in memory as an array of [VkCopyMemoryToImageIndirectCommandNV](#VkCopyMemoryToImageIndirectCommandNV) structures.

- `copyCount` is the number of copies to execute, and **can** be zero.

- `stride` is the byte stride between successive sets of copy parameters.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the copy.

- `pImageSubresources` is a pointer to an array of `copyCount` [VkImageSubresourceLayers](#VkImageSubresourceLayers) structures, specifying the image subresources of the destination image data for the copy operation.

Each region in `copyBufferAddress` is copied from the source memory region to an image region in the destination image. If the destination image is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), the starting slice and number of slices to copy are specified in `pImageSubresources->baseArrayLayer` and `pImageSubresources->layerCount` respectively.

### Valid Usage

- VUID-vkCmdCopyMemoryToImageIndirectNV-None-07660\
  The [`indirectCopy`](features.md#features-indirectCopy) feature **must** be enabled

- VUID-vkCmdCopyMemoryToImageIndirectNV-offset-07676\
  `copyBufferAddress` **must** be 4 byte aligned

- VUID-vkCmdCopyMemoryToImageIndirectNV-stride-07677\
  `stride` **must** be a multiple of `4` and **must** be greater than or equal to sizeof([VkCopyMemoryToImageIndirectCommandNV](#VkCopyMemoryToImageIndirectCommandNV))

- VUID-vkCmdCopyMemoryToImageIndirectNV-commandBuffer-10956\
  The [VkCommandPool](cmdbuffers.md#VkCommandPool) that `commandBuffer` was allocated from **must** support at least one of the queue types specified in [VkPhysicalDeviceCopyMemoryIndirectPropertiesKHR](limits.md#VkPhysicalDeviceCopyMemoryIndirectPropertiesKHR)::`supportedQueues`

<!-- -->

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-07661\
  `dstImage` **must** not be a protected image

- VUID-vkCmdCopyMemoryToImageIndirectNV-aspectMask-07662\
  The `aspectMask` member for every subresource in `pImageSubresources` **must** only have a single bit set

- VUID-vkCmdCopyMemoryToImageIndirectNV-aspectMask-12287\
  The `aspectMask` member for every subresource in `pImageSubresources` **must** specify an aspect present in `dstImage`

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-07664\
  `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-07665\
  If `dstImage` is non-sparse then the image or each specified *disjoint* plane **must** be bound completely and contiguously to a single `VkDeviceMemory` object

<!-- -->

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-07973\
  `dstImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImageLayout-07667\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` at the time this command is executed on a `VkDevice`

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImageLayout-07669\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-vkCmdCopyMemoryToImageIndirectNV-mipLevel-07670\
  The specified `mipLevel` of each region in `pImageSubresources` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-12288\
  If `dstImage` is not of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and the specified `layerCount` of each region in `pImageSubresources` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the specified `baseArrayLayer` + `layerCount` of each region in `pImageSubresources` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-12289\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and the specified `layerCount` of each region in `pImageSubresources` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), for each destination region, (`imageSubresource.baseArrayLayer` + `imageSubresource.layerCount`) **must** be less than or equal to the depth of the specified subresource

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-12290\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and the specified `layerCount` of each region in `pImageSubresources` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), for each destination region, if (`imageSubresource.baseArrayLayer` + `imageSubresource.layerCount`) does not equal the depth of the specified subresource, `imageSubresource.layerCount` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-12291\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each destination region, `imageSubresource.baseArrayLayer` **must** be a multiple of the [texel block extent depth](formats.md#formats-compatibility-classes) of the [VkFormat](formats.md#VkFormat) of `dstImage`

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-12292\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), for each destination region, `imageSubresource.baseArrayLayer` **must** be less than the depth of the specified subresource

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-07673\
  `dstImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

- VUID-vkCmdCopyMemoryToImageIndirectNV-commandBuffer-07674\
  If the queue family used to create the [VkCommandPool](cmdbuffers.md#VkCommandPool) which `commandBuffer` was allocated from does not support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), for each region, the `aspectMask` member of `pImageSubresources` **must** not be [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-10974\
  The format features of `dstImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdCopyMemoryToImageIndirectNV-copyBufferAddress-10975\
  Each memory location accessed by this command **must** not be accessed by both a source region and a destination region, and **must** not be accessed by more than one destination region, as specified in `copyBufferAddress` and accessed according to [Buffer and Image Addressing](#copies-buffers-images-addressing)

### Valid Usage (Implicit)

- VUID-vkCmdCopyMemoryToImageIndirectNV-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyMemoryToImageIndirectNV-copyBufferAddress-parameter\
  `copyBufferAddress` **must** be a valid `VkDeviceAddress` value

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-vkCmdCopyMemoryToImageIndirectNV-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdCopyMemoryToImageIndirectNV-pImageSubresources-parameter\
  `pImageSubresources` **must** be a valid pointer to an array of `copyCount` valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structures

- VUID-vkCmdCopyMemoryToImageIndirectNV-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyMemoryToImageIndirectNV-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyMemoryToImageIndirectNV-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyMemoryToImageIndirectNV-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyMemoryToImageIndirectNV-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdCopyMemoryToImageIndirectNV-copyCount-arraylength\
  `copyCount` **must** be greater than `0`

- VUID-vkCmdCopyMemoryToImageIndirectNV-commonparent\
  Both of `commandBuffer`, and `dstImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyMemoryToImageIndirectNV is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

## Image Copies With Scaling {#copies-imagescaling}

To copy regions of a source image into a destination image, potentially performing format conversion, arbitrary scaling, and filtering, call:

    // Provided by VK_VERSION_1_0
    void vkCmdBlitImage(
        VkCommandBuffer                             commandBuffer,
        VkImage                                     srcImage,
        VkImageLayout                               srcImageLayout,
        VkImage                                     dstImage,
        VkImageLayout                               dstImageLayout,
        uint32_t                                    regionCount,
        const VkImageBlit*                          pRegions,
        VkFilter                                    filter);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `srcImage` is the source image.

- `srcImageLayout` is the layout of the source image subresources for the blit.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the blit.

- `regionCount` is the number of regions to blit.

- `pRegions` is a pointer to an array of [VkImageBlit](#VkImageBlit) structures specifying the regions to blit.

- `filter` is a [VkFilter](samplers.md#VkFilter) specifying the filter to apply if the blits require scaling.

`vkCmdBlitImage` **must** not be used for multisampled source or destination images. Use [vkCmdResolveImage](#vkCmdResolveImage) for this purpose.

As the sizes of the source and destination extents **can** differ in any dimension, texels in the source extent are scaled and filtered to the destination extent. Scaling occurs via the following operations:

- For each destination texel, the integer coordinate of that texel is converted to an unnormalized texture coordinate, using the effective inverse of the equations described in [unnormalized to integer conversion](textures.md#textures-unnormalized-to-integer):

  : u~base~ = i + ½

  : v~base~ = j + ½

  : w~base~ = k + ½

- These base coordinates are then offset by the first destination offset:

  : u~offset~ = u~base~ - x~dst0~

  : v~offset~ = v~base~ - y~dst0~

  : w~offset~ = w~base~ - z~dst0~

  : a~offset~ = a - `baseArrayLayer`~dst~

- The scale is determined from the source and destination regions, and applied to the offset coordinates:

  : scale~u~ = (x~src1~ - x~src0~) / (x~dst1~ - x~dst0~)

  : scale~v~ = (y~src1~ - y~src0~) / (y~dst1~ - y~dst0~)

  : scale~w~ = (z~src1~ - z~src0~) / (z~dst1~ - z~dst0~)

  : u~scaled~ = u~offset~ × scale~u~

  : v~scaled~ = v~offset~ × scale~v~

  : w~scaled~ = w~offset~ × scale~w~

- Finally the source offset is added to the scaled coordinates, to determine the final unnormalized coordinates used to sample from `srcImage`:

  : u = u~scaled~ + x~src0~

  : v = v~scaled~ + y~src0~

  : w = w~scaled~ + z~src0~

  : q = `mipLevel`

  : a = a~offset~ + `baseArrayLayer`~src~

These coordinates are used to sample from the source image, as described in [Image Operations](textures.md#textures), with the filter mode equal to that of `filter`, a mipmap mode of [VK_SAMPLER_MIPMAP_MODE_NEAREST](samplers.md#VkSamplerMipmapMode) and an address mode of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode). Implementations **must** clamp at the edge of the source image, and **may** additionally clamp to the edge of the source region.

The destination offsets form a box which contains all texels which are written. A component in `dstOffsets`\[1\] **can** be smaller than the corresponding component in `dstOffsets`\[0\] and forms the same box as swapped `dstOffsets`. A destination texel exists if the half-texel coordinates u~base~, v~base~ and w~base~ are all contained inside the region.

+-----------------------------------+------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+
|                                   | Due to allowable rounding errors in the generation of the source texture coordinates, it is not always possible to guarantee exactly which source texels will be sampled for a given blit. As rounding errors are implementation-dependent, the exact results of a blitting operation are also implementation-dependent.                                                                                                                                                                                                                                                                                               |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
|                                   | While blitting with equal destination coordinates is not permitted, blitting with source coordinates being equal is. However, the resulting coordinate is integer and will approximately land in-between texels when sampled, which may produce unexpected results. Especially for nearest filtering, allowed imprecision in generation of the source coordinate may end up sampling an unexpected texel due to rounding errors if the coordinate is off by one ULP. Implementations are not required to implement the formula above exactly as written. E.g., varying interpolation in a fragment shader may be used. |
+-----------------------------------+------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+

Blits are done layer by layer starting with the `baseArrayLayer` member of `srcSubresource` for the source and `dstSubresource` for the destination. `layerCount` layers are blitted to the destination image.

When blitting 3D textures, slices in the destination region bounded by `dstOffsets`\[0\].z and `dstOffsets`\[1\].z are sampled from slices in the source region bounded by `srcOffsets`\[0\].z and `srcOffsets`\[1\].z. If the `filter` parameter is [VK_FILTER_LINEAR](samplers.md#VkFilter) then the value sampled from the source image is taken by doing linear filtering using the interpolated **z** coordinate represented by **w** in the previous equations. If the `filter` parameter is [VK_FILTER_NEAREST](samplers.md#VkFilter) then the value sampled from the source image is taken from the single nearest slice, with an implementation-dependent arithmetic rounding mode.

The following filtering and conversion rules apply:

- Integer formats **can** only be converted to other integer formats with the same signedness.

- No format conversion is supported between depth/stencil images. The formats **must** match.

- Format conversions on unorm, snorm, scaled and packed float formats of the copied aspect of the image are performed by first converting the pixels to float values.

- For sRGB source formats, nonlinear RGB values are converted to linear representation prior to filtering.

- After filtering, the float values are first clamped and then cast to the destination image format. In case of sRGB destination format, linear RGB values are converted to nonlinear representation before writing the pixel to the image.

Signed and unsigned integers are converted by first clamping to the representable range of the destination format, then casting the value.

### Valid Usage

- VUID-vkCmdBlitImage-commandBuffer-01834\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcImage` **must** not be a protected image

- VUID-vkCmdBlitImage-commandBuffer-01835\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be a protected image

- VUID-vkCmdBlitImage-commandBuffer-01836\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be an unprotected image

<!-- -->

- VUID-vkCmdBlitImage-pRegions-00217\
  The union of all destination regions, specified by the elements of `pRegions`, **must** not overlap in memory with any texel that **may** be sampled during the blit operation

- VUID-vkCmdBlitImage-srcImage-01999\
  The [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_BLIT_SRC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdBlitImage-srcImage-06421\
  `srcImage` **must** not use a [format that requires a sampler Y′C~B~C~R~ conversion](formats.md#formats-requiring-sampler-ycbcr-conversion)

- VUID-vkCmdBlitImage-srcImage-00219\
  `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdBlitImage-srcImage-00220\
  If `srcImage` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdBlitImage-srcImageLayout-00221\
  `srcImageLayout` **must** specify the layout of the image subresources of `srcImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-vkCmdBlitImage-srcImageLayout-01398\
  `srcImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-vkCmdBlitImage-srcImage-09459\
  If `srcImage` and `dstImage` are the same, and an element of `pRegions` contains the `srcSubresource` and `dstSubresource` with matching `mipLevel` and overlapping array layers, then the `srcImageLayout` and `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout)

- VUID-vkCmdBlitImage-dstImage-02000\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_BLIT_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdBlitImage-dstImage-06422\
  `dstImage` **must** not use a [format that requires a sampler Y′C~B~C~R~ conversion](formats.md#formats-requiring-sampler-ycbcr-conversion)

- VUID-vkCmdBlitImage-dstImage-00224\
  `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdBlitImage-dstImage-00225\
  If `dstImage` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdBlitImage-dstImageLayout-00226\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-vkCmdBlitImage-dstImageLayout-01399\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-vkCmdBlitImage-srcImage-00229\
  If either of `srcImage` or `dstImage` was created with a signed integer [VkFormat](formats.md#VkFormat), the other **must** also have been created with a signed integer [VkFormat](formats.md#VkFormat)

- VUID-vkCmdBlitImage-srcImage-00230\
  If either of `srcImage` or `dstImage` was created with an unsigned integer color [VkFormat](formats.md#VkFormat), the other **must** also have been created with an unsigned integer color [VkFormat](formats.md#VkFormat)

- VUID-vkCmdBlitImage-srcImage-00231\
  If either of `srcImage` or `dstImage` was created with a depth/stencil format and the [`maintenance12`](features.md#features-maintenance12) feature is not enabled the other **must** have exactly the same format

- VUID-vkCmdBlitImage-srcImage-12544\
  If both `srcImage` and `dstImage` were created with a format containing [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the depth component format **must** match exactly according to [the format identification convention](formats.md#formats-identification)

- VUID-vkCmdBlitImage-srcImage-00232\
  If `srcImage` was created with a depth/stencil format, `filter` **must** be [VK_FILTER_NEAREST](samplers.md#VkFilter)

- VUID-vkCmdBlitImage-srcImage-00233\
  `srcImage` **must** have been created with a `samples` value of [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-vkCmdBlitImage-dstImage-00234\
  `dstImage` **must** have been created with a `samples` value of [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-vkCmdBlitImage-filter-02001\
  If `filter` is [VK_FILTER_LINEAR](samplers.md#VkFilter), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdBlitImage-filter-02002\
  If `filter` is [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdBlitImage-filter-00237\
  If `filter` is [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter), `srcImage` **must** be of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType)

- VUID-vkCmdBlitImage-srcSubresource-01705\
  The `srcSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-vkCmdBlitImage-dstSubresource-01706\
  The `dstSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdBlitImage-srcSubresource-01707\
  If `srcSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `srcSubresource.baseArrayLayer` + `srcSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-vkCmdBlitImage-dstSubresource-01708\
  If `dstSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `dstSubresource.baseArrayLayer` + `dstSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdBlitImage-dstImage-02545\
  `dstImage` and `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

- VUID-vkCmdBlitImage-maintenance8-10207\
  If the [`maintenance8`](features.md#features-maintenance8) feature is enabled and `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.baseArrayLayer` **must** be `0`, and `srcSubresource.layerCount` and `dstSubresource.layerCount` **must** each be `1`

- VUID-vkCmdBlitImage-maintenance8-10208\
  If the [`maintenance8`](features.md#features-maintenance8) feature is enabled and `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `dstSubresource.baseArrayLayer` **must** be `0`, and `srcSubresource.layerCount` and `dstSubresource.layerCount` **must** each be `1`

- VUID-vkCmdBlitImage-maintenance8-10579\
  If the [`maintenance8`](features.md#features-maintenance8) feature is enabled, `dstImage` is [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and `srcImage` is not of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, the absolute difference of the `z` member of each member of `dstOffsets` **must** equal `srcSubresource.layerCount`

- VUID-vkCmdBlitImage-maintenance8-10580\
  If the [`maintenance8`](features.md#features-maintenance8) feature is enabled, `srcImage` is [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and `dstImage` is not of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, the absolute difference of the `z` member of each member of `srcOffsets` **must** equal `dstSubresource.layerCount`

- VUID-vkCmdBlitImage-srcImage-00240\
  If the [`maintenance8`](features.md#features-maintenance8) feature is not enabled and either `srcImage` or `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.baseArrayLayer` and `dstSubresource.baseArrayLayer` **must** each be `0`, and `srcSubresource.layerCount` and `dstSubresource.layerCount` **must** each be `1`

- VUID-vkCmdBlitImage-aspectMask-00241\
  For each element of `pRegions`, `srcSubresource.aspectMask` **must** specify aspects present in `srcImage`

- VUID-vkCmdBlitImage-aspectMask-00242\
  For each element of `pRegions`, `dstSubresource.aspectMask` **must** specify aspects present in `dstImage`

- VUID-vkCmdBlitImage-srcOffset-00243\
  For each element of `pRegions`, `srcOffsets`\[0\].x and `srcOffsets`\[1\].x **must** both be greater than or equal to `0` and less than or equal to the width of the specified `srcSubresource` of `srcImage`

- VUID-vkCmdBlitImage-srcOffset-00244\
  For each element of `pRegions`, `srcOffsets`\[0\].y and `srcOffsets`\[1\].y **must** both be greater than or equal to `0` and less than or equal to the height of the specified `srcSubresource` of `srcImage`

- VUID-vkCmdBlitImage-srcImage-00245\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffsets`\[0\].y **must** be `0` and `srcOffsets`\[1\].y **must** be `1`

- VUID-vkCmdBlitImage-srcOffset-00246\
  For each element of `pRegions`, `srcOffsets`\[0\].z and `srcOffsets`\[1\].z **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `srcSubresource` of `srcImage`

- VUID-vkCmdBlitImage-srcImage-00247\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffsets`\[0\].z **must** be `0` and `srcOffsets`\[1\].z **must** be `1`

- VUID-vkCmdBlitImage-dstOffset-00248\
  For each element of `pRegions`, `dstOffsets`\[0\].x and `dstOffsets`\[1\].x **must** both be greater than or equal to `0` and less than or equal to the width of the specified `dstSubresource` of `dstImage`

- VUID-vkCmdBlitImage-dstOffset-00249\
  For each element of `pRegions`, `dstOffsets`\[0\].y and `dstOffsets`\[1\].y **must** both be greater than or equal to `0` and less than or equal to the height of the specified `dstSubresource` of `dstImage`

- VUID-vkCmdBlitImage-dstImage-00250\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffsets`\[0\].y **must** be `0` and `dstOffsets`\[1\].y **must** be `1`

- VUID-vkCmdBlitImage-dstOffset-00251\
  For each element of `pRegions`, `dstOffsets`\[0\].z and `dstOffsets`\[1\].z **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `dstSubresource` of `dstImage`

- VUID-vkCmdBlitImage-dstImage-00252\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffsets`\[0\].z **must** be `0` and `dstOffsets`\[1\].z **must** be `1`

- VUID-vkCmdBlitImage-dstOffsets-12518\
  `dstOffsets`\[0\].x **must** not be equal to `dstOffsets`\[1\].x

- VUID-vkCmdBlitImage-dstOffsets-12519\
  `dstOffsets`\[0\].y **must** not be equal to `dstOffsets`\[1\].y

- VUID-vkCmdBlitImage-dstOffsets-12520\
  `dstOffsets`\[0\].z **must** not be equal to `dstOffsets`\[1\].z

### Valid Usage (Implicit)

- VUID-vkCmdBlitImage-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdBlitImage-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-vkCmdBlitImage-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdBlitImage-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-vkCmdBlitImage-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdBlitImage-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkImageBlit](#VkImageBlit) structures

- VUID-vkCmdBlitImage-filter-parameter\
  `filter` **must** be a valid [VkFilter](samplers.md#VkFilter) value

- VUID-vkCmdBlitImage-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdBlitImage-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdBlitImage-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdBlitImage-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdBlitImage-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdBlitImage-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-vkCmdBlitImage-commonparent\
  Each of `commandBuffer`, `dstImage`, and `srcImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_GRAPHICS_BIT                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdBlitImage is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkImageBlit` structure is defined as:

    // Provided by VK_VERSION_1_0
    typedef struct VkImageBlit {
        VkImageSubresourceLayers    srcSubresource;
        VkOffset3D                  srcOffsets[2];
        VkImageSubresourceLayers    dstSubresource;
        VkOffset3D                  dstOffsets[2];
    } VkImageBlit;

- `srcSubresource` is the subresource to blit from.

- `srcOffsets` is a pointer to an array of two [VkOffset3D](fundamentals.md#VkOffset3D) structures specifying the bounds of the source region within `srcSubresource`.

- `dstSubresource` is the subresource to blit into.

- `dstOffsets` is a pointer to an array of two [VkOffset3D](fundamentals.md#VkOffset3D) structures specifying the bounds of the destination region within `dstSubresource`.

For each element of the `pRegions` array, a blit operation is performed for the specified source and destination regions.

### Valid Usage

- VUID-VkImageBlit-aspectMask-00238\
  The `aspectMask` member of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageBlit-layerCount-08800\
  If neither of the `layerCount` members of `srcSubresource` or `dstSubresource` are [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the `layerCount` members of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageBlit-layerCount-08801\
  If one of the `layerCount` members of `srcSubresource` or `dstSubresource` is [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the other member **must** be either [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS) or equal to the `arrayLayers` member of the [VkImageCreateInfo](resources.md#VkImageCreateInfo) used to create the image minus `baseArrayLayer`

### Valid Usage (Implicit)

- VUID-VkImageBlit-srcSubresource-parameter\
  `srcSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

- VUID-VkImageBlit-dstSubresource-parameter\
  `dstSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

A more extensible version of the blit image command is defined below.

To copy regions of a source image into a destination image, potentially performing format conversion, arbitrary scaling, and filtering, call:

    // Provided by VK_VERSION_1_3
    void vkCmdBlitImage2(
        VkCommandBuffer                             commandBuffer,
        const VkBlitImageInfo2*                     pBlitImageInfo);

    // Provided by VK_KHR_copy_commands2
    // Equivalent to vkCmdBlitImage2
    void vkCmdBlitImage2KHR(
        VkCommandBuffer                             commandBuffer,
        const VkBlitImageInfo2*                     pBlitImageInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pBlitImageInfo` is a pointer to a [VkBlitImageInfo2](#VkBlitImageInfo2) structure describing the blit parameters.

This command is functionally identical to [vkCmdBlitImage](#vkCmdBlitImage), but includes extensible sub-structures that include `sType` and `pNext` parameters, allowing them to be more easily extended.

### Valid Usage

- VUID-vkCmdBlitImage2-commandBuffer-01834\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcImage` **must** not be a protected image

- VUID-vkCmdBlitImage2-commandBuffer-01835\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be a protected image

- VUID-vkCmdBlitImage2-commandBuffer-01836\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be an unprotected image

### Valid Usage (Implicit)

- VUID-vkCmdBlitImage2-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdBlitImage2-pBlitImageInfo-parameter\
  `pBlitImageInfo` **must** be a valid pointer to a valid [VkBlitImageInfo2](#VkBlitImageInfo2) structure

- VUID-vkCmdBlitImage2-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdBlitImage2-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdBlitImage2-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdBlitImage2-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdBlitImage2-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_GRAPHICS_BIT                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdBlitImage2 is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkBlitImageInfo2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkBlitImageInfo2 {
        VkStructureType        sType;
        const void*            pNext;
        VkImage                srcImage;
        VkImageLayout          srcImageLayout;
        VkImage                dstImage;
        VkImageLayout          dstImageLayout;
        uint32_t               regionCount;
        const VkImageBlit2*    pRegions;
        VkFilter               filter;
    } VkBlitImageInfo2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkBlitImageInfo2
    typedef VkBlitImageInfo2 VkBlitImageInfo2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcImage` is the source image.

- `srcImageLayout` is the layout of the source image subresources for the blit.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the blit.

- `regionCount` is the number of regions to blit.

- `pRegions` is a pointer to an array of [VkImageBlit2](#VkImageBlit2) structures specifying the regions to blit.

- `filter` is a [VkFilter](samplers.md#VkFilter) specifying the filter to apply if the blits require scaling.

### Valid Usage

- VUID-VkBlitImageInfo2-pRegions-00217\
  The union of all destination regions, specified by the elements of `pRegions`, **must** not overlap in memory with any texel that **may** be sampled during the blit operation

- VUID-VkBlitImageInfo2-srcImage-01999\
  The [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_BLIT_SRC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkBlitImageInfo2-srcImage-06421\
  `srcImage` **must** not use a [format that requires a sampler Y′C~B~C~R~ conversion](formats.md#formats-requiring-sampler-ycbcr-conversion)

- VUID-VkBlitImageInfo2-srcImage-00219\
  `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkBlitImageInfo2-srcImage-00220\
  If `srcImage` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkBlitImageInfo2-srcImageLayout-00221\
  `srcImageLayout` **must** specify the layout of the image subresources of `srcImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-VkBlitImageInfo2-srcImageLayout-01398\
  `srcImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-VkBlitImageInfo2-srcImage-09459\
  If `srcImage` and `dstImage` are the same, and an element of `pRegions` contains the `srcSubresource` and `dstSubresource` with matching `mipLevel` and overlapping array layers, then the `srcImageLayout` and `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout)

- VUID-VkBlitImageInfo2-dstImage-02000\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_BLIT_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkBlitImageInfo2-dstImage-06422\
  `dstImage` **must** not use a [format that requires a sampler Y′C~B~C~R~ conversion](formats.md#formats-requiring-sampler-ycbcr-conversion)

- VUID-VkBlitImageInfo2-dstImage-00224\
  `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkBlitImageInfo2-dstImage-00225\
  If `dstImage` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkBlitImageInfo2-dstImageLayout-00226\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-VkBlitImageInfo2-dstImageLayout-01399\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-VkBlitImageInfo2-srcImage-00229\
  If either of `srcImage` or `dstImage` was created with a signed integer [VkFormat](formats.md#VkFormat), the other **must** also have been created with a signed integer [VkFormat](formats.md#VkFormat)

- VUID-VkBlitImageInfo2-srcImage-00230\
  If either of `srcImage` or `dstImage` was created with an unsigned integer color [VkFormat](formats.md#VkFormat), the other **must** also have been created with an unsigned integer color [VkFormat](formats.md#VkFormat)

- VUID-VkBlitImageInfo2-srcImage-00231\
  If either of `srcImage` or `dstImage` was created with a depth/stencil format and the [`maintenance12`](features.md#features-maintenance12) feature is not enabled the other **must** have exactly the same format

- VUID-VkBlitImageInfo2-srcImage-12544\
  If both `srcImage` and `dstImage` were created with a format containing [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the depth component format **must** match exactly according to [the format identification convention](formats.md#formats-identification)

- VUID-VkBlitImageInfo2-srcImage-00232\
  If `srcImage` was created with a depth/stencil format, `filter` **must** be [VK_FILTER_NEAREST](samplers.md#VkFilter)

- VUID-VkBlitImageInfo2-srcImage-00233\
  `srcImage` **must** have been created with a `samples` value of [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-VkBlitImageInfo2-dstImage-00234\
  `dstImage` **must** have been created with a `samples` value of [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-VkBlitImageInfo2-filter-02001\
  If `filter` is [VK_FILTER_LINEAR](samplers.md#VkFilter), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkBlitImageInfo2-filter-02002\
  If `filter` is [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter), then the [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_CUBIC_BIT_EXT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkBlitImageInfo2-filter-00237\
  If `filter` is [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter), `srcImage` **must** be of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType)

- VUID-VkBlitImageInfo2-srcSubresource-01705\
  The `srcSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkBlitImageInfo2-dstSubresource-01706\
  The `dstSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkBlitImageInfo2-srcSubresource-01707\
  If `srcSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `srcSubresource.baseArrayLayer` + `srcSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkBlitImageInfo2-dstSubresource-01708\
  If `dstSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `dstSubresource.baseArrayLayer` + `dstSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkBlitImageInfo2-dstImage-02545\
  `dstImage` and `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

- VUID-VkBlitImageInfo2-maintenance8-10207\
  If the [`maintenance8`](features.md#features-maintenance8) feature is enabled and `srcImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.baseArrayLayer` **must** be `0`, and `srcSubresource.layerCount` and `dstSubresource.layerCount` **must** each be `1`

- VUID-VkBlitImageInfo2-maintenance8-10208\
  If the [`maintenance8`](features.md#features-maintenance8) feature is enabled and `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `dstSubresource.baseArrayLayer` **must** be `0`, and `srcSubresource.layerCount` and `dstSubresource.layerCount` **must** each be `1`

- VUID-VkBlitImageInfo2-maintenance8-10579\
  If the [`maintenance8`](features.md#features-maintenance8) feature is enabled, `dstImage` is [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and `srcImage` is not of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, the absolute difference of the `z` member of each member of `dstOffsets` **must** equal `srcSubresource.layerCount`

- VUID-VkBlitImageInfo2-maintenance8-10580\
  If the [`maintenance8`](features.md#features-maintenance8) feature is enabled, `srcImage` is [VK_IMAGE_TYPE_3D](resources.md#VkImageType), and `dstImage` is not of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, the absolute difference of the `z` member of each member of `srcOffsets` **must** equal `dstSubresource.layerCount`

- VUID-VkBlitImageInfo2-srcImage-00240\
  If the [`maintenance8`](features.md#features-maintenance8) feature is not enabled and either `srcImage` or `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.baseArrayLayer` and `dstSubresource.baseArrayLayer` **must** each be `0`, and `srcSubresource.layerCount` and `dstSubresource.layerCount` **must** each be `1`

- VUID-VkBlitImageInfo2-aspectMask-00241\
  For each element of `pRegions`, `srcSubresource.aspectMask` **must** specify aspects present in `srcImage`

- VUID-VkBlitImageInfo2-aspectMask-00242\
  For each element of `pRegions`, `dstSubresource.aspectMask` **must** specify aspects present in `dstImage`

- VUID-VkBlitImageInfo2-srcOffset-00243\
  For each element of `pRegions`, `srcOffsets`\[0\].x and `srcOffsets`\[1\].x **must** both be greater than or equal to `0` and less than or equal to the width of the specified `srcSubresource` of `srcImage`

- VUID-VkBlitImageInfo2-srcOffset-00244\
  For each element of `pRegions`, `srcOffsets`\[0\].y and `srcOffsets`\[1\].y **must** both be greater than or equal to `0` and less than or equal to the height of the specified `srcSubresource` of `srcImage`

- VUID-VkBlitImageInfo2-srcImage-00245\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffsets`\[0\].y **must** be `0` and `srcOffsets`\[1\].y **must** be `1`

- VUID-VkBlitImageInfo2-srcOffset-00246\
  For each element of `pRegions`, `srcOffsets`\[0\].z and `srcOffsets`\[1\].z **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `srcSubresource` of `srcImage`

- VUID-VkBlitImageInfo2-srcImage-00247\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffsets`\[0\].z **must** be `0` and `srcOffsets`\[1\].z **must** be `1`

- VUID-VkBlitImageInfo2-dstOffset-00248\
  For each element of `pRegions`, `dstOffsets`\[0\].x and `dstOffsets`\[1\].x **must** both be greater than or equal to `0` and less than or equal to the width of the specified `dstSubresource` of `dstImage`

- VUID-VkBlitImageInfo2-dstOffset-00249\
  For each element of `pRegions`, `dstOffsets`\[0\].y and `dstOffsets`\[1\].y **must** both be greater than or equal to `0` and less than or equal to the height of the specified `dstSubresource` of `dstImage`

- VUID-VkBlitImageInfo2-dstImage-00250\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffsets`\[0\].y **must** be `0` and `dstOffsets`\[1\].y **must** be `1`

- VUID-VkBlitImageInfo2-dstOffset-00251\
  For each element of `pRegions`, `dstOffsets`\[0\].z and `dstOffsets`\[1\].z **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `dstSubresource` of `dstImage`

- VUID-VkBlitImageInfo2-dstImage-00252\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffsets`\[0\].z **must** be `0` and `dstOffsets`\[1\].z **must** be `1`

- VUID-VkBlitImageInfo2-dstOffsets-12518\
  `dstOffsets`\[0\].x **must** not be equal to `dstOffsets`\[1\].x

- VUID-VkBlitImageInfo2-dstOffsets-12519\
  `dstOffsets`\[0\].y **must** not be equal to `dstOffsets`\[1\].y

- VUID-VkBlitImageInfo2-dstOffsets-12520\
  `dstOffsets`\[0\].z **must** not be equal to `dstOffsets`\[1\].z

- VUID-VkBlitImageInfo2-pRegions-04561\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `srcImage` and `dstImage` **must** not be block-compressed images

- VUID-VkBlitImageInfo2KHR-pRegions-06207\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `srcImage` **must** be of type [VK_IMAGE_TYPE_2D](resources.md#VkImageType)

- VUID-VkBlitImageInfo2KHR-pRegions-06208\
  If any element of `pRegions` contains [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) in its `pNext` chain, then `srcImage` **must** not have a [multi-planar format](formats.md#formats-multiplanar)

- VUID-VkBlitImageInfo2-filter-09204\
  If `filter` is [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) and if the [selectableCubicWeights](features.md#features-selectableCubicWeights) feature is not enabled then the cubic weights **must** be [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM)

### Valid Usage (Implicit)

- VUID-VkBlitImageInfo2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_BLIT_IMAGE_INFO_2](fundamentals.md#VkStructureType)

- VUID-VkBlitImageInfo2-pNext-pNext\
  `pNext` **must** be `NULL` or a pointer to a valid instance of [VkBlitImageCubicWeightsInfoQCOM](#VkBlitImageCubicWeightsInfoQCOM)

- VUID-VkBlitImageInfo2-sType-unique\
  The `sType` value of each structure in the `pNext` chain **must** be unique

- VUID-VkBlitImageInfo2-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkBlitImageInfo2-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkBlitImageInfo2-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkBlitImageInfo2-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkBlitImageInfo2-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkImageBlit2](#VkImageBlit2) structures

- VUID-VkBlitImageInfo2-filter-parameter\
  `filter` **must** be a valid [VkFilter](samplers.md#VkFilter) value

- VUID-VkBlitImageInfo2-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-VkBlitImageInfo2-commonparent\
  Both of `dstImage`, and `srcImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

If `filter` is [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) and if the `pNext` chain of [VkBlitImageInfo2](#VkBlitImageInfo2) includes a `VkBlitImageCubicWeightsInfoQCOM` structure, then that structure specifies cubic weights are used in the blit. If that structure is not present, then cubic weights are considered to be [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM).

The `VkBlitImageCubicWeightsInfoQCOM` structure is defined as:

    // Provided by VK_QCOM_filter_cubic_weights
    typedef struct VkBlitImageCubicWeightsInfoQCOM {
        VkStructureType             sType;
        const void*                 pNext;
        VkCubicFilterWeightsQCOM    cubicWeights;
    } VkBlitImageCubicWeightsInfoQCOM;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `cubicWeights` is a [VkCubicFilterWeightsQCOM](samplers.md#VkCubicFilterWeightsQCOM) value controlling cubic filter weights for the blit.

### Valid Usage (Implicit)

- VUID-VkBlitImageCubicWeightsInfoQCOM-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_BLIT_IMAGE_CUBIC_WEIGHTS_INFO_QCOM](fundamentals.md#VkStructureType)

- VUID-VkBlitImageCubicWeightsInfoQCOM-cubicWeights-parameter\
  `cubicWeights` **must** be a valid [VkCubicFilterWeightsQCOM](samplers.md#VkCubicFilterWeightsQCOM) value

### Structure Chaining

[Extends the structure](fundamentals.md#fundamentals-validusage-pNext)

: - [VkBlitImageInfo2](#VkBlitImageInfo2)

The `VkImageBlit2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkImageBlit2 {
        VkStructureType             sType;
        const void*                 pNext;
        VkImageSubresourceLayers    srcSubresource;
        VkOffset3D                  srcOffsets[2];
        VkImageSubresourceLayers    dstSubresource;
        VkOffset3D                  dstOffsets[2];
    } VkImageBlit2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkImageBlit2
    typedef VkImageBlit2 VkImageBlit2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcSubresource` is the subresource to blit from.

- `srcOffsets` is a pointer to an array of two [VkOffset3D](fundamentals.md#VkOffset3D) structures specifying the bounds of the source region within `srcSubresource`.

- `dstSubresource` is the subresource to blit into.

- `dstOffsets` is a pointer to an array of two [VkOffset3D](fundamentals.md#VkOffset3D) structures specifying the bounds of the destination region within `dstSubresource`.

For each element of the `pRegions` array, a blit operation is performed for the specified source and destination regions.

### Valid Usage

- VUID-VkImageBlit2-aspectMask-00238\
  The `aspectMask` member of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageBlit2-layerCount-08800\
  If neither of the `layerCount` members of `srcSubresource` or `dstSubresource` are [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the `layerCount` members of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageBlit2-layerCount-08801\
  If one of the `layerCount` members of `srcSubresource` or `dstSubresource` is [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the other member **must** be either [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS) or equal to the `arrayLayers` member of the [VkImageCreateInfo](resources.md#VkImageCreateInfo) used to create the image minus `baseArrayLayer`

### Valid Usage (Implicit)

- VUID-VkImageBlit2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_IMAGE_BLIT_2](fundamentals.md#VkStructureType)

- VUID-VkImageBlit2-pNext-pNext\
  `pNext` **must** be `NULL` or a pointer to a valid instance of [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM)

- VUID-VkImageBlit2-sType-unique\
  The `sType` value of each structure in the `pNext` chain **must** be unique

- VUID-VkImageBlit2-srcSubresource-parameter\
  `srcSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

- VUID-VkImageBlit2-dstSubresource-parameter\
  `dstSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

For [vkCmdBlitImage2](#vkCmdBlitImage2), each region copied can include a rotation. To specify a rotated region, add [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) to the `pNext` chain of [VkImageBlit2](#VkImageBlit2). For each region with a rotation specified, [Image Blits with Scaling and Rotation](#copies-images-scaling-rotation) specifies how coordinates are rotated prior to sampling from the source image. When rotation is specified, the source and destination images **must** each be 2D images, have a 1x1x1 [texel block extent](formats.md#formats-compatibility-classes), and only one plane.

### Image Blits With Scaling and Rotation {#copies-images-scaling-rotation}

When [VkCopyCommandTransformInfoQCOM](#VkCopyCommandTransformInfoQCOM) is in the `pNext` chain of [VkImageBlit2](#VkImageBlit2), the specified region is rotated during the blit. The following description of rotated addressing replaces the description in [vkCmdBlitImage](#vkCmdBlitImage).

The following code computes rotation of normalized coordinates.

    // rotation of normalized coordinates
    VkOffset2D RotateNormUV(VkOffset2D in, VkSurfaceTransformFlagBitsKHR flags)
    {
        VkOffset2D out;
        switch (flags)
        {
            case VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR:
                out.x = in.x;
                out.y = in.y;
                break;
            case VK_SURFACE_TRANSFORM_ROTATE_90_BIT_KHR:
                out.x = in.y;
                out.y = 1.0 - in.x;
                break;
            case VK_SURFACE_TRANSFORM_ROTATE_180_BIT_KHR:
                out.x = 1.0 - in.x;
                out.y = 1.0 - in.y;
                break;
            case VK_SURFACE_TRANSFORM_ROTATE_270_BIT_KHR:
                out.x = 1.0 - in.y;
                out.y = in.x;
                break;
        }
        return out;
    }

- For each destination texel, the integer coordinate of that texel is converted to an unnormalized texture coordinate, using the effective inverse of the equations described in [unnormalized to integer conversion](textures.md#textures-unnormalized-to-integer):

  : u~base~ = i + ½

  : v~base~ = j + ½

  : w~base~ = k + ½

- These base coordinates are then offset by the first destination offset:

  : u~offset~ = u~base~ - x~dst0~

  : v~offset~ = v~base~ - y~dst0~

  : w~offset~ = w~base~ - z~dst0~

  : a~offset~ = a - `baseArrayLayer`~dst~

- The UV destination coordinates are scaled by the destination region, rotated, and scaled by the source region.

  : u~dest_scaled~ = u~offset~ / (x~dst1~ - x~dst0~)

  : v~dest_scaled~ = v~offset~ / (y~dst1~ - y~dst0~)

  : (u~src_scaled~, v~src_scaled~) = `RotateNormUV`(u~dest_scaled~, v~dest_scaled~, `transform`)

  : u~scaled~ = u~src_scaled~ × (x~Src1~ - x~Src0~)

  : v~scaled~ = v~src_scaled~ × (y~Src1~ - y~Src0~)

- The W coordinate is unaffected by rotation. The scale is determined from the ratio of source and destination regions, and applied to the offset coordinate:

  : scale~w~ = (z~Src1~ - z~Src0~) / (z~dst1~ - z~dst0~)

  : w~scaled~ = w~offset~ × scale~w~

- Finally the source offset is added to the scaled source coordinates, to determine the final unnormalized coordinates used to sample from `srcImage`:

  : u = u~scaled~ + x~Src0~

  : v = v~scaled~ + y~Src0~

  : w = w~scaled~ + z~Src0~

  : q = `mipLevel`

  : a = a~offset~ + `baseArrayLayer`~src~

These coordinates are used to sample from the source image as described for [Image Operations](textures.md#textures), with the filter mode equal to that of `filter`; a mipmap mode of [VK_SAMPLER_MIPMAP_MODE_NEAREST](samplers.md#VkSamplerMipmapMode); and an address mode of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode). Implementations **must** clamp at the edge of the source image, and **may** additionally clamp to the edge of the source region.

## Resolving Multisample Images {#copies-resolve}

To resolve a multisample color image to a non-multisample color image, call:

    // Provided by VK_VERSION_1_0
    void vkCmdResolveImage(
        VkCommandBuffer                             commandBuffer,
        VkImage                                     srcImage,
        VkImageLayout                               srcImageLayout,
        VkImage                                     dstImage,
        VkImageLayout                               dstImageLayout,
        uint32_t                                    regionCount,
        const VkImageResolve*                       pRegions);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `srcImage` is the source image.

- `srcImageLayout` is the layout of the source image subresources for the resolve.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the resolve.

- `regionCount` is the number of regions to resolve.

- `pRegions` is a pointer to an array of [VkImageResolve](#VkImageResolve) structures specifying the regions to resolve.

During the resolve the samples corresponding to each pixel location in the source are converted to a single sample before being written to the destination.

If the source format is a floating-point or normalized type, the resolve mode is chosen as implementation-dependent behavior. If the resolve mode requires to calculate the result from multiple samples, such as by computing an average or weighted average of the samples, the values for each pixel are resolved with implementation-defined numerical precision.

If the [numeric format](formats.md#formats-numericformat) of `srcImage` uses sRGB encoding and the resolve mode requires the implementation to convert the samples to floating-point to perform the calculations, the implementation **should** convert samples from nonlinear to linear before resolving the samples as described in the "sRGB EOTF" section of the [Khronos Data Format Specification](introduction.md#data-format). In this case, the implementation **must** convert the linear averaged value to nonlinear before writing the resolved result to `dstImage`. If the [`maintenance10`](features.md#features-maintenance10) feature is enabled, whether a nonlinear to linear conversion happens for sRGB encoded resolve is controlled by [`resolveSrgbFormatAppliesTransferFunction`](limits.md#limits-resolveSrgbFormatAppliesTransferFunction).

If the source format is an integer type, a single sample's value is selected for each pixel.

`srcOffset` and `dstOffset` select the initial `x`, `y`, and `z` offsets in texels of the sub-regions of the source and destination image data. `extent` is the size in texels of the source image to resolve in `width`, `height` and `depth`. Each element of `pRegions` **must** be a region that is contained within its corresponding image.

Resolves are done layer by layer starting with the `baseArrayLayer` member of `srcSubresource` for the source and `dstSubresource` for the destination. `layerCount` layers are resolved to the destination image.

### Valid Usage

- VUID-vkCmdResolveImage-commandBuffer-01837\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcImage` **must** not be a protected image

- VUID-vkCmdResolveImage-commandBuffer-01838\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be a protected image

- VUID-vkCmdResolveImage-commandBuffer-01839\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be an unprotected image

<!-- -->

- VUID-vkCmdResolveImage-pRegions-00255\
  The union of all source regions, and the union of all destination regions, specified by the elements of `pRegions`, **must** not overlap in memory

- VUID-vkCmdResolveImage-srcImage-00256\
  If `srcImage` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdResolveImage-srcImage-00257\
  `srcImage` **must** have a sample count equal to any valid sample count value other than [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-vkCmdResolveImage-dstImage-00258\
  If `dstImage` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdResolveImage-dstImage-00259\
  `dstImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-vkCmdResolveImage-srcImageLayout-00260\
  `srcImageLayout` **must** specify the layout of the image subresources of `srcImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-vkCmdResolveImage-srcImageLayout-01400\
  `srcImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-vkCmdResolveImage-dstImageLayout-00262\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-vkCmdResolveImage-dstImageLayout-01401\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-vkCmdResolveImage-maintenance10-11799\
  If the [`maintenance10`](features.md#features-maintenance10) feature is enabled, the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_COLOR_ATTACHMENT_BIT](formats.md#VkFormatFeatureFlagBits) or [VK_FORMAT_FEATURE_DEPTH_STENCIL_ATTACHMENT_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdResolveImage-dstImage-02003\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_COLOR_ATTACHMENT_BIT](formats.md#VkFormatFeatureFlagBits) if the [`maintenance10`](features.md#features-maintenance10) feature is not enabled

- VUID-vkCmdResolveImage-linearColorAttachment-06519\
  If the [`linearColorAttachment`](features.md#features-linearColorAttachment) feature is enabled and the image is created with [VK_IMAGE_TILING_LINEAR](resources.md#VkImageTiling), the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_LINEAR_COLOR_ATTACHMENT_BIT_NV](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-vkCmdResolveImage-srcImage-01386\
  If either of `srcImage` or `dstImage` was created with a depth/stencil format and the [`maintenance12`](features.md#features-maintenance12) feature is not enabled the other **must** have exactly the same format

- VUID-vkCmdResolveImage-srcImage-12545\
  If both `srcImage` and `dstImage` were created with a format containing [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the depth format component **must** match exactly

- VUID-vkCmdResolveImage-srcImage-12546\
  If both `srcImage` and `dstImage` were created with color formats, then the formats **must** match exactly

- VUID-vkCmdResolveImage-srcSubresource-01709\
  The `srcSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-vkCmdResolveImage-dstSubresource-01710\
  The `dstSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdResolveImage-srcSubresource-01711\
  If `srcSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `srcSubresource.baseArrayLayer` + `srcSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-vkCmdResolveImage-dstSubresource-01712\
  If `dstSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `dstSubresource.baseArrayLayer` + `dstSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-vkCmdResolveImage-dstImage-02546\
  `dstImage` and `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

- VUID-vkCmdResolveImage-srcImage-04446\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.layerCount` **must** be `1`

- VUID-vkCmdResolveImage-srcImage-04447\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `dstSubresource.baseArrayLayer` **must** be `0` and `dstSubresource.layerCount` **must** be `1`

- VUID-vkCmdResolveImage-srcOffset-00269\
  For each element of `pRegions`, `srcOffset.x` and (`extent.width` + `srcOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `srcSubresource` of `srcImage`

- VUID-vkCmdResolveImage-srcOffset-00270\
  For each element of `pRegions`, `srcOffset.y` and (`extent.height` + `srcOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `srcSubresource` of `srcImage`

- VUID-vkCmdResolveImage-srcImage-00271\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.y` **must** be `0` and `extent.height` **must** be `1`

- VUID-vkCmdResolveImage-srcOffset-00272\
  For each element of `pRegions`, `srcOffset.z` and (`extent.depth` + `srcOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `srcSubresource` of `srcImage`

- VUID-vkCmdResolveImage-srcImage-00273\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.z` **must** be `0` and `extent.depth` **must** be `1`

- VUID-vkCmdResolveImage-dstOffset-00274\
  For each element of `pRegions`, `dstOffset.x` and (`extent.width` + `dstOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `dstSubresource` of `dstImage`

- VUID-vkCmdResolveImage-dstOffset-00275\
  For each element of `pRegions`, `dstOffset.y` and (`extent.height` + `dstOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `dstSubresource` of `dstImage`

- VUID-vkCmdResolveImage-dstImage-00276\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.y` **must** be `0` and `extent.height` **must** be `1`

- VUID-vkCmdResolveImage-dstOffset-00277\
  For each element of `pRegions`, `dstOffset.z` and (`extent.depth` + `dstOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `dstSubresource` of `dstImage`

- VUID-vkCmdResolveImage-dstImage-00278\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.z` **must** be `0` and `extent.depth` **must** be `1`

- VUID-vkCmdResolveImage-srcImage-06762\
  `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdResolveImage-srcImage-06763\
  The [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_SRC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdResolveImage-dstImage-06764\
  `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-vkCmdResolveImage-dstImage-06765\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-vkCmdResolveImage-srcSubresource-11800\
  `srcSubresource.aspectMask` for each element in `pRegions` **must** not specify an aspect which is not part of the image format of `srcImage`

- VUID-vkCmdResolveImage-dstSubresource-11801\
  `dstSubresource.aspectMask` for each element in `pRegions` **must** not specify an aspect which is not part of the image format of `dstImage`

- VUID-vkCmdResolveImage-srcSubresource-11802\
  `srcSubresource.aspectMask` **must** equal `dstSubresource.aspectMask` for each element in `pRegions`

### Valid Usage (Implicit)

- VUID-vkCmdResolveImage-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdResolveImage-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-vkCmdResolveImage-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdResolveImage-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-vkCmdResolveImage-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-vkCmdResolveImage-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkImageResolve](#VkImageResolve) structures

- VUID-vkCmdResolveImage-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdResolveImage-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdResolveImage-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdResolveImage-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdResolveImage-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdResolveImage-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-vkCmdResolveImage-commonparent\
  Each of `commandBuffer`, `dstImage`, and `srcImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_GRAPHICS_BIT                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdResolveImage is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkImageResolve` structure is defined as:

    // Provided by VK_VERSION_1_0
    typedef struct VkImageResolve {
        VkImageSubresourceLayers    srcSubresource;
        VkOffset3D                  srcOffset;
        VkImageSubresourceLayers    dstSubresource;
        VkOffset3D                  dstOffset;
        VkExtent3D                  extent;
    } VkImageResolve;

- `srcSubresource` and `dstSubresource` are [VkImageSubresourceLayers](#VkImageSubresourceLayers) structures specifying the image subresources of the images used for the source and destination image data, respectively. Resolve of depth/stencil images is not supported. [VkImageResolve2](#VkImageResolve2) **can** support resolve of depth/stencil images with [`maintenance10`](features.md#features-maintenance10) instead.

- `srcOffset` and `dstOffset` select the initial `x`, `y`, and `z` offsets in texels of the sub-regions of the source and destination image data.

- `extent` is the size in texels of the source image to resolve in `width`, `height` and `depth`.

### Valid Usage

- VUID-VkImageResolve-aspectMask-10981\
  The `aspectMask` member of `srcSubresource` and `dstSubresource` **must** only contain [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits)

<!-- -->

- VUID-VkImageResolve-layerCount-08803\
  If neither of the `layerCount` members of `srcSubresource` or `dstSubresource` are [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the `layerCount` member of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageResolve-layerCount-08804\
  If one of the `layerCount` members of `srcSubresource` or `dstSubresource` is [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the other member **must** be either [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS) or equal to the `arrayLayers` member of the [VkImageCreateInfo](resources.md#VkImageCreateInfo) used to create the image minus `baseArrayLayer`

### Valid Usage (Implicit)

- VUID-VkImageResolve-srcSubresource-parameter\
  `srcSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

- VUID-VkImageResolve-dstSubresource-parameter\
  `dstSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

A more extensible version of the resolve image command is defined below.

To resolve a multisample image to a non-multisample image, call:

    // Provided by VK_VERSION_1_3
    void vkCmdResolveImage2(
        VkCommandBuffer                             commandBuffer,
        const VkResolveImageInfo2*                  pResolveImageInfo);

    // Provided by VK_KHR_copy_commands2
    // Equivalent to vkCmdResolveImage2
    void vkCmdResolveImage2KHR(
        VkCommandBuffer                             commandBuffer,
        const VkResolveImageInfo2*                  pResolveImageInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pResolveImageInfo` is a pointer to a [VkResolveImageInfo2](#VkResolveImageInfo2) structure describing the resolve parameters.

This command is functionally identical to [vkCmdResolveImage](#vkCmdResolveImage), but includes extensible sub-structures that include `sType` and `pNext` parameters, allowing them to be more easily extended.

### Valid Usage

- VUID-vkCmdResolveImage2-commandBuffer-01837\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `srcImage` **must** not be a protected image

- VUID-vkCmdResolveImage2-commandBuffer-01838\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be a protected image

- VUID-vkCmdResolveImage2-commandBuffer-01839\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstImage` **must** not be an unprotected image

### Valid Usage (Implicit)

- VUID-vkCmdResolveImage2-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdResolveImage2-pResolveImageInfo-parameter\
  `pResolveImageInfo` **must** be a valid pointer to a valid [VkResolveImageInfo2](#VkResolveImageInfo2) structure

- VUID-vkCmdResolveImage2-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdResolveImage2-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdResolveImage2-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdResolveImage2-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdResolveImage2-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_GRAPHICS_BIT                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               |                                                           |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdResolveImage2 is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkResolveImageInfo2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkResolveImageInfo2 {
        VkStructureType           sType;
        const void*               pNext;
        VkImage                   srcImage;
        VkImageLayout             srcImageLayout;
        VkImage                   dstImage;
        VkImageLayout             dstImageLayout;
        uint32_t                  regionCount;
        const VkImageResolve2*    pRegions;
    } VkResolveImageInfo2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkResolveImageInfo2
    typedef VkResolveImageInfo2 VkResolveImageInfo2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcImage` is the source image.

- `srcImageLayout` is the layout of the source image subresources for the resolve.

- `dstImage` is the destination image.

- `dstImageLayout` is the layout of the destination image subresources for the resolve.

- `regionCount` is the number of regions to resolve.

- `pRegions` is a pointer to an array of [VkImageResolve2](#VkImageResolve2) structures specifying the regions to resolve.

If the source format is a floating-point or normalized type, the resolve mode is chosen as implementation-dependent behavior, unless [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR) is included in the `pNext` chain, in which case it is defined by [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`resolveMode`. If the resolve mode requires to calculate the result from multiple samples, such as by computing an average or weighted average of the samples, the values for each pixel are resolved with implementation-defined numerical precision.

If the [numeric format](formats.md#formats-numericformat) of `srcImage` uses sRGB encoding and the resolve mode requires the implementation to convert the samples to floating-point to perform the calculations, the implementation **should** convert samples from nonlinear to linear before resolving the samples as described in the "sRGB EOTF" section of the [Khronos Data Format Specification](introduction.md#data-format). In this case, the implementation **must** convert the linear averaged value to nonlinear before writing the resolved result to `dstImage`. If the [`maintenance10`](features.md#features-maintenance10) feature is enabled, whether a nonlinear to linear conversion happens for sRGB encoded resolve is controlled by [`resolveSrgbFormatAppliesTransferFunction`](limits.md#limits-resolveSrgbFormatAppliesTransferFunction). If [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR) is included in the `pNext` chain, this default behavior **can** be overridden with [VK_RESOLVE_IMAGE_SKIP_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR) or [VK_RESOLVE_IMAGE_ENABLE_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR) flags.

If the source format is an integer type, a single sample's value is selected for each pixel, unless [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR) is included in the `pNext` chain, in which case it is defined by [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`resolveMode` or [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`stencilResolveMode` depending on which aspect is being resolved.

### Valid Usage

- VUID-VkResolveImageInfo2-pRegions-00255\
  The union of all source regions, and the union of all destination regions, specified by the elements of `pRegions`, **must** not overlap in memory

- VUID-VkResolveImageInfo2-srcImage-00256\
  If `srcImage` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkResolveImageInfo2-srcImage-00257\
  `srcImage` **must** have a sample count equal to any valid sample count value other than [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-VkResolveImageInfo2-dstImage-00258\
  If `dstImage` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-VkResolveImageInfo2-dstImage-00259\
  `dstImage` **must** have a sample count equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits)

- VUID-VkResolveImageInfo2-srcImageLayout-00260\
  `srcImageLayout` **must** specify the layout of the image subresources of `srcImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-VkResolveImageInfo2-srcImageLayout-01400\
  `srcImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-VkResolveImageInfo2-dstImageLayout-00262\
  `dstImageLayout` **must** specify the layout of the image subresources of `dstImage` specified in `pRegions` at the time this command is executed on a `VkDevice`

- VUID-VkResolveImageInfo2-dstImageLayout-01401\
  `dstImageLayout` **must** be [VK_IMAGE_LAYOUT_SHARED_PRESENT_KHR](resources.md#VkImageLayout), [VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL](resources.md#VkImageLayout) or [VK_IMAGE_LAYOUT_GENERAL](resources.md#VkImageLayout)

- VUID-VkResolveImageInfo2-maintenance10-11799\
  If the [`maintenance10`](features.md#features-maintenance10) feature is enabled, the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_COLOR_ATTACHMENT_BIT](formats.md#VkFormatFeatureFlagBits) or [VK_FORMAT_FEATURE_DEPTH_STENCIL_ATTACHMENT_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkResolveImageInfo2-dstImage-02003\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_COLOR_ATTACHMENT_BIT](formats.md#VkFormatFeatureFlagBits) if the [`maintenance10`](features.md#features-maintenance10) feature is not enabled

- VUID-VkResolveImageInfo2-linearColorAttachment-06519\
  If the [`linearColorAttachment`](features.md#features-linearColorAttachment) feature is enabled and the image is created with [VK_IMAGE_TILING_LINEAR](resources.md#VkImageTiling), the [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_2_LINEAR_COLOR_ATTACHMENT_BIT_NV](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-VkResolveImageInfo2-srcImage-01386\
  If either of `srcImage` or `dstImage` was created with a depth/stencil format and the [`maintenance12`](features.md#features-maintenance12) feature is not enabled the other **must** have exactly the same format

- VUID-VkResolveImageInfo2-srcImage-12545\
  If both `srcImage` and `dstImage` were created with a format containing [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), then the depth format component **must** match exactly

- VUID-VkResolveImageInfo2-srcImage-12546\
  If both `srcImage` and `dstImage` were created with color formats, then the formats **must** match exactly

- VUID-VkResolveImageInfo2-srcSubresource-01709\
  The `srcSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkResolveImageInfo2-dstSubresource-01710\
  The `dstSubresource.mipLevel` member of each element of `pRegions` **must** be less than the `mipLevels` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkResolveImageInfo2-srcSubresource-01711\
  If `srcSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `srcSubresource.baseArrayLayer` + `srcSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `srcImage` was created

- VUID-VkResolveImageInfo2-dstSubresource-01712\
  If `dstSubresource.layerCount` is not [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), `dstSubresource.baseArrayLayer` + `dstSubresource.layerCount` of each element of `pRegions` **must** be less than or equal to the `arrayLayers` specified in [VkImageCreateInfo](resources.md#VkImageCreateInfo) when `dstImage` was created

- VUID-VkResolveImageInfo2-dstImage-02546\
  `dstImage` and `srcImage` **must** not have been created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits)

- VUID-VkResolveImageInfo2-srcImage-04446\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `srcSubresource.layerCount` **must** be `1`

- VUID-VkResolveImageInfo2-srcImage-04447\
  If `dstImage` is of type [VK_IMAGE_TYPE_3D](resources.md#VkImageType), then for each element of `pRegions`, `dstSubresource.baseArrayLayer` **must** be `0` and `dstSubresource.layerCount` **must** be `1`

- VUID-VkResolveImageInfo2-srcOffset-00269\
  For each element of `pRegions`, `srcOffset.x` and (`extent.width` + `srcOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `srcSubresource` of `srcImage`

- VUID-VkResolveImageInfo2-srcOffset-00270\
  For each element of `pRegions`, `srcOffset.y` and (`extent.height` + `srcOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `srcSubresource` of `srcImage`

- VUID-VkResolveImageInfo2-srcImage-00271\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.y` **must** be `0` and `extent.height` **must** be `1`

- VUID-VkResolveImageInfo2-srcOffset-00272\
  For each element of `pRegions`, `srcOffset.z` and (`extent.depth` + `srcOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `srcSubresource` of `srcImage`

- VUID-VkResolveImageInfo2-srcImage-00273\
  If `srcImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `srcOffset.z` **must** be `0` and `extent.depth` **must** be `1`

- VUID-VkResolveImageInfo2-dstOffset-00274\
  For each element of `pRegions`, `dstOffset.x` and (`extent.width` + `dstOffset.x`) **must** both be greater than or equal to `0` and less than or equal to the width of the specified `dstSubresource` of `dstImage`

- VUID-VkResolveImageInfo2-dstOffset-00275\
  For each element of `pRegions`, `dstOffset.y` and (`extent.height` + `dstOffset.y`) **must** both be greater than or equal to `0` and less than or equal to the height of the specified `dstSubresource` of `dstImage`

- VUID-VkResolveImageInfo2-dstImage-00276\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.y` **must** be `0` and `extent.height` **must** be `1`

- VUID-VkResolveImageInfo2-dstOffset-00277\
  For each element of `pRegions`, `dstOffset.z` and (`extent.depth` + `dstOffset.z`) **must** both be greater than or equal to `0` and less than or equal to the depth of the specified `dstSubresource` of `dstImage`

- VUID-VkResolveImageInfo2-dstImage-00278\
  If `dstImage` is of type [VK_IMAGE_TYPE_1D](resources.md#VkImageType) or [VK_IMAGE_TYPE_2D](resources.md#VkImageType), then for each element of `pRegions`, `dstOffset.z` **must** be `0` and `extent.depth` **must** be `1`

- VUID-VkResolveImageInfo2-srcImage-06762\
  `srcImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_SRC_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkResolveImageInfo2-srcImage-06763\
  The [format features](resources.md#resources-image-format-features) of `srcImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_SRC_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkResolveImageInfo2-dstImage-06764\
  `dstImage` **must** have been created with the [VK_IMAGE_USAGE_TRANSFER_DST_BIT](resources.md#VkImageUsageFlagBits) usage flag set

- VUID-VkResolveImageInfo2-dstImage-06765\
  The [format features](resources.md#resources-image-format-features) of `dstImage` **must** contain [VK_FORMAT_FEATURE_TRANSFER_DST_BIT](formats.md#VkFormatFeatureFlagBits)

- VUID-VkResolveImageInfo2-srcSubresource-11800\
  `srcSubresource.aspectMask` for each element in `pRegions` **must** not specify an aspect which is not part of the image format of `srcImage`

- VUID-VkResolveImageInfo2-dstSubresource-11801\
  `dstSubresource.aspectMask` for each element in `pRegions` **must** not specify an aspect which is not part of the image format of `dstImage`

- VUID-VkResolveImageInfo2-srcSubresource-11802\
  `srcSubresource.aspectMask` **must** equal `dstSubresource.aspectMask` for each element in `pRegions`

- VUID-VkResolveImageInfo2-pNext-10982\
  If [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR) is included in the `pNext` chain, `flags` includes [VK_RESOLVE_IMAGE_SKIP_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR) or [VK_RESOLVE_IMAGE_ENABLE_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR), then the format of `srcImage` and `dstImage` **must** use sRGB encoding

- VUID-VkResolveImageInfo2-srcImage-10983\
  If `srcImage` has a color format and [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR) is included in the `pNext` chain, its `resolveMode` **must** not be [VK_RESOLVE_MODE_NONE](renderpass.md#VkResolveModeFlagBitsKHR)

- VUID-VkResolveImageInfo2-srcImage-10984\
  If `srcImage` has a non-integer color format, and [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR) is included in the `pNext` chain, its `resolveMode` **must** be [VK_RESOLVE_MODE_AVERAGE_BIT](renderpass.md#VkResolveModeFlagBitsKHR)

- VUID-VkResolveImageInfo2-srcImage-10985\
  If `srcImage` has an integer color format, and [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR) is included in the `pNext` chain, its `resolveMode` **must** be [VK_RESOLVE_MODE_SAMPLE_ZERO_BIT](renderpass.md#VkResolveModeFlagBitsKHR)

- VUID-VkResolveImageInfo2-srcImage-10986\
  If `srcImage` has a depth-stencil format, [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR) **must** be included in the `pNext` chain

- VUID-VkResolveImageInfo2-srcImage-10987\
  If `srcImage` has a depth-stencil format, and a depth aspect is referenced by `pRegions`, [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`resolveMode` **must** not be [VK_RESOLVE_MODE_NONE](renderpass.md#VkResolveModeFlagBitsKHR)

- VUID-VkResolveImageInfo2-srcImage-10988\
  If `srcImage` has a depth-stencil format, and a stencil aspect is referenced by `pRegions`, [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`stencilResolveMode` **must** not be [VK_RESOLVE_MODE_NONE](renderpass.md#VkResolveModeFlagBitsKHR)

- VUID-VkResolveImageInfo2-srcImage-10989\
  If `srcImage` has a depth-stencil format, and a depth aspect is referenced by `pRegions`, [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`resolveMode` **must** be one of the bits set in [VkPhysicalDeviceDepthStencilResolveProperties](limits.md#VkPhysicalDeviceDepthStencilResolveProperties)::`supportedDepthResolveModes`

- VUID-VkResolveImageInfo2-srcImage-10990\
  If `srcImage` has a depth-stencil format, and a stencil aspect is referenced by `pRegions`, [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`stencilResolveMode` **must** be one of the bits set in [VkPhysicalDeviceDepthStencilResolveProperties](limits.md#VkPhysicalDeviceDepthStencilResolveProperties)::`supportedStencilResolveModes`

- VUID-VkResolveImageInfo2-srcImage-10991\
  If `srcImage` has a depth-stencil format, and both a depth aspect and stencil aspect are referenced by `pRegions`, and [VkPhysicalDeviceDepthStencilResolveProperties](limits.md#VkPhysicalDeviceDepthStencilResolveProperties)::`independentResolve` is [VK_FALSE](fundamentals.md#VK_FALSE), [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`resolveMode` **must** be equal to [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`stencilResolveMode`

- VUID-VkResolveImageInfo2-srcImage-10992\
  If `srcImage` has a depth-stencil format containing both a depth aspect and stencil aspect, and [VkPhysicalDeviceDepthStencilResolveProperties](limits.md#VkPhysicalDeviceDepthStencilResolveProperties)::`independentResolveNone` is [VK_FALSE](fundamentals.md#VK_FALSE), every element of `pRegions` **must** contain both depth and stencil aspects

### Valid Usage (Implicit)

- VUID-VkResolveImageInfo2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_RESOLVE_IMAGE_INFO_2](fundamentals.md#VkStructureType)

- VUID-VkResolveImageInfo2-pNext-pNext\
  `pNext` **must** be `NULL` or a pointer to a valid instance of [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)

- VUID-VkResolveImageInfo2-sType-unique\
  The `sType` value of each structure in the `pNext` chain **must** be unique

- VUID-VkResolveImageInfo2-srcImage-parameter\
  `srcImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkResolveImageInfo2-srcImageLayout-parameter\
  `srcImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkResolveImageInfo2-dstImage-parameter\
  `dstImage` **must** be a valid [VkImage](resources.md#VkImage) handle

- VUID-VkResolveImageInfo2-dstImageLayout-parameter\
  `dstImageLayout` **must** be a valid [VkImageLayout](resources.md#VkImageLayout) value

- VUID-VkResolveImageInfo2-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkImageResolve2](#VkImageResolve2) structures

- VUID-VkResolveImageInfo2-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-VkResolveImageInfo2-commonparent\
  Both of `dstImage`, and `srcImage` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

The `VkImageResolve2` structure is defined as:

    // Provided by VK_VERSION_1_3
    typedef struct VkImageResolve2 {
        VkStructureType             sType;
        const void*                 pNext;
        VkImageSubresourceLayers    srcSubresource;
        VkOffset3D                  srcOffset;
        VkImageSubresourceLayers    dstSubresource;
        VkOffset3D                  dstOffset;
        VkExtent3D                  extent;
    } VkImageResolve2;

    // Provided by VK_KHR_copy_commands2
    // Equivalent to VkImageResolve2
    typedef VkImageResolve2 VkImageResolve2KHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcSubresource` and `dstSubresource` are [VkImageSubresourceLayers](#VkImageSubresourceLayers) structures specifying the image subresources of the images used for the source and destination image data, respectively.

- `srcOffset` and `dstOffset` select the initial `x`, `y`, and `z` offsets in texels of the sub-regions of the source and destination image data.

- `extent` is the size in texels of the source image to resolve in `width`, `height` and `depth`.

### Valid Usage

- VUID-VkImageResolve2-aspectMask-10993\
  The `aspectMask` member of `srcSubresource` and `dstSubresource` **must** only contain [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits), [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits), or [VK_IMAGE_ASPECT_COLOR_BIT](resources.md#VkImageAspectFlagBits)

- VUID-VkImageResolve2-maintenance10-10994\
  If the [`maintenance10`](features.md#features-maintenance10) feature is not enabled, `srcSubresource` and `dstSubresource` **must** not contain [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits) or [VK_IMAGE_ASPECT_STENCIL_BIT](resources.md#VkImageAspectFlagBits)

<!-- -->

- VUID-VkImageResolve2-layerCount-08803\
  If neither of the `layerCount` members of `srcSubresource` or `dstSubresource` are [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the `layerCount` member of `srcSubresource` and `dstSubresource` **must** match

- VUID-VkImageResolve2-layerCount-08804\
  If one of the `layerCount` members of `srcSubresource` or `dstSubresource` is [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS), the other member **must** be either [VK_REMAINING_ARRAY_LAYERS](resources.md#VK_REMAINING_ARRAY_LAYERS) or equal to the `arrayLayers` member of the [VkImageCreateInfo](resources.md#VkImageCreateInfo) used to create the image minus `baseArrayLayer`

### Valid Usage (Implicit)

- VUID-VkImageResolve2-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_IMAGE_RESOLVE_2](fundamentals.md#VkStructureType)

- VUID-VkImageResolve2-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkImageResolve2-srcSubresource-parameter\
  `srcSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

- VUID-VkImageResolve2-dstSubresource-parameter\
  `dstSubresource` **must** be a valid [VkImageSubresourceLayers](#VkImageSubresourceLayers) structure

The `VkResolveImageModeInfoKHR` structure is defined as:

    // Provided by VK_KHR_maintenance10
    typedef struct VkResolveImageModeInfoKHR {
        VkStructureType           sType;
        const void*               pNext;
        VkResolveImageFlagsKHR    flags;
        VkResolveModeFlagBits     resolveMode;
        VkResolveModeFlagBits     stencilResolveMode;
    } VkResolveImageModeInfoKHR;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `flags` is a bitmask of [VkResolveImageFlagBitsKHR](#VkResolveImageFlagBitsKHR).

- `resolveMode` is a [VkResolveModeFlagBits](renderpass.md#VkResolveModeFlagBits) value defining how `srcImage` will be resolved into `dstImage` when resolving non-stencil values.

- `stencilResolveMode` is a [VkResolveModeFlagBits](renderpass.md#VkResolveModeFlagBits) value defining how `srcImage` will be resolved into `dstImage` when resolving stencil values.

### Valid Usage

- VUID-VkResolveImageModeInfoKHR-flags-10995\
  If `flags` includes [VK_RESOLVE_IMAGE_SKIP_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR), `flags` **must** not include [VK_RESOLVE_IMAGE_ENABLE_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR)

- VUID-VkResolveImageModeInfoKHR-flags-10996\
  If `flags` includes [VK_RESOLVE_IMAGE_SKIP_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR) or [VK_RESOLVE_IMAGE_ENABLE_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR), [`resolveSrgbFormatSupportsTransferFunctionControl`](limits.md#limits-resolveSrgbFormatSupportsTransferFunctionControl) **must** be [VK_TRUE](fundamentals.md#VK_TRUE)

- VUID-VkResolveImageModeInfoKHR-flags-10997\
  If `flags` includes [VK_RESOLVE_IMAGE_SKIP_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR) or [VK_RESOLVE_IMAGE_ENABLE_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR), `resolveMode` **must** be equal to [VK_RESOLVE_MODE_AVERAGE_BIT](renderpass.md#VkResolveModeFlagBitsKHR)

### Valid Usage (Implicit)

- VUID-VkResolveImageModeInfoKHR-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_RESOLVE_IMAGE_MODE_INFO_KHR](fundamentals.md#VkStructureType)

- VUID-VkResolveImageModeInfoKHR-flags-parameter\
  If `flags` is not `0`, `flags` **must** be a valid combination of [VkResolveImageFlagBitsKHR](#VkResolveImageFlagBitsKHR) values

- VUID-VkResolveImageModeInfoKHR-resolveMode-parameter\
  If `resolveMode` is not `0`, `resolveMode` **must** be a valid [VkResolveModeFlagBits](renderpass.md#VkResolveModeFlagBits) value

- VUID-VkResolveImageModeInfoKHR-stencilResolveMode-parameter\
  If `stencilResolveMode` is not `0`, `stencilResolveMode` **must** be a valid [VkResolveModeFlagBits](renderpass.md#VkResolveModeFlagBits) value

### Structure Chaining

[Extends the structure](fundamentals.md#fundamentals-validusage-pNext)

: - [VkResolveImageInfo2](#VkResolveImageInfo2)

Bits which **can** be set in [VkResolveImageModeInfoKHR](#VkResolveImageModeInfoKHR)::`flags`, describing additional properties of a resolve operation, are:

    // Provided by VK_KHR_maintenance10
    typedef enum VkResolveImageFlagBitsKHR {
      // Provided by VK_KHR_maintenance10 with VK_VERSION_1_3 or VK_KHR_copy_commands2
        VK_RESOLVE_IMAGE_SKIP_TRANSFER_FUNCTION_BIT_KHR = 0x00000001,
      // Provided by VK_KHR_maintenance10 with VK_VERSION_1_3 or VK_KHR_copy_commands2
        VK_RESOLVE_IMAGE_ENABLE_TRANSFER_FUNCTION_BIT_KHR = 0x00000002,
    } VkResolveImageFlagBitsKHR;

- [VK_RESOLVE_IMAGE_SKIP_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR) specifies that resolve operations happening to an sRGB encoded image **must** not convert samples from nonlinear to linear before averaging.

- [VK_RESOLVE_IMAGE_ENABLE_TRANSFER_FUNCTION_BIT_KHR](#VkResolveImageFlagBitsKHR) specifies that resolve operations happening to an sRGB encoded image **must** convert samples from nonlinear to linear before averaging.

<!-- -->

    // Provided by VK_KHR_maintenance10
    typedef VkFlags VkResolveImageFlagsKHR;

`VkResolveImageFlagsKHR` is a bitmask type for setting a mask of zero or more [VkResolveImageFlagBitsKHR](#VkResolveImageFlagBitsKHR).

## Buffer Markers {#copies-buffer-markers}

*Buffer marker write commands* are as follows:

`VkMemoryMarkerInfoAMD` is defined as:

    // Provided by VK_KHR_device_address_commands with VK_AMD_buffer_marker
    typedef struct VkMemoryMarkerInfoAMD {
        VkStructureType             sType;
        const void*                 pNext;
        VkPipelineStageFlags2KHR    stage;
        VkDeviceAddressRangeKHR     dstRange;
        VkAddressCommandFlagsKHR    dstFlags;
        uint32_t                    marker;
    } VkMemoryMarkerInfoAMD;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `stage` specifies the pipeline stage whose completion triggers the marker write.

- `dstRange` is the [VkDeviceAddressRangeKHR](fundamentals.md#VkDeviceAddressRangeKHR) where the marker will be written.

- `dstFlags` is a [VkAddressCommandFlagsKHR](fundamentals.md#VkAddressCommandFlagsKHR) value defining the copy flags for the destination address range.

- `marker` is the 32-bit value of the marker.

### Valid Usage

- VUID-VkMemoryMarkerInfoAMD-dstRange-13097\
  If the range specified by `dstRange` is not bound completely to memory when accessed, `dstFlags` **must** not include [VK_ADDRESS_COMMAND_FULLY_BOUND_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkMemoryMarkerInfoAMD-dstRange-13098\
  If the buffer from which the range specified by `dstRange` was queried was created with [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstFlags` **must** include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkMemoryMarkerInfoAMD-dstRange-13099\
  If the buffer from which the range specified by `dstRange` was queried was created without [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits), and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `dstFlags` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkMemoryMarkerInfoAMD-dstFlags-13100\
  `dstFlags` **must** not include both [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkMemoryMarkerInfoAMD-dstRange-13122\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `dstRange`, was created with [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `dstFlags` **must** include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkMemoryMarkerInfoAMD-dstRange-13123\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `dstRange`, was created without [VK_BUFFER_USAGE_STORAGE_BUFFER_BIT](resources.md#VkBufferUsageFlagBits), `dstFlags` **must** not include [VK_ADDRESS_COMMAND_STORAGE_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkMemoryMarkerInfoAMD-dstFlags-13101\
  `dstFlags` **must** not include both [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) and [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkMemoryMarkerInfoAMD-dstRange-13124\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `dstRange`, was created with [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `dstFlags` **must** include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR) or [VK_ADDRESS_COMMAND_UNKNOWN_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-VkMemoryMarkerInfoAMD-dstRange-13125\
  If any buffer, which is bound to a range of [VkDeviceMemory](memory.md#VkDeviceMemory) that overlaps the range backing `dstRange`, was created without [VK_BUFFER_USAGE_TRANSFORM_FEEDBACK_BUFFER_BIT_EXT](resources.md#VkBufferUsageFlagBits), `dstFlags` **must** not include [VK_ADDRESS_COMMAND_TRANSFORM_FEEDBACK_BUFFER_USAGE_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

<!-- -->

- VUID-VkMemoryMarkerInfoAMD-stage-03929\
  If the [`geometryShader`](features.md#features-geometryShader) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_GEOMETRY_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-03930\
  If the [`tessellationShader`](features.md#features-tessellationShader) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_TESSELLATION_CONTROL_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR) or [VK_PIPELINE_STAGE_2_TESSELLATION_EVALUATION_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-03931\
  If the [`conditionalRendering`](features.md#features-conditionalRendering) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_CONDITIONAL_RENDERING_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-03932\
  If the [`fragmentDensityMap`](features.md#features-fragmentDensityMap) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_FRAGMENT_DENSITY_PROCESS_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-03933\
  If the [`transformFeedback`](features.md#features-transformFeedback) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_TRANSFORM_FEEDBACK_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-03934\
  If the [`meshShader`](features.md#features-meshShader) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_MESH_SHADER_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-03935\
  If the [`taskShader`](features.md#features-taskShader) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_TASK_SHADER_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-07316\
  If neither of the [`shadingRateImage`](features.md#features-shadingRateImage) nor the [`attachmentFragmentShadingRate`](features.md#features-attachmentFragmentShadingRate) features are enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_FRAGMENT_SHADING_RATE_ATTACHMENT_BIT_KHR](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-04957\
  If the [`subpassShading`](features.md#features-subpassShading) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_SUBPASS_SHADER_BIT_HUAWEI](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-04995\
  If the [`invocationMask`](features.md#features-invocationMask) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_INVOCATION_MASK_BIT_HUAWEI](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-07946\
  If neither the [VK_NV_ray_tracing](../appendices/extensions.md#VK_NV_ray_tracing) extension nor the [`rayTracingPipeline`](features.md#features-rayTracingPipeline) feature are enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_RAY_TRACING_SHADER_BIT_KHR](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-10751\
  If the [`accelerationStructure`](features.md#features-accelerationStructure) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_ACCELERATION_STRUCTURE_BUILD_BIT_KHR](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-10752\
  If the [`rayTracingMaintenance1`](features.md#features-rayTracingMaintenance1) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_ACCELERATION_STRUCTURE_COPY_BIT_KHR](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-11541\
  If the [`VkPhysicalDeviceOpacityMicromapFeaturesEXT`::`micromap`](features.md#features-micromapEXT) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_MICROMAP_BUILD_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-VkMemoryMarkerInfoAMD-stage-13038\
  `stage` **must** include only a single pipeline stage

- VUID-VkMemoryMarkerInfoAMD-dstRange-13039\
  The buffer from which `dstRange` was queried **must** have been created with [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits) usage flag

- VUID-VkMemoryMarkerInfoAMD-dstRange-13040\
  `dstRange.address` **must** be a multiple of 4

- VUID-VkMemoryMarkerInfoAMD-dstRange-13041\
  `dstRange.size` **must** be greater than or equal to 4

### Valid Usage (Implicit)

- VUID-VkMemoryMarkerInfoAMD-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_MEMORY_MARKER_INFO_AMD](fundamentals.md#VkStructureType)

- VUID-VkMemoryMarkerInfoAMD-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkMemoryMarkerInfoAMD-stage-parameter\
  `stage` **must** be a valid combination of [VkPipelineStageFlagBits2KHR](synchronization.md#VkPipelineStageFlagBits2KHR) values

- VUID-VkMemoryMarkerInfoAMD-dstFlags-parameter\
  If `dstFlags` is not `0`, `dstFlags` **must** be a valid combination of [VkAddressCommandFlagBitsKHR](fundamentals.md#VkAddressCommandFlagBitsKHR) values

To write a 32-bit marker value into memory as a pipelined operation, call:

    // Provided by VK_KHR_device_address_commands with VK_AMD_buffer_marker
    void vkCmdWriteMarkerToMemoryAMD(
        VkCommandBuffer                             commandBuffer,
        const VkMemoryMarkerInfoAMD*                pInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pInfo` specifies a pointer to a [VkMemoryMarkerInfoAMD](#VkMemoryMarkerInfoAMD) structure defining parameters of this command.

When `vkCmdWriteMarkerToMemoryAMD` is submitted to a queue, it defines an execution dependency between prior operations and writing the marker value, as well as a memory dependency from earlier [buffer marker write commands](#copies-buffer-markers).

The first [synchronization scope](synchronization.md#synchronization-dependencies-scopes) includes operations performed by operations that occur earlier in [submission order](synchronization.md#synchronization-submission-order) in the pipeline stage identified by `pInfo->stage`. It additionally includes other [buffer marker write commands](#copies-buffer-markers) that occur earlier in [submission order](synchronization.md#synchronization-submission-order) that specified either the same `pInfo->stage` or a stage that is [logically earlier](synchronization.md#synchronization-pipeline-stages-order).

The second [synchronization scope](synchronization.md#synchronization-dependencies-scopes) includes only the buffer marker write.

The first [access scope](synchronization.md#synchronization-dependencies-access-scopes) includes only accesses performed by other [buffer marker write commands](#copies-buffer-markers).

The second [access scope](synchronization.md#synchronization-dependencies-access-scopes) is empty.

The access scope for buffer marker writes falls under the [VK_ACCESS_TRANSFER_WRITE_BIT](synchronization.md#VkAccessFlagBits) flag, and is performed by either `pInfo->stage` or [VK_PIPELINE_STAGE_TRANSFER_BIT](synchronization.md#VkPipelineStageFlagBits). [Synchronization commands](synchronization.md#synchronization) should specify this access flag and both pipeline stages when defining dependencies with this command.

  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Similar to `vkCmdWriteTimestamp2`, if an implementation is unable to write a marker at any specific pipeline stage, it **may** instead do so at any logically later stage.
  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------

  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Implementations **may** only support a limited number of pipelined marker write operations in flight at a given time. Thus an excessive number of marker write operations **may** degrade command execution performance.
  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

### Valid Usage

- VUID-vkCmdWriteMarkerToMemoryAMD-synchronization2-13042\
  The [`synchronization2`](features.md#features-synchronization2) feature **must** be enabled

- VUID-vkCmdWriteMarkerToMemoryAMD-pInfo-13043\
  `pInfo->stage` **must** include only stages that are valid for the queue family that was used to create the command pool that `commandBuffer` was allocated from

- VUID-vkCmdWriteMarkerToMemoryAMD-commandBuffer-13044\
  If `commandBuffer` is an unprotected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `pInfo->dstFlags` **must** not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-vkCmdWriteMarkerToMemoryAMD-commandBuffer-13045\
  If `commandBuffer` is a protected command buffer and [`protectedNoFault`](devsandqueues.md#limits-protectedNoFault) is not supported, `pInfo->dstFlags` **must** include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR)

- VUID-vkCmdWriteMarkerToMemoryAMD-pInfo-13046\
  If `pInfo->dstFlags` includes [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR), the buffer from which `pInfo->dstRange` was queried **must** have been created with [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits)

- VUID-vkCmdWriteMarkerToMemoryAMD-pInfo-13047\
  If `pInfo->dstFlags` does not include [VK_ADDRESS_COMMAND_PROTECTED_BIT_KHR](fundamentals.md#VkAddressCommandFlagBitsKHR), the buffer from which `pInfo->dstRange` was queried **must** have been created without [VK_BUFFER_CREATE_PROTECTED_BIT](resources.md#VkBufferCreateFlagBits)

### Valid Usage (Implicit)

- VUID-vkCmdWriteMarkerToMemoryAMD-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdWriteMarkerToMemoryAMD-pInfo-parameter\
  `pInfo` **must** be a valid pointer to a valid [VkMemoryMarkerInfoAMD](#VkMemoryMarkerInfoAMD) structure

- VUID-vkCmdWriteMarkerToMemoryAMD-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdWriteMarkerToMemoryAMD-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdWriteMarkerToMemoryAMD-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdWriteMarkerToMemoryAMD-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdWriteMarkerToMemoryAMD is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To write a 32-bit marker value into a buffer as a pipelined operation, call:

  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     This functionality is superseded by [vkCmdWriteMarkerToMemoryAMD](#vkCmdWriteMarkerToMemoryAMD). See [Legacy Functionality](../appendices/legacy.md#legacy-buffer-commands) for more information.
  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

    // Provided by VK_AMD_buffer_marker with VK_VERSION_1_3 or VK_KHR_synchronization2
    void vkCmdWriteBufferMarker2AMD(
        VkCommandBuffer                             commandBuffer,
        VkPipelineStageFlags2                       stage,
        VkBuffer                                    dstBuffer,
        VkDeviceSize                                dstOffset,
        uint32_t                                    marker);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `stage` specifies the pipeline stage whose completion triggers the marker write.

- `dstBuffer` is the buffer where the marker will be written.

- `dstOffset` is the byte offset into the buffer where the marker will be written.

- `marker` is the 32-bit value of the marker.

When `vkCmdWriteBufferMarker2AMD` is submitted to a queue, it defines an execution dependency between prior operations and writing the marker value, as well as a memory dependency from earlier [buffer marker write commands](#copies-buffer-markers).

The first [synchronization scope](synchronization.md#synchronization-dependencies-scopes) includes operations performed by operations that occur earlier in [submission order](synchronization.md#synchronization-submission-order) in the pipeline stage identified by `pipelineStage`. It additionally includes other [buffer marker write commands](#copies-buffer-markers) that occur earlier in [submission order](synchronization.md#synchronization-submission-order) that specified either the same `pipelineStage` or a stage that is [logically earlier](synchronization.md#synchronization-pipeline-stages-order).

The second [synchronization scope](synchronization.md#synchronization-dependencies-scopes) includes only the buffer marker write.

The first [access scope](synchronization.md#synchronization-dependencies-access-scopes) includes only accesses performed by other [buffer marker write commands](#copies-buffer-markers).

The second [access scope](synchronization.md#synchronization-dependencies-access-scopes) is empty.

The access scope for buffer marker writes falls under the [VK_ACCESS_TRANSFER_WRITE_BIT](synchronization.md#VkAccessFlagBits) flag, and is performed by either `pipelineStage` or [VK_PIPELINE_STAGE_TRANSFER_BIT](synchronization.md#VkPipelineStageFlagBits). [Synchronization commands](synchronization.md#synchronization) should specify this access flag and both pipeline stages when defining dependencies with this command.

  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Similar to `vkCmdWriteTimestamp2`, if an implementation is unable to write a marker at any specific pipeline stage, it **may** instead do so at any logically later stage.
  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------

  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Implementations **may** only support a limited number of pipelined marker write operations in flight at a given time. Thus an excessive number of marker write operations **may** degrade command execution performance.
  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

### Valid Usage

- VUID-vkCmdWriteBufferMarker2AMD-stage-03929\
  If the [`geometryShader`](features.md#features-geometryShader) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_GEOMETRY_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-03930\
  If the [`tessellationShader`](features.md#features-tessellationShader) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_TESSELLATION_CONTROL_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR) or [VK_PIPELINE_STAGE_2_TESSELLATION_EVALUATION_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-03931\
  If the [`conditionalRendering`](features.md#features-conditionalRendering) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_CONDITIONAL_RENDERING_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-03932\
  If the [`fragmentDensityMap`](features.md#features-fragmentDensityMap) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_FRAGMENT_DENSITY_PROCESS_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-03933\
  If the [`transformFeedback`](features.md#features-transformFeedback) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_TRANSFORM_FEEDBACK_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-03934\
  If the [`meshShader`](features.md#features-meshShader) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_MESH_SHADER_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-03935\
  If the [`taskShader`](features.md#features-taskShader) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_TASK_SHADER_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-07316\
  If neither of the [`shadingRateImage`](features.md#features-shadingRateImage) nor the [`attachmentFragmentShadingRate`](features.md#features-attachmentFragmentShadingRate) features are enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_FRAGMENT_SHADING_RATE_ATTACHMENT_BIT_KHR](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-04957\
  If the [`subpassShading`](features.md#features-subpassShading) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_SUBPASS_SHADER_BIT_HUAWEI](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-04995\
  If the [`invocationMask`](features.md#features-invocationMask) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_INVOCATION_MASK_BIT_HUAWEI](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-07946\
  If neither the [VK_NV_ray_tracing](../appendices/extensions.md#VK_NV_ray_tracing) extension nor the [`rayTracingPipeline`](features.md#features-rayTracingPipeline) feature are enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_RAY_TRACING_SHADER_BIT_KHR](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-10751\
  If the [`accelerationStructure`](features.md#features-accelerationStructure) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_ACCELERATION_STRUCTURE_BUILD_BIT_KHR](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-10752\
  If the [`rayTracingMaintenance1`](features.md#features-rayTracingMaintenance1) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_ACCELERATION_STRUCTURE_COPY_BIT_KHR](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-stage-11541\
  If the [`VkPhysicalDeviceOpacityMicromapFeaturesEXT`::`micromap`](features.md#features-micromapEXT) feature is not enabled, `stage` **must** not contain [VK_PIPELINE_STAGE_2_MICROMAP_BUILD_BIT_EXT](synchronization.md#VkPipelineStageFlagBits2KHR)

- VUID-vkCmdWriteBufferMarker2AMD-synchronization2-03893\
  The [`synchronization2`](features.md#features-synchronization2) feature **must** be enabled

- VUID-vkCmdWriteBufferMarker2AMD-stage-03894\
  `stage` **must** include only a single pipeline stage

- VUID-vkCmdWriteBufferMarker2AMD-stage-03895\
  `stage` **must** include only stages that are valid for the queue family that was used to create the command pool that `commandBuffer` was allocated from

- VUID-vkCmdWriteBufferMarker2AMD-dstOffset-03896\
  `dstOffset` **must** be less than or equal to the size of `dstBuffer` minus `4`

- VUID-vkCmdWriteBufferMarker2AMD-dstBuffer-03897\
  `dstBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdWriteBufferMarker2AMD-dstBuffer-03898\
  If `dstBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdWriteBufferMarker2AMD-dstOffset-03899\
  `dstOffset` **must** be a multiple of `4`

### Valid Usage (Implicit)

- VUID-vkCmdWriteBufferMarker2AMD-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdWriteBufferMarker2AMD-stage-parameter\
  If `stage` is not `0`, `stage` **must** be a valid combination of [VkPipelineStageFlagBits2](synchronization.md#VkPipelineStageFlagBits2) values

- VUID-vkCmdWriteBufferMarker2AMD-dstBuffer-parameter\
  `dstBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdWriteBufferMarker2AMD-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdWriteBufferMarker2AMD-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdWriteBufferMarker2AMD-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdWriteBufferMarker2AMD-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdWriteBufferMarker2AMD-commonparent\
  Both of `commandBuffer`, and `dstBuffer` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdWriteBufferMarker2AMD is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

To write a 32-bit marker value into a buffer as a pipelined operation, call:

    // Provided by VK_AMD_buffer_marker
    void vkCmdWriteBufferMarkerAMD(
        VkCommandBuffer                             commandBuffer,
        VkPipelineStageFlagBits                     pipelineStage,
        VkBuffer                                    dstBuffer,
        VkDeviceSize                                dstOffset,
        uint32_t                                    marker);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pipelineStage` is a [VkPipelineStageFlagBits](synchronization.md#VkPipelineStageFlagBits) value specifying the pipeline stage whose completion triggers the marker write.

- `dstBuffer` is the buffer where the marker will be written to.

- `dstOffset` is the byte offset into the buffer where the marker will be written to.

- `marker` is the 32-bit value of the marker.

When `vkCmdWriteBufferMarkerAMD` is submitted to a queue, it defines an execution dependency between prior operations and writing the marker value, as well as a memory dependency from earlier [buffer marker write commands](#copies-buffer-markers).

The first [synchronization scope](synchronization.md#synchronization-dependencies-scopes) includes operations performed by operations that occur earlier in [submission order](synchronization.md#synchronization-submission-order) in the pipeline stage identified by `pipelineStage`. It additionally includes other [buffer marker write commands](#copies-buffer-markers) that occur earlier in [submission order](synchronization.md#synchronization-submission-order) that specified either the same `pipelineStage` or a stage that is [logically earlier](synchronization.md#synchronization-pipeline-stages-order).

The second [synchronization scope](synchronization.md#synchronization-dependencies-scopes) includes only the buffer marker write.

The first [access scope](synchronization.md#synchronization-dependencies-access-scopes) includes only accesses performed by other [buffer marker write commands](#copies-buffer-markers).

The second [access scope](synchronization.md#synchronization-dependencies-access-scopes) is empty.

The access scope for buffer marker writes falls under the [VK_ACCESS_TRANSFER_WRITE_BIT](synchronization.md#VkAccessFlagBits) flag, and is performed by either `pipelineStage` or [VK_PIPELINE_STAGE_TRANSFER_BIT](synchronization.md#VkPipelineStageFlagBits). [Synchronization commands](synchronization.md#synchronization) should specify this access flag and both pipeline stages when defining dependencies with this command.

  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Similar to `vkCmdWriteTimestamp`, if an implementation is unable to write a marker at any specific pipeline stage, it **may** instead do so at any logically later stage.
  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------

  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     Implementations **may** only support a limited number of pipelined marker write operations in flight at a given time, thus an excessive number of marker write operations **may** degrade command execution performance.
  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

### Valid Usage

- VUID-vkCmdWriteBufferMarkerAMD-pipelineStage-04074\
  `pipelineStage` **must** be a [valid stage](synchronization.md#synchronization-pipeline-stages-supported) for the queue family that was used to create the command pool that `commandBuffer` was allocated from

- VUID-vkCmdWriteBufferMarkerAMD-pipelineStage-04075\
  If the [`geometryShader`](features.md#features-geometryShader) feature is not enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_GEOMETRY_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-pipelineStage-04076\
  If the [`tessellationShader`](features.md#features-tessellationShader) feature is not enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_TESSELLATION_CONTROL_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits) or [VK_PIPELINE_STAGE_TESSELLATION_EVALUATION_SHADER_BIT](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-pipelineStage-04077\
  If the [`conditionalRendering`](features.md#features-conditionalRendering) feature is not enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_CONDITIONAL_RENDERING_BIT_EXT](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-pipelineStage-04078\
  If the [`fragmentDensityMap`](features.md#features-fragmentDensityMap) feature is not enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_FRAGMENT_DENSITY_PROCESS_BIT_EXT](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-pipelineStage-04079\
  If the [`transformFeedback`](features.md#features-transformFeedback) feature is not enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_TRANSFORM_FEEDBACK_BIT_EXT](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-pipelineStage-04080\
  If the [`meshShader`](features.md#features-meshShader) feature is not enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_MESH_SHADER_BIT_EXT](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-pipelineStage-07077\
  If the [`taskShader`](features.md#features-taskShader) feature is not enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_TASK_SHADER_BIT_EXT](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-shadingRateImage-07314\
  If neither of the [`shadingRateImage`](features.md#features-shadingRateImage) or the [`attachmentFragmentShadingRate`](features.md#features-attachmentFragmentShadingRate) features are enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_FRAGMENT_SHADING_RATE_ATTACHMENT_BIT_KHR](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-synchronization2-06489\
  If the [`synchronization2`](features.md#features-synchronization2) feature is not enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_NONE](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-rayTracingPipeline-07943\
  If neither of the [VK_NV_ray_tracing](../appendices/extensions.md#VK_NV_ray_tracing) extension or the [`rayTracingPipeline`](features.md#features-rayTracingPipeline) feature are enabled, `pipelineStage` **must** not be [VK_PIPELINE_STAGE_RAY_TRACING_SHADER_BIT_KHR](synchronization.md#VkPipelineStageFlagBits)

- VUID-vkCmdWriteBufferMarkerAMD-dstOffset-01798\
  `dstOffset` **must** be less than or equal to the size of `dstBuffer` minus `4`

- VUID-vkCmdWriteBufferMarkerAMD-dstBuffer-01799\
  `dstBuffer` **must** have been created with the [VK_BUFFER_USAGE_TRANSFER_DST_BIT](resources.md#VkBufferUsageFlagBits) usage flag set

- VUID-vkCmdWriteBufferMarkerAMD-dstBuffer-01800\
  If `dstBuffer` is non-sparse then it **must** be bound completely and contiguously to a single `VkDeviceMemory` object

- VUID-vkCmdWriteBufferMarkerAMD-dstOffset-01801\
  `dstOffset` **must** be a multiple of `4`

### Valid Usage (Implicit)

- VUID-vkCmdWriteBufferMarkerAMD-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdWriteBufferMarkerAMD-pipelineStage-parameter\
  If `pipelineStage` is not `0`, `pipelineStage` **must** be a valid [VkPipelineStageFlagBits](synchronization.md#VkPipelineStageFlagBits) value

- VUID-vkCmdWriteBufferMarkerAMD-dstBuffer-parameter\
  `dstBuffer` **must** be a valid [VkBuffer](resources.md#VkBuffer) handle

- VUID-vkCmdWriteBufferMarkerAMD-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdWriteBufferMarkerAMD-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdWriteBufferMarkerAMD-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdWriteBufferMarkerAMD-videocoding\
  This command **must** only be called outside of a video coding scope

- VUID-vkCmdWriteBufferMarkerAMD-commonparent\
  Both of `commandBuffer`, and `dstBuffer` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Both                                                    | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdWriteBufferMarkerAMD is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

## Copying Data Between Tensors {#copies-tensors}

[vkCmdCopyTensorARM](#vkCmdCopyTensorARM) performs tensor copies in a similar manner to a host memcpy. It does not perform general-purpose conversions such as scaling, resizing, or format conversions. Rather, it simply copies raw tensor data. [vkCmdCopyTensorARM](#vkCmdCopyTensorARM) **can** copy between tensors with different formats, provided the formats are compatible. Tensor formats are compatible if they share the same class, as shown in the [Compatible Formats](formats.md#formats-compatibility) table.

To copy data between tensor objects, call:

    // Provided by VK_ARM_tensors
    void vkCmdCopyTensorARM(
        VkCommandBuffer                             commandBuffer,
        const VkCopyTensorInfoARM*                  pCopyTensorInfo);

- `commandBuffer` is the command buffer into which the command will be recorded.

- `pCopyTensorInfo` is a pointer to a [VkCopyTensorInfoARM](#VkCopyTensorInfoARM) structure describing the copy parameters.

### Valid Usage (Implicit)

- VUID-vkCmdCopyTensorARM-commandBuffer-parameter\
  `commandBuffer` **must** be a valid [VkCommandBuffer](cmdbuffers.md#VkCommandBuffer) handle

- VUID-vkCmdCopyTensorARM-pCopyTensorInfo-parameter\
  `pCopyTensorInfo` **must** be a valid pointer to a valid [VkCopyTensorInfoARM](#VkCopyTensorInfoARM) structure

- VUID-vkCmdCopyTensorARM-commandBuffer-recording\
  `commandBuffer` **must** be in the [recording state](cmdbuffers.md#commandbuffers-lifecycle)

- VUID-vkCmdCopyTensorARM-commandBuffer-cmdpool\
  The `VkCommandPool` that `commandBuffer` was allocated from **must** support [VK_QUEUE_COMPUTE_BIT](devsandqueues.md#VkQueueFlagBits), [VK_QUEUE_GRAPHICS_BIT](devsandqueues.md#VkQueueFlagBits), or [VK_QUEUE_TRANSFER_BIT](devsandqueues.md#VkQueueFlagBits) operations

- VUID-vkCmdCopyTensorARM-renderpass\
  This command **must** only be called outside of a render pass instance

- VUID-vkCmdCopyTensorARM-suspended\
  This command **must** not be called between suspended render pass instances

- VUID-vkCmdCopyTensorARM-videocoding\
  This command **must** only be called outside of a video coding scope

### Host Synchronization

- Host access to `commandBuffer` **must** be externally synchronized

- Host access to the `VkCommandPool` that `commandBuffer` was allocated from **must** be externally synchronized

### Command Properties

+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+
| [Command Buffer Levels](cmdbuffers.md#VkCommandBufferLevel) | [Render Pass Scope](renderpass.md#vkCmdBeginRenderPass) | [Video Coding Scope](videocoding.md#vkCmdBeginVideoCodingKHR) | [Supported Queue Types](devsandqueues.md#VkQueueFlagBits) | [Command Type](fundamentals.md#fundamentals-queueoperation-command-types) |
+=============================================================+=========================================================+===============================================================+===========================================================+===========================================================================+
| Primary\                                                    | Outside                                                 | Outside                                                       | VK_QUEUE_COMPUTE_BIT\                                     | Action                                                                    |
| Secondary                                                   |                                                         |                                                               | VK_QUEUE_GRAPHICS_BIT\                                    |                                                                           |
|                                                             |                                                         |                                                               | VK_QUEUE_TRANSFER_BIT                                     |                                                                           |
+-------------------------------------------------------------+---------------------------------------------------------+---------------------------------------------------------------+-----------------------------------------------------------+---------------------------------------------------------------------------+

### Conditional Rendering

vkCmdCopyTensorARM is not affected by [conditional rendering](drawing.md#drawing-conditional-rendering)

The `VkCopyTensorInfoARM` structure is defined as:

    // Provided by VK_ARM_tensors
    typedef struct VkCopyTensorInfoARM {
        VkStructureType           sType;
        const void*               pNext;
        VkTensorARM               srcTensor;
        VkTensorARM               dstTensor;
        uint32_t                  regionCount;
        const VkTensorCopyARM*    pRegions;
    } VkCopyTensorInfoARM;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `srcTensor` is the source tensor.

- `dstTensor` is the destination tensor.

- `regionCount` is the number of regions to copy.

- `pRegions` is a pointer to an array of [VkTensorCopyARM](#VkTensorCopyARM) structures specifying the regions to copy.

Each region in `pRegions` describes a region to be copied from the source tensor to a corresponding region of the destination tensor. `srcTensor` and `dstTensor` **can** be the same tensor or alias the same memory.

The formats of `srcTensor` and `dstTensor` **must** be compatible. Formats are compatible if they share the same class, as shown in the [Compatible Formats](formats.md#formats-compatibility) table.

`vkCmdCopyTensorARM` allows copying between *size-compatible* internal formats.

### Valid Usage

- VUID-VkCopyTensorInfoARM-dimensionCount-09684\
  `srcTensor` and `dstTensor` **must** have been created with equal values for [VkTensorDescriptionARM](resources.md#VkTensorDescriptionARM)::`dimensionCount`

- VUID-VkCopyTensorInfoARM-pDimensions-09685\
  For each of the elements of [VkTensorDescriptionARM](resources.md#VkTensorDescriptionARM)::`pDimensions`, `srcTensor` and `dstTensor` **must** be the same size

- VUID-VkCopyTensorInfoARM-regionCount-09686\
  `regionCount` must be equal to 1

- VUID-VkCopyTensorInfoARM-pRegions-09687\
  Each element of `pRegions` **must** be a [VkTensorCopyARM](#VkTensorCopyARM) structure whose `pSrcOffset` is `NULL` or has all its elements equal to `0`

- VUID-VkCopyTensorInfoARM-pRegions-09688\
  Each element of `pRegions` **must** be a [VkTensorCopyARM](#VkTensorCopyARM) structure whose `pDstOffset` is `NULL` or has all its elements equal to `0`

- VUID-VkCopyTensorInfoARM-pRegions-09689\
  Each element of `pRegions` **must** be a [VkTensorCopyARM](#VkTensorCopyARM) structure whose `pExtent` is `NULL` or equal to the [VkTensorDescriptionARM](resources.md#VkTensorDescriptionARM)::`pDimensions` array specified when `srcTensor` and `dstTensor` were created

- VUID-VkCopyTensorInfoARM-pRegions-09954\
  Each element of `pRegions` **must** be a [VkTensorCopyARM](#VkTensorCopyARM) structure whose `dimensionCount`, if it is not equal to 0, is equal to the largest of the [VkTensorDescriptionARM](resources.md#VkTensorDescriptionARM)::`dimensionCount` of `srcTensor` or `dstTensor`

- VUID-VkCopyTensorInfoARM-srcTensor-09690\
  The [format features](resources.md#resources-tensor-view-format-features) of `srcTensor` **must** contain [VK_FORMAT_FEATURE_2_TRANSFER_SRC_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-VkCopyTensorInfoARM-srcTensor-09691\
  `srcTensor` **must** have been created with the [VK_TENSOR_USAGE_TRANSFER_SRC_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-VkCopyTensorInfoARM-dstTensor-09692\
  The [format features](resources.md#resources-tensor-view-format-features) of `dstTensor` **must** contain [VK_FORMAT_FEATURE_2_TRANSFER_DST_BIT](formats.md#VkFormatFeatureFlagBits2KHR)

- VUID-VkCopyTensorInfoARM-dstTensor-09693\
  `dstTensor` **must** have been created with the [VK_TENSOR_USAGE_TRANSFER_DST_BIT_ARM](resources.md#VkTensorUsageFlagBitsARM) usage flag set

- VUID-VkCopyTensorInfoARM-srcTensor-09694\
  If `srcTensor` is non-sparse then it **must** be bound completely and contiguously to a single [VkDeviceMemory](memory.md#VkDeviceMemory) object

- VUID-VkCopyTensorInfoARM-dstTensor-09695\
  If `dstTensor` is non-sparse then it **must** be bound completely and contiguously to a single [VkDeviceMemory](memory.md#VkDeviceMemory) object

### Valid Usage (Implicit)

- VUID-VkCopyTensorInfoARM-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_COPY_TENSOR_INFO_ARM](fundamentals.md#VkStructureType)

- VUID-VkCopyTensorInfoARM-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkCopyTensorInfoARM-srcTensor-parameter\
  `srcTensor` **must** be a valid [VkTensorARM](resources.md#VkTensorARM) handle

- VUID-VkCopyTensorInfoARM-dstTensor-parameter\
  `dstTensor` **must** be a valid [VkTensorARM](resources.md#VkTensorARM) handle

- VUID-VkCopyTensorInfoARM-pRegions-parameter\
  `pRegions` **must** be a valid pointer to an array of `regionCount` valid [VkTensorCopyARM](#VkTensorCopyARM) structures

- VUID-VkCopyTensorInfoARM-regionCount-arraylength\
  `regionCount` **must** be greater than `0`

- VUID-VkCopyTensorInfoARM-commonparent\
  Both of `dstTensor`, and `srcTensor` **must** have been created, allocated, or retrieved from the same [VkDevice](devsandqueues.md#VkDevice)

The `VkTensorCopyARM` structure is defined as:

    // Provided by VK_ARM_tensors
    typedef struct VkTensorCopyARM {
        VkStructureType    sType;
        const void*        pNext;
        uint32_t           dimensionCount;
        const uint64_t*    pSrcOffset;
        const uint64_t*    pDstOffset;
        const uint64_t*    pExtent;
    } VkTensorCopyARM;

- `sType` is a [VkStructureType](fundamentals.md#VkStructureType) value identifying this structure.

- `pNext` is `NULL` or a pointer to a structure extending this structure.

- `dimensionCount` is the number of elements in the `pSrcOffset`, `pDstOffset` and `pExtent` arrays.

- `pSrcOffset` is `NULL` or an array of size `dimensionCount` providing an offset into the source tensor. When `pSrcOffset` is `NULL`, the offset into the source tensor is `0` in all dimensions.

- `pDstOffset` is `NULL` or an array of size `dimensionCount` providing an offset into the destination tensor. When `pDstOffset` is `NULL`, the offset into the destination tensor is `0` in all dimensions.

- `pExtent` is `NULL` or an array of size `dimensionCount` providing the number of elements to copy in each dimension. When `pExtent` is `NULL`, the number of elements to copy is taken as the total number of elements in each dimension of the source tensor.

### Valid Usage

- VUID-VkTensorCopyARM-dimensionCount-09955\
  `dimensionCount` **must** be greater than 0 if `pSrcOffset`, `pDstOffset`, or `pExtent` is not `NULL`

### Valid Usage (Implicit)

- VUID-VkTensorCopyARM-sType-sType\
  `sType` **must** be [VK_STRUCTURE_TYPE_TENSOR_COPY_ARM](fundamentals.md#VkStructureType)

- VUID-VkTensorCopyARM-pNext-pNext\
  `pNext` **must** be `NULL`

- VUID-VkTensorCopyARM-pSrcOffset-parameter\
  If `dimensionCount` is not `0`, and `pSrcOffset` is not `NULL`, `pSrcOffset` **must** be a valid pointer to an array of `dimensionCount` `uint64_t` values

- VUID-VkTensorCopyARM-pDstOffset-parameter\
  If `dimensionCount` is not `0`, and `pDstOffset` is not `NULL`, `pDstOffset` **must** be a valid pointer to an array of `dimensionCount` `uint64_t` values

- VUID-VkTensorCopyARM-pExtent-parameter\
  If `dimensionCount` is not `0`, and `pExtent` is not `NULL`, `pExtent` **must** be a valid pointer to an array of `dimensionCount` `uint64_t` values
