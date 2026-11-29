# Sampling

Sampling is performed on [images](images.md#images), typically in conjunction with a sampler, to return a value based on a neighborhood of texels in an image.

Sampling instructions include the functionality of the following SPIR-V Image Instructions:

- `OpImageSample*` and `OpImageSparseSample*` read one or more neighboring texels of the image, and [filter](#textures-texel-filtering) the texel values based on the state of the sampler.

  - Instructions with `ImplicitLod` in the name [determine](#textures-level-of-detail-operation) the LOD used in the sampling operation based on the coordinates used in neighboring fragments.

  - Instructions with `ExplicitLod` in the name [determine](#textures-level-of-detail-operation) the LOD used in the sampling operation based on additional coordinates.

  - Instructions with `Proj` in the name apply homogeneous [projection](#textures-projection) to the coordinates.

- `OpImageFetch` and `OpImageSparseFetch` return a single texel of the image. No sampler is used.

- `OpImage*Gather`, `OpImageGatherQCOM`, and `OpImageSparse*Gather` read neighboring texels and [return a single component](#textures-gather) of each.

- `OpImageSampleFootprintNV` identifies and returns information about the set of texels in the image that would be accessed by an equivalent `OpImageSample*` instruction.

- `OpImage*Dref*` instructions apply [depth comparison](#textures-depth-compare-operation) on the texel values.

- `OpImageSparse*` instructions additionally return a [sparse residency](#textures-sparse-residency) code.

- `OpImageQueryLod` returns the LOD parameters that would be used in a sample operation. The actual operation is not performed.

- `OpImageSampleWeightedQCOM` reads a 2D neighborhood of texels and computes a weighted average using weight values from a separate weight texture.

- `opImageBlockMatchSADQCOM` and `opImageBlockMatchSSDQCOM` compare 2D neighborhoods of texels from two textures.

- `OpImageBoxFilterQCOM` reads a 2D neighborhood of texels and computes a weighted average of the texels.

- `opImageBlockMatchWindowSADQCOM` and `opImageBlockMatchWindowSSDQCOM` compare 2D neighborhoods of texels from two textures with the comparison repeated across a window region in the target texture.

- `opImageBlockMatchGatherSADQCOM` and `opImageBlockMatchWindowSSDQCOM` compare four 2D neighborhoods of texels from a target texture with a single 2D neighborhood in the reference texture. The R component of each comparison is gathered and returned in the output.

## Sampling Coordinate Systems {#textures-texel-coordinate-systems}

There are three sampling coordinate systems used in this chapter:

- [Normalized Sampling Coordinates](#textures-sampling-coordinate-normalized)

- [Unnormalized Sampling Coordinates](#textures-sampling-coordinate-unnormalized)

- [Integer Sampling Coordinates](#textures-sampling-coordinate-integer)

SPIR-V `opImageBlockMatchSADQCOM`, `opImageBlockMatchSSDQCOM`, `opImageBlockMatchWindowSADQCOM`, `opImageBlockMatchWindowSSDQCOM`, `OpImageFetch`, and `OpImageSparseFetch` instructions use integer sampling coordinates.

Other image instructions **can** use either normalized or unnormalized sampling coordinates (selected by the `unnormalizedCoordinates` state of the sampler used in the instruction), but there are [limitations](samplers.md#samplers-unnormalizedCoordinates) on what operations, image state, and sampler state are supported. Normalized coordinates are logically [converted](#textures-normalized-to-unnormalized) to unnormalized as part of image operations, and [certain steps](#textures-normalized-operations) are only performed on normalized coordinates. The array layer coordinate is always treated as unnormalized even when other coordinates are normalized.

### Normalized Sampling Coordinates {#textures-sampling-coordinate-normalized}

Normalized sampling coordinates are referred to as (s,t,r,q,a), with the coordinates having the following meanings:

- s: Coordinate in the first dimension of an image.

- t: Coordinate in the second dimension of an image.

- r: Coordinate in the third dimension of an image.

  - (s,t,r) are interpreted as a direction vector for Cube images.

- q: Fourth coordinate, for homogeneous (projective) coordinates.

- a: Coordinate for array layer.

The values s,t,r,q,a are all floating-point values. Values of s,t,r in the normalized range \[0.0,1.0\] and a in the range \[0.0, layers - 1\] correspond to locations in the image being sampled, where layers is the dimension of the image with the same name. The value q is used as a divisor for each of s,t,r, rather than directly corresponding to a location in an image.

The coordinates are extracted from the SPIR-V operand based on the dimensionality of the image variable and type of instruction. For `Proj` instructions, the components are in order (s, \[t,\] \[r,\] q), with t and r being conditionally present based on the `Dim` of the image. For non-`Proj` instructions, the coordinates are (s \[,t\] \[,r\] \[,a\]), with t and r being conditionally present based on the `Dim` of the image and a being conditionally present based on the `Arrayed` property of the image. Projective image instructions are not supported on `Arrayed` images.

### Unnormalized Sampling Coordinates {#textures-sampling-coordinate-unnormalized}

Unnormalized sampling coordinates are referred to as (u,v,w,a), with the coordinates having the following meanings:

- u: Coordinate in the first dimension of an image.

- v: Coordinate in the second dimension of an image.

- w: Coordinate in the third dimension of an image.

- a: Coordinate for array layer.

The values u,v,w,a are all floating-point values, with values in the ranges \[0.0,width), \[0.0, height), \[0.0, depth), and \[0,layers-1\] corresponding to locations in the image being sampled. The values width, height, depth, and layers are the dimensions of the accessed [image](images.md#images).

Only the u and v coordinates are directly extracted from the SPIR-V operand, because only 1D and 2D (non-`Arrayed`) dimensionalities support unnormalized coordinates. The components are in order (u \[,v\]), with v being conditionally present when the dimensionality is 2D. When normalized coordinates are converted to unnormalized coordinates, all four coordinates are used.

### Integer Sampling Coordinates {#textures-sampling-coordinate-integer}

Integer sampling coordinates are referred to as (i,j,k,l,n), with the coordinates having the following meanings:

- i: Coordinate in the first dimension of an image.

- j: Coordinate in the second dimension of an image.

- k: Coordinate in the third dimension of an image.

- l: Coordinate for array layer.

- n: Index of the sample within the texel.

The values i,j,k,l,n are all integer values, with values in the ranges \[0,width), \[0, height), \[0, depth), \[0,layers), and \[0,samples) corresponding to locations in the image being sampled. The values width, height, depth, layers, and samples are the dimensions of the accessed [image](images.md#images).

They are extracted from the SPIR-V operand in order (i \[,j\] \[,k\] \[,l\] \[,n\]), with j and k conditionally present based on the `Dim` of the image, and l conditionally present based on the `Arrayed` property of the image. n is conditionally present and is taken from the `Sample` image operand.

Integer coordinates are used as [image coordinates](images.md#images) to perform an [image read](images.md#images-reads) after sampling calculations, directly translating each coordinate as follows:

- i → x

- j → y

- k → z

- l → layer

- n → sample

level is calculated separately via the `Lod` image operand if present, or is set to 0 otherwise.

Integer sampling coordinates are used as [image coordinates](images.md#images) to perform an [image read](images.md#images-reads) after sampling calculations, directly translating each coordinate as follows:

- x = i

- y = j

- z = k

- layer = l + [VkImageSubresourceRange](resources.md#VkImageSubresourceRange)::`baseArrayLayer`

- sample = n

### Sampling Coordinate Diagrams {#textures-texel-coordinate-systems-diagrams}

The following diagrams illustrate the different sampling coordinate systems for 2D images.

![Sampling coordinates for linear filtering on an eight by four grid of texels (i from 0 to 7, j from 0 to 3), with a black dot at each texel center, unnormalized axes u (0.0 to 8.0) and v (0.0 to 4.0) and normalized axes s and t (0.0 to 1.0). The sample point (u, v) near texel i=5, j=0 is shifted by half a texel to (u-0.5, v-0.5). A dashed red box marks the four texels i0j0, i1j0, i0j1 and i1j1 that are filtered, with fractions alpha and beta, and a second dashed box marks the same four texels moved by an offset (delta i, delta j) to i=1, j=1.](https://docs.vulkan.org/spec/latest/_images/vulkantexture0-ll.svg) Figure 1. Texel Coordinate Systems, Linear Filtering

The Texel Coordinate Systems - For the example shown of an 8×4 texel two dimensional image.

- Normalized texel coordinates:

  - The s coordinate goes from 0.0 to 1.0.

  - The t coordinate goes from 0.0 to 1.0.

- Unnormalized texel coordinates:

  - The u coordinate within the range 0.0 to 8.0 is within the image, otherwise it is outside the image.

  - The v coordinate within the range 0.0 to 4.0 is within the image, otherwise it is outside the image.

- Integer texel coordinates:

  - The i coordinate within the range 0 to 7 addresses texels within the image, otherwise it is outside the image.

  - The j coordinate within the range 0 to 3 addresses texels within the image, otherwise it is outside the image.

- Also shown for linear filtering:

  - Given the unnormalized coordinates (u,v), the four texels selected are i~0~j~0~, i~1~j~0~, i~0~j~1~, and i~1~j~1~.

  - The fractions α and β.

  - Given the offset Δ~i~ and Δ~j~, the four texels selected by the offset are i~0~j\'~0~, i~1~j\'~0~, i~0~j\'~1~, and i~1~j\'~1~.

  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     For formats with reduced-resolution components, Δ~i~ and Δ~j~ are relative to the resolution of the highest-resolution component, and therefore may be divided by two relative to the unnormalized coordinate space of the lower-resolution components.
  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

![Sampling coordinates for nearest filtering on an eight by four grid of texel centers (i from 0 to 7, j from 0 to 3), with axes u, v, s and t. The sample point (u, v) lies inside the texel at i=6, j=1, which is the texel chosen. A line labeled (delta i, delta j) joins it to the offset texel at i=3, j=2.](https://docs.vulkan.org/spec/latest/_images/vulkantexture1-ll.svg) Figure 2. Texel Coordinate Systems, Nearest Filtering

The Texel Coordinate Systems - For the example shown of an 8×4 texel two dimensional image.

- Texel coordinates as above. Also shown for nearest filtering:

  - Given the unnormalized coordinates (u,v), the texel selected is ij.

  - Given the offset Δ~i~ and Δ~j~, the texel selected by the offset is ij\'.

For corner-sampled images, the texel samples are located at the grid intersections instead of the texel centers.

![Sampling coordinates for corner sampling on an eight by four grid where samples sit on the grid line intersections (u from 0.0 to 7.0, v from 0.0 to 3.0, s and t from 0.0 to 1.0). The sample point (u, v) lies in the cell between texels i=5, j=0 and i=6, j=1, with fractions alpha and beta. A dashed red box marks the four surrounding texels and a second box marks the same four texels moved by an offset (delta i, delta j) to i=1, j=1.](https://docs.vulkan.org/spec/latest/_images/vulkantexture0-corner-alternative-a-ll.svg) Figure 3. Texel Coordinate Systems, Corner Sampling

## Sampling Operations {#textures-input}

*Sampling instructions* are SPIR-V image instructions that read from an image with a sampler. *Sampling operations* are a set of steps that are performed on state, coordinates, and texel values while processing a sampling instruction, and which are common to some or all sampling instructions. They include the following steps, which are performed in the listed order:

- [Validation operations](#textures-input-validation)

  - [Instruction/Format/Sampler/Image validation](#textures-operation-validation)

  - [Coordinate validation](#textures-integer-coordinate-validation)

  - [Layout validation](#textures-layout-validation)

  - [Cube Map Edge Handling](#textures-cubemapedge)

- [Border Replacement](#textures-border-replacement)

- [Texel Reads](#textures-texel-reads)

- [Depth comparison](#textures-depth-compare-operation)

- [Component swizzle](#textures-component-swizzle)

- [Y′C~B~C~R~ degamma](#textures-YCbCr-degamma)

- [Chroma reconstruction](#textures-chroma-reconstruction)

- [Y′C~B~C~R~ conversion](#textures-sampler-YCbCr-conversion)

For sampling instructions involving multiple texels (for sampling or gathering), these steps are applied for each texel that is used in the instruction. Depending on the type of sampling instruction, other steps are conditionally performed between these steps or involving multiple coordinate or texel values.

If [Chroma Reconstruction](#textures-chroma-reconstruction) is implicit, [Texel Filtering](#textures-texel-filtering) instead takes place during chroma reconstruction, before [sampler Y′C~B~C~R~ conversion](#textures-sampler-YCbCr-conversion) occurs.

The operations described in [block matching](#textures-blockmatch) are performed before [Component Substitution](images.md#images-component-substitution) during [texel read](#textures-texel-reads).

The operations described in [weight image sampling](#textures-weightimage) are performed before [Component swizzle](#textures-component-swizzle).

### Texel Input Validation Operations {#textures-input-validation}

*Texel input validation operations* inspect instruction/image/sampler state or coordinates, and in certain circumstances cause the texel value to be replaced or become [poison](fundamentals.md#fundamentals-poison). There are a series of validations that the texel undergoes.

#### Instruction/Format/Sampler/Image View Validation {#textures-operation-validation}

There are a number of cases where a SPIR-V instruction **can** mismatch with the sampler, the image view, or both, and a number of further cases where the sampler **can** mismatch with the image view. In such cases the value of the texel returned is [poison](fundamentals.md#fundamentals-poison).

These cases include:

- The sampler `borderColor` is an integer type and the image view `format` is not one of the [VkFormat](formats.md#VkFormat) integer types or a stencil component of a depth/stencil format.

- The sampler `borderColor` is a float type and the image view `format` is not one of the [VkFormat](formats.md#VkFormat) float types or a depth component of a depth/stencil format.

- The sampler `borderColor` is one of the opaque black colors ([VK_BORDER_COLOR_FLOAT_OPAQUE_BLACK](samplers.md#VkBorderColor) or [VK_BORDER_COLOR_INT_OPAQUE_BLACK](samplers.md#VkBorderColor)) and the image view [VkComponentSwizzle](resources.md#VkComponentSwizzle) for any of the [VkComponentMapping](resources.md#VkComponentMapping) components is not the [identity swizzle](resources.md#resources-image-views-identity-mappings), and [VkPhysicalDeviceBorderColorSwizzleFeaturesEXT](features.md#VkPhysicalDeviceBorderColorSwizzleFeaturesEXT)::`borderColorSwizzleFromImage` feature is not enabled, and [VkSamplerBorderColorComponentMappingCreateInfoEXT](samplers.md#VkSamplerBorderColorComponentMappingCreateInfoEXT) is not specified.

- [VkSamplerBorderColorComponentMappingCreateInfoEXT](samplers.md#VkSamplerBorderColorComponentMappingCreateInfoEXT)::`components`, if specified, has a component swizzle that does not match the component swizzle of the image view, and either component swizzle is not a form of identity swizzle.

- [VkSamplerBorderColorComponentMappingCreateInfoEXT](samplers.md#VkSamplerBorderColorComponentMappingCreateInfoEXT)::`srgb`, if specified, does not match the sRGB encoding of the image view.

- The sampler `borderColor` is a custom color ([VK_BORDER_COLOR_FLOAT_CUSTOM_EXT](samplers.md#VkBorderColor) or [VK_BORDER_COLOR_INT_CUSTOM_EXT](samplers.md#VkBorderColor)) and the supplied [VkSamplerCustomBorderColorCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorCreateInfoEXT)::`customBorderColor` is outside the bounds of the values representable in the image view's `format`.

- The sampler `borderColor` is a custom color ([VK_BORDER_COLOR_FLOAT_CUSTOM_EXT](samplers.md#VkBorderColor) or [VK_BORDER_COLOR_INT_CUSTOM_EXT](samplers.md#VkBorderColor)) and the image view [VkComponentSwizzle](resources.md#VkComponentSwizzle) for any of the [VkComponentMapping](resources.md#VkComponentMapping) components is not the [identity swizzle](resources.md#resources-image-views-identity-mappings), and [VkPhysicalDeviceBorderColorSwizzleFeaturesEXT](features.md#VkPhysicalDeviceBorderColorSwizzleFeaturesEXT)::`borderColorSwizzleFromImage` feature is not enabled, and [VkSamplerBorderColorComponentMappingCreateInfoEXT](samplers.md#VkSamplerBorderColorComponentMappingCreateInfoEXT) is not specified.

- The [VkImageLayout](resources.md#VkImageLayout) of any subresource in the image view does not match the [VkDescriptorImageInfo](descriptorsets.md#VkDescriptorImageInfo)::`imageLayout` used to write the image descriptor.

- The SPIR-V Image Format is not [compatible](../appendices/spirvenv.md#spirvenv-image-formats) with the image view's or buffer view's `format`.

- The sampler `unnormalizedCoordinates` is [VK_TRUE](fundamentals.md#VK_TRUE) and any of the [limitations of unnormalized coordinates](samplers.md#samplers-unnormalizedCoordinates) are violated.

- The sampler was created with `flags` containing [VK_SAMPLER_CREATE_SUBSAMPLED_BIT_EXT](samplers.md#VkSamplerCreateFlagBits) and the image was not created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits).

- The sampler was not created with `flags` containing [VK_SAMPLER_CREATE_SUBSAMPLED_BIT_EXT](samplers.md#VkSamplerCreateFlagBits) and the image was created with `flags` containing [VK_IMAGE_CREATE_SUBSAMPLED_BIT_EXT](resources.md#VkImageCreateFlagBits).

- The sampler was created with `flags` containing [VK_SAMPLER_CREATE_SUBSAMPLED_BIT_EXT](samplers.md#VkSamplerCreateFlagBits) and is used with a function that is not `OpImageSampleImplicitLod` or `OpImageSampleExplicitLod`, or is used with operands `Offset` or `ConstOffsets`.

- The SPIR-V instruction is one of the `OpImage*Dref*` instructions and the sampler `compareEnable` is [VK_FALSE](fundamentals.md#VK_FALSE).

- The SPIR-V instruction is not one of the `OpImage*Dref*` instructions and the sampler `compareEnable` is [VK_TRUE](fundamentals.md#VK_TRUE).

- The SPIR-V instruction is one of the `OpImage*Dref*` instructions, the image view `format` is one of the depth/stencil formats, and the image view aspect is not [VK_IMAGE_ASPECT_DEPTH_BIT](resources.md#VkImageAspectFlagBits).

- The SPIR-V instruction's image variable's properties are not compatible with the image view:

  - If the image view's `viewType` is [VK_IMAGE_VIEW_TYPE_1D_ARRAY](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D_ARRAY](resources.md#VkImageViewType), and the image was not created with [VK_IMAGE_CREATE_ALIAS_SINGLE_LAYER_DESCRIPTOR_BIT_KHR](resources.md#VkImageCreateFlagBits), then the instruction **must** have `Arrayed` = 1.

  - If the image view's `viewType` is [VK_IMAGE_VIEW_TYPE_1D](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D](resources.md#VkImageViewType), and the image was not created with [VK_IMAGE_CREATE_ALIAS_SINGLE_LAYER_DESCRIPTOR_BIT_KHR](resources.md#VkImageCreateFlagBits), the instruction **must** have `Arrayed` = 0.

  - If the image view's `viewType` is [VK_IMAGE_VIEW_TYPE_1D_ARRAY](resources.md#VkImageViewType) or [VK_IMAGE_VIEW_TYPE_2D_ARRAY](resources.md#VkImageViewType) and `Arrayed` = 0, the image view **must** have been created with a single layer.

  - If the image view's `viewType` is [VK_IMAGE_VIEW_TYPE_CUBE_ARRAY](resources.md#VkImageViewType) then the instruction **must** have `Arrayed` = 1.

  - If the image view's `viewType` is [VK_IMAGE_VIEW_TYPE_CUBE](resources.md#VkImageViewType) then the instruction **must** have `Arrayed` = 0.

  - If the image was created with [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`samples` equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits), the instruction **must** have `MS` = 0.

  - If the image was created with [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`samples` not equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits), the instruction **must** have `MS` = 1.

  - If the `Sampled` `Type` of the `OpTypeImage` does not match the [SPIR-V Type](../appendices/spirvenv.md#spirv-type).

  - If the [signedness of any read or sample operation](../appendices/spirvenv.md#spirvenv-image-signedness) does not match the signedness of the image's format.

- If the image was created with [VkImageCreateInfo](resources.md#VkImageCreateInfo)::`flags` containing [VK_IMAGE_CREATE_CORNER_SAMPLED_BIT_NV](resources.md#VkImageCreateFlagBits), the sampler addressing modes **must** only use a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode).

- The SPIR-V instruction is `OpImageSampleFootprintNV` with `Dim` = 2D and `addressModeU` or `addressModeV` in the sampler is not [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode).

- The SPIR-V instruction is `OpImageSampleFootprintNV` with `Dim` = 3D and `addressModeU`, `addressModeV`, or `addressModeW` in the sampler is not [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode).

- The sampler was created with a specified [VkSamplerCustomBorderColorCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorCreateInfoEXT)::`format` which does not match the [VkFormat](formats.md#VkFormat) of the image view(s) it is sampling.

- The sampler is sampling an image view of [VK_FORMAT_B4G4R4A4_UNORM_PACK16](formats.md#VkFormat), [VK_FORMAT_B5G6R5_UNORM_PACK16](formats.md#VkFormat), or [VK_FORMAT_B5G5R5A1_UNORM_PACK16](formats.md#VkFormat) format without a specified [VkSamplerCustomBorderColorCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorCreateInfoEXT)::`format`.

If the underlying `VkImage` format has an X component in its format description, [poison](fundamentals.md#fundamentals-poison) values are read from those bits.

  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     If the `VkImage` format and `VkImageView` format are the same, these bits will be unused by format conversion and this will have no effect. However, if the `VkImageView` format is different, then the result may be [poison](fundamentals.md#fundamentals-poison). For example, when a [VK_FORMAT_R10X6_UNORM_PACK16](formats.md#VkFormat) `VkImage` is sampled via a [VK_FORMAT_R16_UNORM](formats.md#VkFormat) `VkImageView`, as the X component is always [poison](fundamentals.md#fundamentals-poison), the result of format conversion will be [poison](fundamentals.md#fundamentals-poison).
  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

  -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     When accessing storage images or texel buffers, there are many valid usage statements that prevent the `OpTypeImage` and [VkFormat](formats.md#VkFormat) from being different with respect to things such as numeric type, number of components, etc. Texel output validation covers cases such as using `R32ui` with [VK_FORMAT_R8_UINT](formats.md#VkFormat) that for historical reasons are not considered invalid usage, but still result in [poison](fundamentals.md#fundamentals-poison). Validation layers may provide a warning in these [poison](fundamentals.md#fundamentals-poison) cases.
  -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

+-----------------------------------+-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+
|                                   | Some implementations will return [poison](fundamentals.md#fundamentals-poison) in the case where a sampler uses a [VkSamplerAddressMode](samplers.md#VkSamplerAddressMode) of [VK_SAMPLER_ADDRESS_MODE_MIRRORED_REPEAT](samplers.md#VkSamplerAddressMode), the sampler is used with operands `Offset`, `ConstOffset`, or `ConstOffsets`, and the value of the offset is greater than or equal to the corresponding width, height, or depth of any accessed image level. |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
|                                   | This behavior was not tested prior to Vulkan conformance test suite version 1.3.8.0. Affected implementations will have a conformance test waiver for this issue.                                                                                                                                                                                                                                                                                                       |
+-----------------------------------+-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+

#### Layout Validation {#textures-layout-validation}

If all planes of a *disjoint* *multi-planar* image are not in the same [image layout](resources.md#resources-image-layouts), the image **must** not be sampled with [sampler Y′C~B~C~R~ conversion](samplers.md#samplers-YCbCr-conversion) enabled.

#### Coordinate Validation {#textures-integer-coordinate-validation}

Once the [normalized](#textures-normalized-operations) or [unnormalized coordinates](#textures-unnormalized-operations) have been converted to integer image coordinates, the integer coordinates are validated as image coordinates, as outlined in [Image Coordinate Validation](images.md#images-coordinate-validation), converted as follows:

- x = i

- y = j

- z = k

- layer = l

- sample = n

- level = d

#### Cube Map Edge Handling {#textures-cubemapedge}

When sampling a cube map, if the image coordinates are out of bounds of the [selected cube map face](#textures-cubemap-face-selection), the following steps are performed.

  -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     This does not occur when using [VK_FILTER_NEAREST](samplers.md#VkFilter) filtering within a mip level, since [VK_FILTER_NEAREST](samplers.md#VkFilter) is treated as using [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode).
  -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

- Cube Map Edge Texel

  - If the texel lies beyond the selected cube map face in either only x or only y, then the coordinates (x,y,layer) are transformed to select the adjacent texel from the appropriate neighboring face.

- Cube Map Corner Texel

  - If the texel lies beyond the selected cube map face in both x and y, then there is no unique neighboring face from which to read that texel. The texel **should** be replaced by the average of the three values of the adjacent texels in each incident face. However, implementations **may** replace the cube map corner texel by other methods. The methods are subject to the constraint that for linear filtering if the three available texels have the same value, the resulting filtered texel **must** have that value, and for cubic filtering if the twelve available samples have the same value, the resulting filtered texel **must** have that value.

### Border Replacement {#textures-border-replacement}

If the sampler includes a border, out of bounds texels are replaced with a value based on the image format and the `borderColor` of the sampler. The border color is:

  Sampler `borderColor`                                                  Corresponding Border Color
  ---------------------------------------------------------------------- ---------------------------------------------------------
  [VK_BORDER_COLOR_FLOAT_TRANSPARENT_BLACK](samplers.md#VkBorderColor)   \[B~r~, B~g~, B~b~, B~a~\] = \[0.0, 0.0, 0.0, 0.0\]
  [VK_BORDER_COLOR_FLOAT_OPAQUE_BLACK](samplers.md#VkBorderColor)        \[B~r~, B~g~, B~b~, B~a~\] = \[0.0, 0.0, 0.0, 1.0\]
  [VK_BORDER_COLOR_FLOAT_OPAQUE_WHITE](samplers.md#VkBorderColor)        \[B~r~, B~g~, B~b~, B~a~\] = \[1.0, 1.0, 1.0, 1.0\]
  [VK_BORDER_COLOR_INT_TRANSPARENT_BLACK](samplers.md#VkBorderColor)     \[B~r~, B~g~, B~b~, B~a~\] = \[0, 0, 0, 0\]
  [VK_BORDER_COLOR_INT_OPAQUE_BLACK](samplers.md#VkBorderColor)          \[B~r~, B~g~, B~b~, B~a~\] = \[0, 0, 0, 1\]
  [VK_BORDER_COLOR_INT_OPAQUE_WHITE](samplers.md#VkBorderColor)          \[B~r~, B~g~, B~b~, B~a~\] = \[1, 1, 1, 1\]
  [VK_BORDER_COLOR_FLOAT_CUSTOM_EXT](samplers.md#VkBorderColor)          \[B~r~, B~g~, B~b~, B~a~\] = \[U~r~, U~g~, U~b~, U~a~\]
  [VK_BORDER_COLOR_INT_CUSTOM_EXT](samplers.md#VkBorderColor)            \[B~r~, B~g~, B~b~, B~a~\] = \[U~r~, U~g~, U~b~, U~a~\]

  : Table 1. Border Color B, Custom Border Color [VkSamplerCustomBorderColorCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorCreateInfoEXT)::`customBorderColor` U

The custom border color (U) **may** be rounded by implementations prior to texel replacement, but the error introduced by such a rounding **must** not exceed one ULP of the image's `format`.

  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     The names `VK_BORDER_COLOR_*_TRANSPARENT_BLACK`, `VK_BORDER_COLOR_*_OPAQUE_BLACK`, and `VK_BORDER_COLOR_*_OPAQUE_WHITE` are meant to describe which components are zeros and ones in the vocabulary of compositing, and are not meant to imply that the numerical value of [VK_BORDER_COLOR_INT_OPAQUE_WHITE](samplers.md#VkBorderColor) is a saturating value for integers.
  -- ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

This is substituted for the texel value by replacing the number of components in the image format.

  Texel Aspect or Format          Component Assignment
  ------------------------------- -------------------------------------------------------------------
  Depth aspect                    D = B~r~
  Stencil aspect                  S = B~r~†
  One component color format      Color~r~ = B~r~
  Two component color format      \[Color~r~,Color~g~\] = \[B~r~,B~g~\]
  Three component color format    \[Color~r~,Color~g~,Color~b~\] = \[B~r~,B~g~,B~b~\]
  Four component color format     \[Color~r~,Color~g~,Color~b~,Color~a~\] = \[B~r~,B~g~,B~b~,B~a~\]
  Single component alpha format   \[Color~r~,Color~g~,Color~b~, Color~a~\] = \[0,0,0,B~a~\]

  : Table 2. Border Texel Components After Replacement

† S = B~g~ **may** be substituted as the replacement method by the implementation when [VkSamplerCreateInfo](samplers.md#VkSamplerCreateInfo)::`borderColor` is [VK_BORDER_COLOR_INT_CUSTOM_EXT](samplers.md#VkBorderColor) and [VkSamplerCustomBorderColorCreateInfoEXT](samplers.md#VkSamplerCustomBorderColorCreateInfoEXT)::`format` is [VK_FORMAT_UNDEFINED](formats.md#VkFormat). Implementations **should** use S = B~r~ as the replacement method.

If [`rgba4OpaqueBlackSwizzled`](limits.md#limits-rgba4OpaqueBlackSwizzled) is [VK_FALSE](fundamentals.md#VK_FALSE), the implementation **may** swap the blue and alpha channels when sampling non-custom border colors with the [VK_FORMAT_B4G4R4A4_UNORM_PACK16](formats.md#VkFormat) format, or the red and alpha channels with the [VK_FORMAT_R4G4B4A4_UNORM_PACK16](formats.md#VkFormat) format.

  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     As [VK_FORMAT_B4G4R4A4_UNORM_PACK16](formats.md#VkFormat) is required by Vulkan, support must be advertised for this format. Some Vulkan implementations on Apple hardware implement these formats through a hardware format with a different channel order, swizzled to match Vulkan's expectations. Unfortunately the swizzle cannot be readily applied to the fixed border colors - resulting in the apparent channel swap. For most standard border colors this does not result in a modification to the sampled output. However, `VK_BORDER_COLOR_*_OPAQUE_BLACK` will instead be sampled as transparent red or blue. If the [`customBorderColorWithoutFormat`](features.md#features-customBorderColorWithoutFormat) feature is supported and enabled, this functionality is expected to work without issue, but this feature may come with a performance cost.
  -- ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

When border color replacement occurs, [texel reads](#textures-texel-reads) are skipped, and the replaced color is used for ongoing operations instead.

### Texel Reads {#textures-texel-reads}

A texel is read from an image, performed as outlined in [Image Reads](images.md#images-reads), using the converted image coordinates.

The returned components of each texel are then processed by further input operations.

### Depth Compare Operation {#textures-depth-compare-operation}

If the image view has a depth/stencil format, the depth component is selected by the `aspectMask`, and the operation is an `OpImage*Dref*` instruction, a depth comparison is performed. The result is 1.0 if the comparison evaluates to true, and 0.0 otherwise. This value replaces the depth component D.

The compare operation is selected by the [VkCompareOp](samplers.md#VkCompareOp) value set by [VkSamplerCreateInfo](samplers.md#VkSamplerCreateInfo)::`compareOp`. The reference value from the SPIR-V operand D~ref~ and the texel depth value D~tex~ are used as the *reference* and *test* values, respectively, in that operation.

If the image being sampled has an unsigned normalized fixed-point format, then D~ref~ is clamped to \[0,1\] before the compare operation.

If the value of `magFilter` is [VK_FILTER_LINEAR](samplers.md#VkFilter), or the value of `minFilter` is [VK_FILTER_LINEAR](samplers.md#VkFilter), then D may be computed in an implementation-dependent manner which differs from the normal rules of linear filtering. The resulting value **must** be in the range \[0,1\] and should be proportional to, or a weighted average of, the number of comparison passes or failures.

### Component Swizzle {#textures-component-swizzle}

All texel input instructions apply a *swizzle* based on:

- the [VkComponentSwizzle](resources.md#VkComponentSwizzle) enums in the `components` member of the [VkImageViewCreateInfo](resources.md#VkImageViewCreateInfo) structure for the image being read if [sampler Y′C~B~C~R~ conversion](samplers.md#samplers-YCbCr-conversion) is not enabled, and

- the [VkComponentSwizzle](resources.md#VkComponentSwizzle) enums in the `components` member of the [VkSamplerYcbcrConversionCreateInfo](samplers.md#VkSamplerYcbcrConversionCreateInfo) structure for the [sampler Y′C~B~C~R~ conversion](samplers.md#samplers-YCbCr-conversion) if sampler Y′C~B~C~R~ conversion is enabled.

The swizzle **can** rearrange the components of the texel, or substitute zero or one for any components. It is defined as follows for each color component:

`\begin{aligned} Color'_{component} & = \begin{cases} Color_r & \text{for RED swizzle} \\ Color_g & \text{for GREEN swizzle} \\ Color_b & \text{for BLUE swizzle} \\ Color_a & \text{for ALPHA swizzle} \\ 0 & \text{for ZERO swizzle} \\ one & \text{for ONE swizzle} \\ identity & \text{for IDENTITY swizzle} \end{cases} \end{aligned}`

where:

`\begin{aligned} one & = \begin{cases} & 1.0\text{f} & \text{for floating-point components} \\ & 1 & \text{for integer components} \\ \end{cases} \\ identity & = \begin{cases} & Color_r & \text{for}\ component = r \\ & Color_g & \text{for}\ component = g \\ & Color_b & \text{for}\ component = b \\ & Color_a & \text{for}\ component = a \\ \end{cases} \end{aligned}`

If the border color is one of the `VK_BORDER_COLOR_*_OPAQUE_BLACK` enums and the [VkComponentSwizzle](resources.md#VkComponentSwizzle) is not the [identity swizzle](resources.md#resources-image-views-identity-mappings) for all components, the value of the texel after swizzle is [poison](fundamentals.md#fundamentals-poison).

If the image view has a depth/stencil format and the [VkComponentSwizzle](resources.md#VkComponentSwizzle) is [VK_COMPONENT_SWIZZLE_ONE](resources.md#VkComponentSwizzle), and `VkPhysicalDeviceMaintenance5Properties`::`depthStencilSwizzleOneSupport` is not [VK_TRUE](fundamentals.md#VK_TRUE), the value of the texel after swizzle is [poison](fundamentals.md#fundamentals-poison).

### Sparse Residency {#textures-sparse-residency}

`OpImageSparse*` instructions return a structure which includes a *residency code* indicating whether any texels accessed by the instruction are sparse unbound texels. This code **can** be interpreted by the `OpImageSparseTexelsResident` instruction which converts the residency code to a boolean value.

### Y′C~B~C~R~ Degamma {#textures-YCbCr-degamma}

If [VkSamplerYcbcrConversionYcbcrDegammaCreateInfoQCOM](samplers.md#VkSamplerYcbcrConversionYcbcrDegammaCreateInfoQCOM)::`enableYDegamma` is equal to [VK_TRUE](fundamentals.md#VK_TRUE), then sRGB to linear conversion is applied to the G component of the sampled values as described in the "sRGB EOTF" section of the [Khronos Data Format Specification](introduction.md#data-format).

If [VkSamplerYcbcrConversionYcbcrDegammaCreateInfoQCOM](samplers.md#VkSamplerYcbcrConversionYcbcrDegammaCreateInfoQCOM)::`enableCbCrDegamma` is equal to [VK_TRUE](fundamentals.md#VK_TRUE), then sRGB to linear conversion is applied to the R and B components of the sampled values as described in the "sRGB EOTF" section of the [Khronos Data Format Specification](introduction.md#data-format).

### Chroma Reconstruction {#textures-chroma-reconstruction}

In some color models, the color representation is defined in terms of monochromatic light intensity (often called "luma") and color differences relative to this intensity, often called "chroma". It is common for color models other than RGB to represent the chroma components at lower spatial resolution than the luma component. This approach is used to take advantage of the eye's lower spatial sensitivity to color compared with its sensitivity to brightness. Less commonly, the same approach is used with additive color, since the green component dominates the eye's sensitivity to light intensity and the spatial sensitivity to color introduced by red and blue is lower.

Lower-resolution components are "downsampled" by resizing them to a lower spatial resolution than the component representing luminance. This process is also commonly known as "chroma subsampling". There is one luminance sample in each texture texel, but each chrominance sample may be shared among several texels in one or both texture dimensions.

- "`_444`" formats do not spatially downsample chroma values compared with luma: there are unique chroma samples for each texel.

- "`_422`" formats have downsampling in the x dimension (corresponding to *u* or *s* coordinates): they are sampled at half the resolution of luma in that dimension.

- "`_420`" formats have downsampling in the x dimension (corresponding to *u* or *s* coordinates) and the y dimension (corresponding to *v* or *t* coordinates): they are sampled at half the resolution of luma in both dimensions.

The process of reconstructing a full color value for texture access involves accessing both chroma and luma values at the same location. To generate the color accurately, the values of the lower-resolution components at the location of the luma samples are reconstructed from the lower-resolution sample locations, an operation known here as "chroma reconstruction" irrespective of the actual color model.

The location of the chroma samples relative to the luma coordinates is determined by the `xChromaOffset` and `yChromaOffset` members of the [VkSamplerYcbcrConversionCreateInfo](samplers.md#VkSamplerYcbcrConversionCreateInfo) structure used to create the sampler Y′C~B~C~R~ conversion.

The following diagrams show the relationship between unnormalized (*u*,*v*) coordinates and (*i*,*j*) integer texel positions in the luma component (shown in black, with circles showing integer sample positions) and the texel coordinates of reduced-resolution chroma components, shown as crosses in red.

  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     If the chroma values are reconstructed at the locations of the luma samples by means of interpolation, chroma samples from outside the image bounds are needed; these are determined according to [Wrapping Operation](#textures-wrapping-operation). These diagrams represent this by showing the bounds of the "chroma texel" extending beyond the image bounds, and including additional chroma sample positions where required for interpolation. The limits of a sample for `NEAREST` sampling are shown as a grid.
  -- --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

![Chroma sample positions for 4:2:2 downsampling with xChromaOffset COSITED_EVEN. Luma texel positions are black dots on an eight by four grid (i from 0 to 7, j from 0 to 3) with axes for unnormalized coordinates u from 0.0 to 8.0 and v from 0.0 to 4.0 and normalized coordinates s and t from 0.0 to 1.0. Chroma samples are red and labeled with their chroma texel coordinates, 0,0 to 3,3. There are four chroma columns and four rows: each chroma sample is at the same position as a luma sample in every second column (i=0, 2, 4, 6), so chroma has half the horizontal and the full vertical resolution.](https://docs.vulkan.org/spec/latest/_images/chromasamples_422_cosited.svg) Figure 4. 422 downsampling, xChromaOffset=COSITED_EVEN ![Chroma sample positions for 4:2:2 downsampling with xChromaOffset MIDPOINT. Luma texel positions are black dots on an eight by four grid (i from 0 to 7, j from 0 to 3) with axes for unnormalized coordinates u from 0.0 to 8.0 and v from 0.0 to 4.0 and normalized coordinates s and t from 0.0 to 1.0. Chroma samples are red and labeled with their chroma texel coordinates, 0,0 to 3,3. There are four chroma columns and four rows: each chroma sample is halfway between two horizontally adjacent luma samples (between i=0 and 1, 2 and 3, 4 and 5, 6 and 7), in line with every luma row.](https://docs.vulkan.org/spec/latest/_images/chromasamples_422_midpoint.svg) Figure 5. 422 downsampling, xChromaOffset=MIDPOINT ![Chroma sample positions for 4:2:0 downsampling with xChromaOffset COSITED_EVEN and yChromaOffset COSITED_EVEN. Luma texel positions are black dots on an eight by four grid (i from 0 to 7, j from 0 to 3) with axes for unnormalized coordinates u from 0.0 to 8.0 and v from 0.0 to 4.0 and normalized coordinates s and t from 0.0 to 1.0. Chroma samples are red and labeled with their chroma texel coordinates, 0,0 to 3,1. There are four chroma columns and two rows: each chroma sample coincides with a luma sample in every second column (i=0, 2, 4, 6) and every second row (j=0 and 2), so chroma has half the resolution in both directions.](https://docs.vulkan.org/spec/latest/_images/chromasamples_420_xcosited_ycosited.svg) Figure 6. 420 downsampling, xChromaOffset=COSITED_EVEN, yChromaOffset=COSITED_EVEN ![Chroma sample positions for 4:2:0 downsampling with xChromaOffset MIDPOINT and yChromaOffset COSITED_EVEN. Luma texel positions are black dots on an eight by four grid (i from 0 to 7, j from 0 to 3) with axes for unnormalized coordinates u from 0.0 to 8.0 and v from 0.0 to 4.0 and normalized coordinates s and t from 0.0 to 1.0. Chroma samples are red and labeled with their chroma texel coordinates, 0,0 to 3,1. There are four chroma columns and two rows: chroma samples are halfway between horizontally adjacent luma samples and in line with every second luma row (j=0 and 2).](https://docs.vulkan.org/spec/latest/_images/chromasamples_420_xmidpoint_ycosited.svg) Figure 7. 420 downsampling, xChromaOffset=MIDPOINT, yChromaOffset=COSITED_EVEN ![Chroma sample positions for 4:2:0 downsampling with xChromaOffset COSITED_EVEN and yChromaOffset MIDPOINT. Luma texel positions are black dots on an eight by four grid (i from 0 to 7, j from 0 to 3) with axes for unnormalized coordinates u from 0.0 to 8.0 and v from 0.0 to 4.0 and normalized coordinates s and t from 0.0 to 1.0. Chroma samples are red and labeled with their chroma texel coordinates, 0,0 to 3,1. There are four chroma columns and two rows: chroma samples are in line with every second luma column (i=0, 2, 4, 6) and halfway between vertically adjacent luma rows (between j=0 and 1, and between j=2 and 3).](https://docs.vulkan.org/spec/latest/_images/chromasamples_420_xcosited_ymidpoint.svg) Figure 8. 420 downsampling, xChromaOffset=COSITED_EVEN, yChromaOffset=MIDPOINT ![Chroma sample positions for 4:2:0 downsampling with xChromaOffset MIDPOINT and yChromaOffset MIDPOINT. Luma texel positions are black dots on an eight by four grid (i from 0 to 7, j from 0 to 3) with axes for unnormalized coordinates u from 0.0 to 8.0 and v from 0.0 to 4.0 and normalized coordinates s and t from 0.0 to 1.0. Chroma samples are red and labeled with their chroma texel coordinates, 0,0 to 3,1. There are four chroma columns and two rows: each chroma sample is at the center of a block of four luma samples, halfway between two columns and halfway between two rows.](https://docs.vulkan.org/spec/latest/_images/chromasamples_420_xmidpoint_ymidpoint.svg) Figure 9. 420 downsampling, xChromaOffset=MIDPOINT, yChromaOffset=MIDPOINT

Reconstruction is implemented in one of two ways:

If the format of the image that is to be sampled sets [VK_FORMAT_FEATURE_SAMPLED_IMAGE_YCBCR_CONVERSION_CHROMA_RECONSTRUCTION_EXPLICIT_BIT](formats.md#VkFormatFeatureFlagBits), or the [VkSamplerYcbcrConversionCreateInfo](samplers.md#VkSamplerYcbcrConversionCreateInfo)'s `forceExplicitReconstruction` is [VK_TRUE](fundamentals.md#VK_TRUE), reconstruction is performed as an explicit step independent of filtering, described in the [Explicit Reconstruction](#textures-explicit-reconstruction) section.

If the format of the image that is to be sampled does not set [VK_FORMAT_FEATURE_SAMPLED_IMAGE_YCBCR_CONVERSION_CHROMA_RECONSTRUCTION_EXPLICIT_BIT](formats.md#VkFormatFeatureFlagBits) and if the [VkSamplerYcbcrConversionCreateInfo](samplers.md#VkSamplerYcbcrConversionCreateInfo)'s `forceExplicitReconstruction` is [VK_FALSE](fundamentals.md#VK_FALSE), reconstruction is performed as an implicit part of filtering prior to color model conversion, with no separate post-conversion texel filtering step, as described in the [Implicit Reconstruction](#textures-implicit-reconstruction) section.

#### Explicit Reconstruction {#textures-explicit-reconstruction}

- If the `chromaFilter` member of the [VkSamplerYcbcrConversionCreateInfo](samplers.md#VkSamplerYcbcrConversionCreateInfo) structure is [VK_FILTER_NEAREST](samplers.md#VkFilter):

  - If the format's R and B components are reduced in resolution in just width by a factor of two relative to the G component (i.e. this is a "`_422`" format), the `\tau_{ijk}[level`

    `\begin{aligned} \tau_R'(i, j) & = \tau_R(\left\lfloor{i\times 0.5}\right\rfloor, j)[level] \\ \tau_B'(i, j) & = \tau_B(\left\lfloor{i\times 0.5}\right\rfloor, j)[level] \end{aligned}`

  - If the format's R and B components are reduced in resolution in width and height by a factor of two relative to the G component (i.e. this is a "`_420`" format), the `\tau_{ijk}[level`

    `\begin{aligned} \tau_R'(i, j) & = \tau_R(\left\lfloor{i\times 0.5}\right\rfloor, \left\lfloor{j\times 0.5}\right\rfloor)[level] \\ \tau_B'(i, j) & = \tau_B(\left\lfloor{i\times 0.5}\right\rfloor, \left\lfloor{j\times 0.5}\right\rfloor)[level] \end{aligned}`

      -- ------------------------------------------------------------------------------------------------------------------------------------------------
         `xChromaOffset` and `yChromaOffset` have no effect if `chromaFilter` is [VK_FILTER_NEAREST](samplers.md#VkFilter) for explicit reconstruction.
      -- ------------------------------------------------------------------------------------------------------------------------------------------------

- If the `chromaFilter` member of the [VkSamplerYcbcrConversionCreateInfo](samplers.md#VkSamplerYcbcrConversionCreateInfo) structure is [VK_FILTER_LINEAR](samplers.md#VkFilter):

  - If the format's R and B components are reduced in resolution in just width by a factor of two relative to the G component (i.e. this is a "`_422`" format):

    - If `xChromaOffset` is [VK_CHROMA_LOCATION_COSITED_EVEN](samplers.md#VkChromaLocationKHR):

      `\tau_{RB}'(i,j) = \begin{cases} \tau_{RB}(\left\lfloor{i\times 0.5}\right\rfloor,j)[level], & 0.5 \times i = \left\lfloor{0.5 \times i}\right\rfloor\\ 0.5\times\tau_{RB}(\left\lfloor{i\times 0.5}\right\rfloor,j)[level] + \\ 0.5\times\tau_{RB}(\left\lfloor{i\times 0.5}\right\rfloor + 1,j)[level], & 0.5 \times i \neq \left\lfloor{0.5 \times i}\right\rfloor \end{cases}`

    - If `xChromaOffset` is [VK_CHROMA_LOCATION_MIDPOINT](samplers.md#VkChromaLocationKHR):

      `\tau_{RB}'(i,j) = \begin{cases} 0.25 \times \tau_{RB}(\left\lfloor{i\times 0.5}\right\rfloor - 1,j)[level] + \\ 0.75 \times \tau_{RB}(\left\lfloor{i\times 0.5}\right\rfloor,j)[level], & 0.5 \times i = \left\lfloor{0.5 \times i}\right\rfloor\\ 0.75 \times \tau_{RB}(\left\lfloor{i\times 0.5}\right\rfloor,j)[level] + \\ 0.25 \times \tau_{RB}(\left\lfloor{i\times 0.5}\right\rfloor + 1,j)[level], & 0.5 \times i \neq \left\lfloor{0.5 \times i}\right\rfloor \end{cases}`

  - If the format's R and B components are reduced in resolution in width and height by a factor of two relative to the G component (i.e. this is a "`_420`" format), a similar relationship applies. Due to the number of options, these formulae are expressed more concisely as follows:

    `\begin{aligned} i_{RB} & = \begin{cases} 0.5 \times (i) & \textrm{xChromaOffset = COSITED}\_\textrm{EVEN} \\ 0.5 \times (i - 0.5) & \textrm{xChromaOffset = MIDPOINT} \end{cases}\\ j_{RB} & = \begin{cases} 0.5 \times (j) & \textrm{yChromaOffset = COSITED}\_\textrm{EVEN} \\ 0.5 \times (j - 0.5) & \textrm{yChromaOffset = MIDPOINT} \end{cases}\\ \\ i_{floor} & = \left\lfloor i_{RB} \right\rfloor \\ j_{floor} & = \left\lfloor j_{RB} \right\rfloor \\ \\ i_{frac} & = i_{RB} - i_{floor} \\ j_{frac} & = j_{RB} - j_{floor} \end{aligned}` `\begin{aligned} \tau_{RB}'(i,j) = & \tau_{RB}( i_{floor}, j_{floor})[level] & \times & ( 1 - i_{frac} ) & & \times & ( 1 - j_{frac} ) & + \\ & \tau_{RB}( 1 + i_{floor}, j_{floor})[level] & \times & ( i_{frac} ) & & \times & ( 1 - j_{frac} ) & + \\ & \tau_{RB}( i_{floor}, 1 + j_{floor})[level] & \times & ( 1 - i_{frac} ) & & \times & ( j_{frac} ) & + \\ & \tau_{RB}( 1 + i_{floor}, 1 + j_{floor})[level] & \times & ( i_{frac} ) & & \times & ( j_{frac} ) & \end{aligned}`

  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     In the case where the texture itself is bilinearly interpolated as described in [Texel Filtering](#textures-texel-filtering), thus requiring four full-color samples for the filtering operation, and where the reconstruction of these samples uses bilinear interpolation in the chroma components due to `chromaFilter`=[VK_FILTER_LINEAR](samplers.md#VkFilter), up to nine chroma samples may be required, depending on the sample location.
  -- ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

#### Implicit Reconstruction {#textures-implicit-reconstruction}

Implicit reconstruction takes place by the samples being interpolated, as required by the filter settings of the sampler, except that `chromaFilter` takes precedence for the chroma samples.

If `chromaFilter` is [VK_FILTER_NEAREST](samplers.md#VkFilter), an implementation **may** behave as if `xChromaOffset` and `yChromaOffset` were both [VK_CHROMA_LOCATION_MIDPOINT](samplers.md#VkChromaLocationKHR), irrespective of the values set.

  -- ----------------------------------------------------------------------------------------------------------------------------------------------
     This will not have any visible effect if the locations of the luma samples coincide with the location of the samples used for rasterization.
  -- ----------------------------------------------------------------------------------------------------------------------------------------------

The sample coordinates are adjusted by the downsample factor of the component (such that, for example, the sample coordinates are divided by two if the component has a downsample factor of two relative to the luma component):

`\begin{aligned} u_{RB}' (422/420) &= \begin{cases} 0.5\times (u + 0.5), & \textrm{xChromaOffset = COSITED}\_\textrm{EVEN} \\ 0.5\times u, & \textrm{xChromaOffset = MIDPOINT} \end{cases} \\ v_{RB}' (420) &= \begin{cases} 0.5\times (v + 0.5), & \textrm{yChromaOffset = COSITED}\_\textrm{EVEN} \\ 0.5\times v, & \textrm{yChromaOffset = MIDPOINT} \end{cases} \end{aligned}`

### Sampler Y′C~B~C~R~ Conversion {#textures-sampler-YCbCr-conversion}

Sampler Y′C~B~C~R~ conversion performs the following operations on sampled data, in order:

1.  [Sampler Y′CBCR Component Swizzle](#textures-sampler-YCbCr-component-swizzle)

2.  [Sampler Y′CBCR Range Expansion](#textures-sampler-YCbCr-conversion-rangeexpand)

3.  [Sampler Y′CBCR Model Conversion](#textures-sampler-YCbCr-conversion-modelconversion)

An implementation **may** combine the range expansion and model conversion into a single mathematical operation.

These operations are applied to color component values after [sampling operations](#textures-input) which are not specific to sampler Y′C~B~C~R~ conversion have completed.

#### Sampler Y′C~B~C~R~ Component Swizzle {#textures-sampler-YCbCr-component-swizzle}

Rather than the [component swizzle performed as part of sampling](#textures-component-swizzle), which is banned for Y′C~B~C~R~ image views used with sampler Y′C~B~C~R~ conversion, the component swizzle specified by [VkSamplerYcbcrConversionCreateInfo](samplers.md#VkSamplerYcbcrConversionCreateInfo)::`components` is applied to the sampled data instead. This is applied in the same way as the component swizzle usually performed during sampling.

#### Sampler Y′C~B~C~R~ Range Expansion {#textures-sampler-YCbCr-conversion-rangeexpand}

Sampler Y′C~B~C~R~ range expansion is not applied if `ycbcrModel` is [VK_SAMPLER_YCBCR_MODEL_CONVERSION_RGB_IDENTITY](samplers.md#VkSamplerYcbcrModelConversionKHR).

For other values of `ycbcrModel`, range expansion applies independently to each component of the sampled data. For the purposes of range expansion and Y′C~B~C~R~ model conversion, the R and B components contain color difference (chroma) values and the G component contains luma. The A component is not modified by sampler Y′C~B~C~R~ range expansion.

The range expansion to be applied is defined by the `ycbcrRange` member of the [VkSamplerYcbcrConversionCreateInfo](samplers.md#VkSamplerYcbcrConversionCreateInfo) structure:

- If `ycbcrRange` is [VK_SAMPLER_YCBCR_RANGE_ITU_FULL](samplers.md#VkSamplerYcbcrRangeKHR), the following transformations are applied:

  `\begin{aligned} Y' &= C'_{rgba}[G] \\ C_B &= C'_{rgba}[B] - {{2^{(n-1)}}\over{(2^n) - 1}} \\ C_R &= C'_{rgba}[R] - {{2^{(n-1)}}\over{(2^n) - 1}} \end{aligned}`

  +-----------------------------------+--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+
  |                                   | These formulae correspond to the "full range" encoding in the "Quantization schemes" chapter of the [Khronos Data Format Specification](introduction.md#data-format).          |
  |                                   |                                                                                                                                                                                |
  |                                   | Should any future amendments be made to the ITU specifications from which these equations are derived, the formulae used by Vulkan **may** also be updated to maintain parity. |
  +-----------------------------------+--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+

- If `ycbcrRange` is [VK_SAMPLER_YCBCR_RANGE_ITU_NARROW](samplers.md#VkSamplerYcbcrRangeKHR), the following transformations are applied:

  `\begin{aligned} Y' &= {{C'_{rgba}[G] \times (2^n-1) - 16\times 2^{n-8}}\over{219\times 2^{n-8}}} \\ C_B &= {{C'_{rgba}[B] \times \left(2^n-1\right) - 128\times 2^{n-8}}\over{224\times 2^{n-8}}} \\ C_R &= {{C'_{rgba}[R] \times \left(2^n-1\right) - 128\times 2^{n-8}}\over{224\times 2^{n-8}}} \end{aligned}`

    -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------
       These formulae correspond to the "narrow range" encoding in the "Quantization schemes" chapter of the [Khronos Data Format Specification](introduction.md#data-format).
    -- -------------------------------------------------------------------------------------------------------------------------------------------------------------------------

- *n* is the bit-depth of the components in the format.

The precision of the operations performed during range expansion **must** be at least that of the source format.

An implementation **may** clamp the results of these range expansion operations such that Y′ falls in the range \[0,1\], and/or such that C~B~ and C~R~ fall in the range \[-0.5,0.5\].

#### Sampler Y′C~B~C~R~ Model Conversion {#textures-sampler-YCbCr-conversion-modelconversion}

The range-expanded values are converted between color models, according to the color model conversion specified in the `ycbcrModel` member:

[VK_SAMPLER_YCBCR_MODEL_CONVERSION_RGB_IDENTITY](samplers.md#VkSamplerYcbcrModelConversionKHR)

: The color components are not modified by the color model conversion since they are assumed already to represent the desired color model in which the shader is operating; Y′C~B~C~R~ range expansion is also ignored.

[VK_SAMPLER_YCBCR_MODEL_CONVERSION_YCBCR_IDENTITY](samplers.md#VkSamplerYcbcrModelConversionKHR)

: The color components are not modified by the color model conversion and are assumed to be treated as though in Y′C~B~C~R~ form both in memory and in the shader; Y′C~B~C~R~ range expansion is applied to the components as for other Y′C~B~C~R~ models, with the vector (C~R~,Y′,C~B~,A) provided to the shader.

[VK_SAMPLER_YCBCR_MODEL_CONVERSION_YCBCR_709](samplers.md#VkSamplerYcbcrModelConversionKHR)

: The color components are transformed from a Y′C~B~C~R~ representation to an R′G′B′ representation as described in the "BT.709 Y′C~B~C~R~ conversion" section of the [Khronos Data Format Specification](introduction.md#data-format).

[VK_SAMPLER_YCBCR_MODEL_CONVERSION_YCBCR_601](samplers.md#VkSamplerYcbcrModelConversionKHR)

: The color components are transformed from a Y′C~B~C~R~ representation to an R′G′B′ representation as described in the "BT.601 Y′C~B~C~R~ conversion" section of the [Khronos Data Format Specification](introduction.md#data-format).

[VK_SAMPLER_YCBCR_MODEL_CONVERSION_YCBCR_2020](samplers.md#VkSamplerYcbcrModelConversionKHR)

: The color components are transformed from a Y′C~B~C~R~ representation to an R′G′B′ representation as described in the "BT.2020 Y′C~B~C~R~ conversion" section of the [Khronos Data Format Specification](introduction.md#data-format).

In this operation, each output component is dependent on each input component.

An implementation **may** clamp the R′G′B′ results of these conversions to the range \[0,1\].

The precision of the operations performed during model conversion **must** be at least that of the source format.

The alpha component is not modified by these model conversions.

+-----------------------------------+----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+
|                                   | Sampling operations in a non-linear color space can introduce color and intensity shifts at sharp transition boundaries. To avoid this issue, the technically precise color correction sequence described in the "Introduction to Color Conversions" chapter of the [Khronos Data Format Specification](introduction.md#data-format) may be performed as follows:                                              |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   | - Calculate the [unnormalized texel coordinates](#textures-normalized-to-unnormalized) corresponding to the desired sample position.                                                                                                                                                                                                                                                                           |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   | - For a `minFilter` or `magFilter` of [VK_FILTER_NEAREST](samplers.md#VkFilter):                                                                                                                                                                                                                                                                                                                               |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   |   1.  Calculate (*i*,*j*) for the sample location as described under the "nearest filtering" formulae in [(u,v,w,a) to (i,j,k,l,n) Transformation and Array Layer Selection](#textures-unnormalized-to-integer)                                                                                                                                                                                                |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   |   2.  Calculate the normalized texel coordinates corresponding to these integer coordinates.                                                                                                                                                                                                                                                                                                                   |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   |   3.  Sample using [sampler Y′C~B~C~R~ conversion](samplers.md#samplers-YCbCr-conversion) at this location.                                                                                                                                                                                                                                                                                                    |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   | - For a `minFilter` or `magFilter` of [VK_FILTER_LINEAR](samplers.md#VkFilter):                                                                                                                                                                                                                                                                                                                                |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   |   1.  Calculate (*i~\[0,1\]~*,*j~\[0,1\]~*) for the sample location as described under the "linear filtering" formulae in [(u,v,w,a) to (i,j,k,l,n) Transformation and Array Layer Selection](#textures-unnormalized-to-integer)                                                                                                                                                                               |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   |   2.  Calculate the normalized texel coordinates corresponding to these integer coordinates.                                                                                                                                                                                                                                                                                                                   |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   |   3.  Sample using [sampler Y′C~B~C~R~ conversion](samplers.md#samplers-YCbCr-conversion) at each of these locations.                                                                                                                                                                                                                                                                                          |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   |   4.  Convert the non-linear A′R′G′B′ outputs of the Y′C~B~C~R~ conversions to linear ARGB values as described in the "Transfer Functions" chapter of the [Khronos Data Format Specification](introduction.md#data-format).                                                                                                                                                                                    |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   |   5.  Interpolate the linear ARGB values using the α and β values described in the "linear filtering" section of [(u,v,w,a) to (i,j,k,l,n) Transformation and Array Layer Selection](#textures-unnormalized-to-integer) and the equations in [Texel Filtering](#textures-texel-filtering).                                                                                                                     |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   | The additional calculations and, especially, additional number of sampling operations in the [VK_FILTER_LINEAR](samplers.md#VkFilter) case can be expected to have a performance impact compared with using the outputs directly. Since the variations from "correct" results are subtle for most content, the application author should determine whether a more costly implementation is strictly necessary. |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                |
|                                   | If `chromaFilter`, and `minFilter` or `magFilter` are both [VK_FILTER_NEAREST](samplers.md#VkFilter), these operations are redundant and sampling using [sampler Y′C~B~C~R~ conversion](samplers.md#samplers-YCbCr-conversion) at the desired sample coordinates will produce the "correct" results without further processing.                                                                                |
+-----------------------------------+----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+

## Normalized Texel Coordinate Operations {#textures-normalized-operations}

If the image sampler instruction provides normalized texel coordinates, some of the following operations are performed.

### Projection Operation {#textures-projection}

For `Proj` image operations, the normalized texel coordinates (s,t,r,q,a) and (if present) the D~ref~ coordinate are transformed as follows:

`\begin{aligned} s & = \frac{s}{q}, & \text{for 1D, 2D, or 3D image} \\ \\ t & = \frac{t}{q}, & \text{for 2D or 3D image} \\ \\ r & = \frac{r}{q}, & \text{for 3D image} \\ \\ D_{\textit{ref}} & = \frac{D_{\textit{ref}}}{q}, & \text{if provided} \end{aligned}`

### Derivative Image Operations {#textures-derivative-image-operations}

Derivatives are used for LOD selection. These derivatives are either implicit (in an `ImplicitLod` image instruction in a mesh, task, compute, or fragment shader) or explicit (provided explicitly by shader to the image instruction in any shader).

For implicit derivatives image instructions, the derivatives of texel coordinates are calculated in the same manner as [derivative operations](shaders.md#shaders-derivative-operations). That is:

`\begin{aligned} \partial{s}/\partial{x} & = dPdx(s), & \partial{s}/\partial{y} & = dPdy(s), & \text{for 1D, 2D, Cube, or 3D image} \\ \partial{t}/\partial{x} & = dPdx(t), & \partial{t}/\partial{y} & = dPdy(t), & \text{for 2D, Cube, or 3D image} \\ \partial{r}/\partial{x} & = dPdx(r), & \partial{r}/\partial{y} & = dPdy(r), & \text{for Cube or 3D image} \end{aligned}`

Partial derivatives not defined above for certain image dimensionalities are set to zero.

For explicit LOD image instructions, if the **optional** SPIR-V operand `Grad` is provided, then the operand values are used for the derivatives. The number of components present in each derivative for a given image dimensionality matches the number of partial derivatives computed above.

If the **optional** SPIR-V operand `Lod` is provided, then derivatives are set to zero, the cube map derivative transformation is skipped, and the scale factor operation is skipped. Instead, the floating-point scalar coordinate is directly assigned to λ~base~ as described in [LOD Operation](#textures-level-of-detail-operation).

If the image or sampler object used by an implicit derivative image instruction is not uniform across the quad and [`quadDivergentImplicitLod`](devsandqueues.md#limits-quadDivergentImplicitLod) is not supported, then the derivative and LOD values are [poison](fundamentals.md#fundamentals-poison). Implicit derivatives are well-defined when the image and sampler and control flow are uniform across the quad, even if they diverge between different quads.

If [`quadDivergentImplicitLod`](devsandqueues.md#limits-quadDivergentImplicitLod) is supported, then derivatives and implicit LOD values are well-defined even if the image or sampler object are not uniform within a quad. The derivatives are computed as specified above, and the implicit LOD calculation proceeds for each shader invocation using its respective image and sampler object.

### Cube Map Face Selection and Transformations {#textures-cubemap-face-selection}

For cube map image instructions, the (s,t,r) coordinates are treated as a direction vector (r~x~,r~y~,r~z~). The direction vector is used to select a cube map face. The direction vector is transformed to a per-face texel coordinate system (s~face~,t~face~). The direction vector is also used to transform the derivatives to per-face derivatives.

### Cube Map Face Selection {#_cube_map_face_selection}

The direction vector selects one of the cube map's faces based on the largest magnitude coordinate direction (the major axis direction). Since two or more coordinates **can** have identical magnitude, the implementation **must** have rules to disambiguate this situation.

The rules **should** have as the first rule that r~z~ wins over r~y~ and r~x~, and the second rule that r~y~ wins over r~x~. An implementation **may** choose other rules, but the rules **must** be deterministic and depend only on (r~x~,r~y~,r~z~).

The layer number (corresponding to a cube map face), the coordinate selections for s~c~, t~c~, r~c~, and the selection of derivatives, are determined by the major axis direction as specified in the following two tables.

  Major Axis Direction   Layer Number   Cube Map Face   s~c~    t~c~    r~c~
  ---------------------- -------------- --------------- ------- ------- ------
  +r~x~                  0              Positive X      -r~z~   -r~y~   r~x~
  -r~x~                  1              Negative X      +r~z~   -r~y~   r~x~
  +r~y~                  2              Positive Y      +r~x~   +r~z~   r~y~
  -r~y~                  3              Negative Y      +r~x~   -r~z~   r~y~
  +r~z~                  4              Positive Z      +r~x~   -r~y~   r~z~
  -r~z~                  5              Negative Z      -r~x~   -r~y~   r~z~

  : Table 3. Cube Map Face and Coordinate Selection

  Major Axis Direction   ∂s~c~ / ∂x    ∂s~c~ / ∂y    ∂t~c~ / ∂x    ∂t~c~ / ∂y    ∂r~c~ / ∂x    ∂r~c~ / ∂y
  ---------------------- ------------- ------------- ------------- ------------- ------------- -------------
  +r~x~                  -∂r~z~ / ∂x   -∂r~z~ / ∂y   -∂r~y~ / ∂x   -∂r~y~ / ∂y   +∂r~x~ / ∂x   +∂r~x~ / ∂y
  -r~x~                  +∂r~z~ / ∂x   +∂r~z~ / ∂y   -∂r~y~ / ∂x   -∂r~y~ / ∂y   -∂r~x~ / ∂x   -∂r~x~ / ∂y
  +r~y~                  +∂r~x~ / ∂x   +∂r~x~ / ∂y   +∂r~z~ / ∂x   +∂r~z~ / ∂y   +∂r~y~ / ∂x   +∂r~y~ / ∂y
  -r~y~                  +∂r~x~ / ∂x   +∂r~x~ / ∂y   -∂r~z~ / ∂x   -∂r~z~ / ∂y   -∂r~y~ / ∂x   -∂r~y~ / ∂y
  +r~z~                  +∂r~x~ / ∂x   +∂r~x~ / ∂y   -∂r~y~ / ∂x   -∂r~y~ / ∂y   +∂r~z~ / ∂x   +∂r~z~ / ∂y
  -r~z~                  -∂r~x~ / ∂x   -∂r~x~ / ∂y   -∂r~y~ / ∂x   -∂r~y~ / ∂y   -∂r~z~ / ∂x   -∂r~z~ / ∂y

  : Table 4. Cube Map Derivative Selection

### Cube Map Coordinate Transformation {#textures-cube-map-coordinate-transform}

`\begin{aligned} s_{\textit{face}} & = \frac{1}{2} \times \frac{s_c}{|r_c|} + \frac{1}{2} \\ t_{\textit{face}} & = \frac{1}{2} \times \frac{t_c}{|r_c|} + \frac{1}{2} \\ \end{aligned}`

### Cube Map Derivative Transformation {#_cube_map_derivative_transformation}

The partial derivatives of the [Cube Map Coordinate Transformations](#textures-cube-map-coordinate-transform) can be computed as:

`\begin{aligned} \frac{\partial{s_{\textit{face}}}}{\partial{x}} &= \frac{\partial}{\partial{x}} \left ( \frac{1}{2} \times \frac{s_{c}}{|r_{c}|} + \frac{1}{2}\right ) \\ &= \frac{1}{2} \times \frac{\partial}{\partial{x}} \left ( \frac{s_{c}}{|r_{c}|} \right ) \\ &= \frac{1}{2} \times \left ( \frac{ |r_{c}| \times \partial{s_c}/\partial{x} -s_c \times {\partial{r_{c}}}/{\partial{x}}} {\left ( r_{c} \right )^2} \right ) \end{aligned}`

The other derivatives are simplified similarly, resulting in

`\begin{aligned} \frac{\partial{s_{\textit{face}}}}{\partial{y}} &= \frac{1}{2} \times \left ( \frac{ |r_{c}| \times \partial{s_c}/\partial{y} -s_c \times {\partial{r_{c}}}/{\partial{y}}} {\left ( r_{c} \right )^2} \right )\\ \frac{\partial{t_{\textit{face}}}}{\partial{x}} &= \frac{1}{2} \times \left ( \frac{ |r_{c}| \times \partial{t_c}/\partial{x} -t_c \times {\partial{r_{c}}}/{\partial{x}}} {\left ( r_{c} \right )^2} \right ) \\ \frac{\partial{t_{\textit{face}}}}{\partial{y}} &= \frac{1}{2} \times \left ( \frac{ |r_{c}| \times \partial{t_c}/\partial{y} -t_c \times {\partial{r_{c}}}/{\partial{y}}} {\left ( r_{c} \right )^2} \right ) \end{aligned}`

### Scale Factor Operation, LOD Operation and Image Level(s) Selection {#textures-lod-and-scale-factor}

LOD selection **can** be either explicit (provided explicitly by the image instruction) or implicit (determined from a scale factor calculated from the derivatives). The LOD **must** be computed with `mipmapPrecisionBits` of accuracy.

#### Scale Factor Operation {#textures-scale-factor}

The magnitude of the derivatives are calculated by:

: m~ux~ = \|∂s/∂x\| × w~base~

: m~vx~ = \|∂t/∂x\| × h~base~

: m~wx~ = \|∂r/∂x\| × d~base~

: m~uy~ = \|∂s/∂y\| × w~base~

: m~vy~ = \|∂t/∂y\| × h~base~

: m~wy~ = \|∂r/∂y\| × d~base~

where:

: ∂t/∂x = ∂t/∂y = 0 (for 1D images)

: ∂r/∂x = ∂r/∂y = 0 (for 1D, 2D, or Cube images)

and:

: w~base~ = image.w

: h~base~ = image.h

: d~base~ = image.d

(for the `baseMipLevel`, from the image descriptor).

For corner-sampled images, the w~base~, h~base~, and d~base~ are instead:

: w~base~ = image.w - 1

: h~base~ = image.h - 1

: d~base~ = image.d - 1

A point sampled in screen space has an elliptical footprint in texture space. The minimum and maximum scale factors (ρ~min~, ρ~max~) **should** be the minor and major axes of this ellipse.

The *scale factors* ρ~x~ and ρ~y~, calculated from the magnitude of the derivatives in x and y, are used to compute the minimum and maximum scale factors.

ρ~x~ and ρ~y~ **may** be approximated with functions f~x~ and f~y~, subject to the following constraints:

`\begin{aligned} & f_x \text{\ is\ continuous\ and\ monotonically\ increasing\ in\ each\ of\ } m_{ux}, m_{vx}, \text{\ and\ } m_{wx} \\ & f_y \text{\ is\ continuous\ and\ monotonically\ increasing\ in\ each\ of\ } m_{uy}, m_{vy}, \text{\ and\ } m_{wy} \end{aligned}` `\begin{aligned} \max(|m_{ux}|, |m_{vx}|, |m_{wx}|) \leq f_{x} \leq \sqrt{2} (|m_{ux}| + |m_{vx}| + |m_{wx}|) \\ \max(|m_{uy}|, |m_{vy}|, |m_{wy}|) \leq f_{y} \leq \sqrt{2} (|m_{uy}| + |m_{vy}| + |m_{wy}|) \end{aligned}`

The minimum and maximum scale factors (ρ~min~,ρ~max~) are determined by:

: ρ~max~ = max(ρ~x~, ρ~y~)

: ρ~min~ = min(ρ~x~, ρ~y~)

The ratio of anisotropy is determined by:

: η = min(ρ~max~/ρ~min~, max~Aniso~)

where:

: sampler.max~Aniso~ = `maxAnisotropy` (from sampler descriptor)

: limits.max~Aniso~ = `maxSamplerAnisotropy` (from physical device limits)

: max~Aniso~ = min(sampler.max~Aniso~, limits.max~Aniso~)

If ρ~max~ = ρ~min~ = 0, then all the partial derivatives are zero, the fragment's footprint in texel space is a point, and η **should** be treated as 1. If ρ~max~ ≠ 0 and ρ~min~ = 0 then all partial derivatives along one axis are zero, the fragment's footprint in texel space is a line segment, and η **should** be treated as max~Aniso~. However, anytime the footprint is small in texel space the implementation **may** use a smaller value of η, even when ρ~min~ is zero or close to zero. If either [VkPhysicalDeviceFeatures](features.md#VkPhysicalDeviceFeatures)::`samplerAnisotropy` or [VkSamplerCreateInfo](samplers.md#VkSamplerCreateInfo)::`anisotropyEnable` are [VK_FALSE](fundamentals.md#VK_FALSE), max~Aniso~ is set to 1.

If η = 1, sampling is isotropic. If η \> 1, sampling is anisotropic.

The sampling rate (N) is derived as:

: N = ⌈η⌉

An implementation **may** round N up to the nearest supported sampling rate. An implementation **may** use the value of N as an approximation of η.

#### LOD Operation {#textures-level-of-detail-operation}

The LOD parameter λ is computed as follows:

`\begin{aligned} \lambda_{base}(x,y) & = \begin{cases} shaderOp.Lod & \text{(from optional SPIR-V operand)} \\ \log_2 \left ( \frac{\rho_{max}}{\eta} \right ) & \text{otherwise} \end{cases} \\ \lambda'(x,y) & = \lambda_{base} + \mathbin{clamp}(sampler.bias + shaderOp.bias,-maxSamplerLodBias,maxSamplerLodBias) \\ \lambda & = \begin{cases} lod_{max}, & \lambda' > lod_{max} \\ \lambda', & lod_{min} \leq \lambda' \leq lod_{max} \\ lod_{min}, & \lambda' < lod_{min} \\ \textit{undefined}, & lod_{min} > lod_{max} \end{cases} \end{aligned}`

where:

`\begin{aligned} sampler.bias & = mipLodBias & \text{(from sampler descriptor)} \\ shaderOp.bias & = \begin{cases} Bias & \text{(from optional SPIR-V operand)} \\ 0 & \text{otherwise} \end{cases} \\ sampler.lod_{min} & = minLod & \text{(from sampler descriptor)} \\ shaderOp.lod_{min} & = \begin{cases} MinLod & \text{(from optional SPIR-V operand)} \\ 0 & \text{otherwise} \end{cases} \\ \\ lod_{min} & = \max(sampler.lod_{min}, shaderOp.lod_{min}) \\ lod_{max} & = maxLod & \text{(from sampler descriptor)} \end{aligned}`

and maxSamplerLodBias is the value of the [VkPhysicalDeviceLimits](limits.md#VkPhysicalDeviceLimits) feature [`maxSamplerLodBias`](limits.md#limits-maxSamplerLodBias).

#### Image Level(s) Selection {#textures-image-level-selection}

The image level(s) d, d~hi~, and d~lo~ which texels are read from are determined by an image-level parameter d~l~, which is computed based on the LOD parameter, as follows:

`\begin{aligned} d_{l} = \begin{cases} nearest(d'), & \text{mipmapMode is VK\_SAMPLER\_MIPMAP\_MODE\_NEAREST} \\ d', & \text{otherwise} \end{cases} \end{aligned}`

where:

`\begin{aligned} d' = max(level_{base} + \text{clamp}(\lambda, 0, q), minLod_{imageView}) \end{aligned}` `\begin{aligned} nearest(d') & = \begin{cases} \left \lceil d' + 0.5\right \rceil - 1, & \text{preferred} \\ \left \lfloor d' + 0.5\right \rfloor, & \text{alternative} \end{cases} \end{aligned}`

and:

`\begin{aligned} minLod_{imageView} & = \begin{cases} minLodFloat_{imageView}, & \text{preferred} \\ minLodInteger_{imageView}, & \text{alternative} \end{cases} \\ level_{base} & = baseMipLevel \\ q & = levelCount - 1 \end{aligned}`

`baseMipLevel` and `levelCount` are taken from the `subresourceRange` of the image view.

minLod~imageView~ **must** be less than or equal to level~base~\
q\.

If the sampler's `mipmapMode` is [VK_SAMPLER_MIPMAP_MODE_NEAREST](samplers.md#VkSamplerMipmapMode), then the level selected is d = d~l~.

If the sampler's `mipmapMode` is [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode), two neighboring levels are selected:

`\begin{aligned} d_{hi} & = \left\lfloor d_{l} \right\rfloor \\ d_{lo} & = min( d_{hi} + 1, level_{base} + q ) \\ \delta & = d_{l} - d_{hi} \end{aligned}`

δ is the fractional value, quantized to the number of [mipmap precision bits](limits.md#limits-mipmapPrecisionBits), used for [linear filtering](#textures-texel-filtering) between levels.

### (s,t,r,q,a) to (u,v,w,a) Transformation {#textures-normalized-to-unnormalized}

The normalized texel coordinates are scaled by the image level dimensions and the array layer is selected.

This transformation is performed once for each level used in [filtering](#textures-texel-filtering) (either d, or d~hi~ and d~lo~).

`\begin{aligned} u(x,y) & = s(x,y) \times width_{scale} + \Delta_i\\ v(x,y) & = \begin{cases} 0 & \text{for 1D images} \\ t(x,y) \times height_{scale} + \Delta_j & \text{otherwise} \end{cases} \\ w(x,y) & = \begin{cases} 0 & \text{for 2D or Cube images} \\ r(x,y) \times depth_{scale} + \Delta_k & \text{otherwise} \end{cases} \\ \\ a(x,y) & = \begin{cases} a(x,y) & \text{for array images} \\ 0 & \text{otherwise} \end{cases} \end{aligned}`

where:

: width~scale~ = width~level~

: height~scale~ = height~level~

: depth~scale~ = depth~level~

for conventional images, and:

: width~scale~ = width~level~ - 1

: height~scale~ = height~level~ - 1

: depth~scale~ = depth~level~ - 1

for corner-sampled images.

and where (Δ~i~, Δ~j~, Δ~k~) are taken from the image instruction if it includes a `ConstOffset` or `Offset` operand, otherwise they are taken to be zero.

Operations then proceed to Unnormalized Texel Coordinate Operations.

## Unnormalized Texel Coordinate Operations {#textures-unnormalized-operations}

### (u,v,w,a) to (i,j,k,l,n) Transformation and Array Layer Selection {#textures-unnormalized-to-integer}

The unnormalized texel coordinates are transformed to integer texel coordinates relative to the selected mipmap level.

The layer index l is computed as:

: l = clamp(RNE(a), 0, `layerCount` - 1) + `baseArrayLayer`

where `layerCount` is the number of layers in the image subresource range of the image view, `baseArrayLayer` is the first layer from the subresource range, and where:

`\begin{aligned} \mathbin{RNE}(a) & = \begin{cases} \mathbin{roundTiesToEven}(a) & \text{preferred, from IEEE Std 754-2008 Floating-Point Arithmetic} \\ \left \lfloor a + 0.5 \right \rfloor & \text{alternative} \end{cases} \end{aligned}`

The sample index n is assigned the value 0.

Nearest filtering ([VK_FILTER_NEAREST](samplers.md#VkFilter)) computes the integer texel coordinates that the unnormalized coordinates lie within:

`\begin{aligned} i &= \left\lfloor u + shift \right\rfloor \\ j &= \left\lfloor v + shift \right\rfloor \\ k &= \left\lfloor w + shift \right\rfloor \end{aligned}`

where:

: shift = 0.0

for conventional images, and:

: shift = 0.5

for corner-sampled images.

Linear filtering ([VK_FILTER_LINEAR](samplers.md#VkFilter)) computes a set of neighboring coordinates which bound the unnormalized coordinates. The integer texel coordinates are combinations of i~0~ or i~1~, j~0~ or j~1~, k~0~ or k~1~, as well as weights α, β, and γ.

`\begin{aligned} i_0 &= \left\lfloor u - shift \right\rfloor \\ i_1 &= i_0 + 1 \\ j_0 &= \left\lfloor v - shift \right\rfloor \\ j_1 &= j_0 + 1 \\ k_0 &= \left\lfloor w - shift \right\rfloor \\ k_1 &= k_0 + 1 \end{aligned}` `\begin{aligned} \alpha &= \mathbin{frac}\left(u - shift\right) \\[1em] \beta &= \mathbin{frac}\left(v - shift\right) \\[1em] \gamma &= \mathbin{frac}\left(w - shift\right) \end{aligned}`

where:

: shift = 0.5

for conventional images, and:

: shift = 0.0

for corner-sampled images, and where:

`\mathbin{frac}(x) = x - \left\lfloor x \right\rfloor`

where the number of fraction bits retained is specified by `VkPhysicalDeviceLimits`::`subTexelPrecisionBits`.

Cubic filtering ([VK_FILTER_CUBIC_EXT](samplers.md#VkFilter)) computes a set of neighboring coordinates which bound the unnormalized coordinates. The integer texel coordinates are combinations of i~0~, i~1~, i~2~ or i~3~, j~0~, j~1~, j~2~ or j~3~, k~0~, k~1~, k~2~ or k~3~, as well as weights α, β, and γ.

`\begin{aligned} i_{0} & = {\left \lfloor {u - \frac{3}{2}} \right \rfloor} & i_{1} & = i_{0} + 1 & i_{2} & = i_{1} + 1 & i_{3} & = i_{2} + 1 \\[1em] j_{0} & = {\left \lfloor {v - \frac{3}{2}} \right \rfloor} & j_{1} & = j_{0} + 1 & j_{2} & = j_{1} + 1 & j_{3} & = j_{2} + 1 \\[1em] k_{0} & = {\left \lfloor {w - \frac{3}{2}} \right \rfloor} & k_{1} & = k_{0} + 1 & k_{2} & = k_{1} + 1 & k_{3} & = k_{2} + 1 \end{aligned}` `\begin{aligned} \alpha &= \mathbin{frac}\left(u - \frac{1}{2}\right) \\[1em] \beta &= \mathbin{frac}\left(v - \frac{1}{2}\right) \\[1em] \gamma &= \mathbin{frac}\left(w - \frac{1}{2}\right) \end{aligned}`

where:

`\mathbin{frac}(x) = x - \left\lfloor x \right\rfloor`

where the number of fraction bits retained is specified by `VkPhysicalDeviceLimits`::`subTexelPrecisionBits`.

## Integer Texel Coordinate Operations {#textures-integer-coordinate-operations}

Integer texel coordinate operations **may** supply a LOD which texels are to be read from or written to using the optional SPIR-V operand `Lod`. If the `Lod` is provided then it **must** be an integer.

The image level selected is:

`\begin{aligned} d & = level_{base} + \begin{cases} Lod & \text{(from optional SPIR-V operand)} \\ 0 & \text{otherwise} \end{cases} \\ \end{aligned}`

If d does not lie in the range \[`baseMipLevel`, `baseMipLevel` + `levelCount`) or d is less than minLodInteger~imageView~, then any values fetched are zero if the [`robustImageAccess2`](features.md#features-robustImageAccess2) feature is enabled, otherwise are [poison](fundamentals.md#fundamentals-poison), and any writes (if supported) are discarded.

## Image Sample Operations {#textures-sample-operations}

### Wrapping Operation {#textures-wrapping-operation}

If the used sampler was created without [VK_SAMPLER_CREATE_NON_SEAMLESS_CUBE_MAP_BIT_EXT](samplers.md#VkSamplerCreateFlagBits), `Cube` images ignore the wrap modes specified in the sampler. Instead, if [VK_FILTER_NEAREST](samplers.md#VkFilter) is used within a mip level then [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) is used, and if [VK_FILTER_LINEAR](samplers.md#VkFilter) is used within a mip level then sampling at the edges is performed as described earlier in the [Cube map edge handling](#textures-cubemapedge) section.

The first integer texel coordinate i is transformed based on the `addressModeU` parameter of the sampler.

`\begin{aligned} i &= \begin{cases} i \bmod size & \text{for repeat} \\ (size - 1) - \mathbin{mirror} ((i \bmod (2 \times size)) - size) & \text{for mirrored repeat} \\ \mathbin{clamp}(i,0,size-1) & \text{for clamp to edge} \\ \mathbin{clamp}(i,-1,size) & \text{for clamp to border} \\ \mathbin{clamp}(\mathbin{mirror}(i),0,size-1) & \text{for mirror clamp to edge} \end{cases} \end{aligned}`

where:

`\begin{aligned} & \mathbin{mirror}(n) = \begin{cases} n & \text{for}\ n \geq 0 \\ -(1+n) & \text{otherwise} \end{cases} \end{aligned}`

j (for 2D and Cube image) and k (for 3D image) are similarly transformed based on the `addressModeV` and `addressModeW` parameters of the sampler, respectively.

### Texel Gathering {#textures-gather}

SPIR-V instructions with `Gather` in the name return a vector derived from 4 texels in the base level of the image view.

The rules for the [VK_FILTER_LINEAR](samplers.md#VkFilter) minification filter are applied to identify the four selected texels for `OpImage*Gather` , and `OpImageGatherQCOM` with modes `GatherH2QCOM` and `GatherV2QCOM` .

If an `OpImage*Gather` operation does not use the `ConstOffsets` image operand then the four texels form the 2 × 2 rectangle used for texture filtering:

`\begin{aligned} \tau[R] &= \tau_{i0j1}[level_{base}][comp] \\ \tau[G] &= \tau_{i1j1}[level_{base}][comp] \\ \tau[B] &= \tau_{i1j0}[level_{base}][comp] \\ \tau[A] &= \tau_{i0j0}[level_{base}][comp] \end{aligned}`

If an `OpImage*Gather` operation uses the `ConstOffsets` image operand then the offsets allow a custom filter to be defined:

`\begin{aligned} \tau[R] &= \tau_{i0j0 + \Delta_0}[level_{base}][comp] \\ \tau[G] &= \tau_{i0j0 + \Delta_1}[level_{base}][comp] \\ \tau[B] &= \tau_{i0j0 + \Delta_2}[level_{base}][comp] \\ \tau[A] &= \tau_{i0j0 + \Delta_3}[level_{base}][comp] \end{aligned}`

If an `OpImageGatherQCOM` operation has a `Mode` equal to `GatherH2QCOM` or `GatherV2QCOM`, then it uses a predefined set of `ConstOffsets`.

The offsets used for `GatherH2QCOM` are:

`\begin{aligned} \Delta_0 &= (-1, 1) \\ \Delta_1 &= (2, 1) \\ \Delta_2 &= (2, 0) \\ \Delta_3 &= (-1, 0) \end{aligned}`

The offsets used for `GatherV2QCOM` are:

`\begin{aligned} \Delta_0 &= (0, 2) \\ \Delta_1 &= (1, 2) \\ \Delta_2 &= (1, -1) \\ \Delta_3 &= (0, -1) \end{aligned}`

The rules for the [VK_FILTER_NEAREST](samplers.md#VkFilter) minification filter are applied to identify the origin texel \\tau\_{{ij}} for `OpImageGatherQCOM` with modes equal to `Gather4x1QCOM` and `GatherDQCOM`. The filter used for these modes is defined as:

`\begin{aligned} \tau[R] &= \tau_{ij + \Delta_0}[level_{base}][comp] \\ \tau[G] &= \tau_{ij + \Delta_1}[level_{base}][comp] \\ \tau[B] &= \tau_{ij + \Delta_2}[level_{base}][comp] \\ \tau[A] &= \tau_{ij + \Delta_3}[level_{base}][comp] \end{aligned}`

The offsets used for `Gather4x1QCOM` are:

`\begin{aligned} \Delta_0 &= (0, 0) \\ \Delta_1 &= (1, 0) \\ \Delta_2 &= (2, 0) \\ \Delta_3 &= (3, 0) \end{aligned}`

The offsets used for `GatherDQCOM` are:

`\begin{aligned} \Delta_0 &= (0, 1) \\ \Delta_1 &= (1, 0) \\ \Delta_2 &= (0, -1) \\ \Delta_3 &= (-1, 0) \end{aligned}`

where:

`\begin{aligned} \tau[level_{base}][comp] &= \begin{cases} \tau[level_{base}][R], & \text{for}\ comp = 0 \\ \tau[level_{base}][G], & \text{for}\ comp = 1 \\ \tau[level_{base}][B], & \text{for}\ comp = 2 \\ \tau[level_{base}][A], & \text{for}\ comp = 3 \end{cases}\\ comp & \,\text{from SPIR-V operand Component} \end{aligned}`

Each texel is then converted to an RGBA value according to [component substitution](images.md#images-component-substitution) and then [swizzled](#textures-component-swizzle).

`OpImage*Gather` and `OpImageGatherQCOM` **must** not be used on a sampled image with [sampler Y′C~B~C~R~ conversion](samplers.md#samplers-YCbCr-conversion) enabled.

If level~base~ \< minLodInteger~imageView~, then any values fetched are zero if the [`robustImageAccess2`](features.md#features-robustImageAccess2) feature is enabled. Otherwise values are [poison](fundamentals.md#fundamentals-poison).

### Texel Filtering {#textures-texel-filtering}

Texel filtering is first performed for each level (either d or d~hi~ and d~lo~).

If λ is less than or equal to zero, the texture is said to be *magnified*, and the filter mode within a mip level is selected by the `magFilter` in the sampler. If λ is greater than zero, the texture is said to be *minified*, and the filter mode within a mip level is selected by the `minFilter` in the sampler.

#### Texel Nearest Filtering {#textures-texel-nearest-filtering}

Within a mip level, [VK_FILTER_NEAREST](samplers.md#VkFilter) filtering selects a single value using the (i, j, k) texel coordinates, with all texels taken from layer l.

`\begin{aligned} \tau[level] &= \begin{cases} \tau_{ijk}[level], & \text{for 3D image} \\ \tau_{ij}[level], & \text{for 2D or Cube image} \\ \tau_{i}[level], & \text{for 1D image} \end{cases} \end{aligned}`

#### Texel Linear Filtering {#textures-texel-linear-filtering}

Within a mip level, [VK_FILTER_LINEAR](samplers.md#VkFilter) filtering combines 8 (for 3D), 4 (for 2D or Cube), or 2 (for 1D) texel values, together with their linear weights. The linear weights are derived from the fractions computed earlier:

`\begin{aligned} w_{i_0} &= (1-\alpha) \\ w_{i_1} &= (\alpha) \\ w_{j_0} &= (1-\beta) \\ w_{j_1} &= (\beta) \\ w_{k_0} &= (1-\gamma) \\ w_{k_1} &= (\gamma) \end{aligned}`

The values of multiple texels, together with their weights, are combined to produce a filtered value.

The [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` **can** control the process by which multiple texels, together with their weights, are combined to produce a filtered texture value.

When the `reductionMode` is set (explicitly or implicitly) to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), a weighted average is computed:

`\begin{aligned} \tau_{3D} &= \sum_{k=k_0}^{k_1}\sum_{j=j_0}^{j_1}\sum_{i=i_0}^{i_1}(w_{i})(w_{j})(w_{k})\tau_{ijk} \\ \tau_{2D} &= \sum_{j=j_0}^{j_1}\sum_{i=i_0}^{i_1}(w_{i})(w_{j})\tau_{ij} \\ \tau_{1D} &= \sum_{i=i_0}^{i_1}(w_{i})\tau_{i} \end{aligned}`

However, if the reduction mode is [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT), the process operates on the above set of multiple texels, together with their weights, computing a component-wise minimum or maximum, respectively, of the components of the set of texels with non-zero weights.

#### Texel Cubic Filtering {#textures-texel-cubic-filtering}

Within a mip level, [VK_FILTER_CUBIC_EXT](samplers.md#VkFilter) filtering computes a weighted average of 64 (for 3D), 16 (for 2D), or 4 (for 1D) texel values, together with their Catmull-Rom, Zero Tangent Cardinal, B-Spline, or Mitchell-Netravali weights as specified by [VkSamplerCubicWeightsCreateInfoQCOM](samplers.md#VkSamplerCubicWeightsCreateInfoQCOM).

Catmull-Rom weights specified by [VK_CUBIC_FILTER_WEIGHTS_CATMULL_ROM_QCOM](samplers.md#VkCubicFilterWeightsQCOM) are derived from the fractions computed earlier.

`\begin{aligned} \begin{bmatrix} w_{i_0}\phantom{,} w_{i_1}\phantom{,} w_{i_2}\phantom{,} w_{i_3} \end{bmatrix} = \frac{1}{2} \begin{bmatrix} 1 & \alpha & \alpha^2 & \alpha^3 \end{bmatrix} \begin{bmatrix} \phantom{-}0 & \phantom{-}2 & \phantom{-}0 & \phantom{-}0 \\ -1 & \phantom{-}0 & \phantom{-}1 & \phantom{-}0 \\ \phantom{-}2 & -5 & \phantom{-}4 & -1 \\ -1 & \phantom{-}3 & -3 & \phantom{-}1 \end{bmatrix} \\ \begin{bmatrix} w_{j_0}\phantom{,} w_{j_1}\phantom{,} w_{j_2}\phantom{,} w_{j_3} \end{bmatrix} = \frac{1}{2} \begin{bmatrix} 1 & \beta & \beta^2 & \beta^3 \end{bmatrix} \begin{bmatrix} \phantom{-}0 & \phantom{-}2 & \phantom{-}0 & \phantom{-}0 \\ -1 & \phantom{-}0 & \phantom{-}1 & \phantom{-}0 \\ \phantom{-}2 & -5 & \phantom{-}4 & -1 \\ -1 & \phantom{-}3 & -3 & \phantom{-}1 \end{bmatrix} \\ \begin{bmatrix} w_{k_0}\phantom{,} w_{k_1}\phantom{,} w_{k_2}\phantom{,} w_{k_3} \end{bmatrix} = \frac{1}{2} \begin{bmatrix} 1 & \gamma & \gamma^2 & \gamma^3 \end{bmatrix} \begin{bmatrix} \phantom{-}0 & \phantom{-}2 & \phantom{-}0 & \phantom{-}0 \\ -1 & \phantom{-}0 & \phantom{-}1 & \phantom{-}0 \\ \phantom{-}2 & -5 & \phantom{-}4 & -1 \\ -1 & \phantom{-}3 & -3 & \phantom{-}1 \end{bmatrix} \end{aligned}`

Zero Tangent Cardinal weights specified by [VK_CUBIC_FILTER_WEIGHTS_ZERO_TANGENT_CARDINAL_QCOM](samplers.md#VkCubicFilterWeightsQCOM) are derived from the fractions computed earlier.

`\begin{aligned} \begin{bmatrix} w_{i_0}\phantom{,} w_{i_1}\phantom{,} w_{i_2}\phantom{,} w_{i_3} \end{bmatrix} = \frac{1}{2} \begin{bmatrix} 1 & \alpha & \alpha^2 & \alpha^3 \end{bmatrix} \begin{bmatrix} \phantom{-}0 & \phantom{-}2 & \phantom{-}0 & \phantom{-}0 \\ -2 & \phantom{-}0 & \phantom{-}2 & \phantom{-}0 \\ \phantom{-}4 & -4 & \phantom{-}2 & -2 \\ -2 & \phantom{-}2 & -2 & \phantom{-}1 \end{bmatrix} \\ \begin{bmatrix} w_{j_0}\phantom{,} w_{j_1}\phantom{,} w_{j_2}\phantom{,} w_{j_3} \end{bmatrix} = \frac{1}{2} \begin{bmatrix} 1 & \beta & \beta^2 & \beta^3 \end{bmatrix} \begin{bmatrix} \phantom{-}0 & \phantom{-}2 & \phantom{-}0 & \phantom{-}0 \\ -2 & \phantom{-}0 & \phantom{-}2 & \phantom{-}0 \\ \phantom{-}4 & -4 & \phantom{-}2 & -2 \\ -2 & \phantom{-}2 & -2 & \phantom{-}1 \end{bmatrix} \\ \begin{bmatrix} w_{k_0}\phantom{,} w_{k_1}\phantom{,} w_{k_2}\phantom{,} w_{k_3} \end{bmatrix} = \frac{1}{2} \begin{bmatrix} 1 & \gamma & \gamma^2 & \gamma^3 \end{bmatrix} \begin{bmatrix} \phantom{-}0 & \phantom{-}2 & \phantom{-}0 & \phantom{-}0 \\ -2 & \phantom{-}0 & \phantom{-}2 & \phantom{-}0 \\ \phantom{-}4 & -4 & \phantom{-}2 & -2 \\ -2 & \phantom{-}2 & -2 & \phantom{-}1 \end{bmatrix} \end{aligned}`

B-Spline weights specified by [VK_CUBIC_FILTER_WEIGHTS_B_SPLINE_QCOM](samplers.md#VkCubicFilterWeightsQCOM) are derived from the fractions computed earlier.

`\begin{aligned} \begin{bmatrix} w_{i_0}\phantom{,} w_{i_1}\phantom{,} w_{i_2}\phantom{,} w_{i_3} \end{bmatrix} = \frac{1}{6} \begin{bmatrix} 1 & \alpha & \alpha^2 & \alpha^3 \end{bmatrix} \begin{bmatrix} \phantom{-}1 & \phantom{-}4 & \phantom{-}1 & \phantom{-}0 \\ -3 & \phantom{-}0 & \phantom{-}3 & \phantom{-}0 \\ \phantom{-}3 & -6 & \phantom{-}3 & \phantom{-}0 \\ -1 & \phantom{-}3 & -3 & \phantom{-}1 \end{bmatrix} \\ \begin{bmatrix} w_{j_0}\phantom{,} w_{j_1}\phantom{,} w_{j_2}\phantom{,} w_{j_3} \end{bmatrix} = \frac{1}{6} \begin{bmatrix} 1 & \beta & \beta^2 & \beta^3 \end{bmatrix} \begin{bmatrix} \phantom{-}1 & \phantom{-}4 & \phantom{-}1 & \phantom{-}0 \\ -3 & \phantom{-}0 & \phantom{-}3 & \phantom{-}0 \\ \phantom{-}3 & -6 & \phantom{-}3 & \phantom{-}0 \\ -1 & \phantom{-}3 & -3 & \phantom{-}1 \end{bmatrix} \\ \begin{bmatrix} w_{k_0}\phantom{,} w_{k_1}\phantom{,} w_{k_2}\phantom{,} w_{k_3} \end{bmatrix} = \frac{1}{6} \begin{bmatrix} 1 & \gamma & \gamma^2 & \gamma^3 \end{bmatrix} \begin{bmatrix} \phantom{-}1 & \phantom{-}4 & \phantom{-}1 & \phantom{-}0 \\ -3 & \phantom{-}0 & \phantom{-}3 & \phantom{-}0 \\ \phantom{-}3 & -6 & \phantom{-}3 & \phantom{-}0 \\ -1 & \phantom{-}3 & -3 & \phantom{-}1 \end{bmatrix} \end{aligned}`

Mitchell-Netravali weights specified by [VK_CUBIC_FILTER_WEIGHTS_MITCHELL_NETRAVALI_QCOM](samplers.md#VkCubicFilterWeightsQCOM) are derived from the fractions computed earlier.

`\begin{aligned} \begin{bmatrix} w_{i_0}\phantom{,} w_{i_1}\phantom{,} w_{i_2}\phantom{,} w_{i_3} \end{bmatrix} = \frac{1}{18} \begin{bmatrix} 1 & \alpha & \alpha^2 & \alpha^3 \end{bmatrix} \begin{bmatrix} \phantom{-}1 & \phantom{-}16 & \phantom{-}1 & \phantom{-}0 \\ -9 & \phantom{-}0 & \phantom{-}9 & \phantom{-}0 \\ \phantom{-}15 & -36 & \phantom{-}27 & -6 \\ -7 & \phantom{-}21 & -21 & \phantom{-}7 \end{bmatrix} \\ \begin{bmatrix} w_{j_0}\phantom{,} w_{j_1}\phantom{,} w_{j_2}\phantom{,} w_{j_3} \end{bmatrix} = \frac{1}{18} \begin{bmatrix} 1 & \beta & \beta^2 & \beta^3 \end{bmatrix} \begin{bmatrix} \phantom{-}1 & \phantom{-}16 & \phantom{-}1 & \phantom{-}0 \\ -9 & \phantom{-}0 & \phantom{-}9 & \phantom{-}0 \\ \phantom{-}15 & -36 & \phantom{-}27 & -6 \\ -7 & \phantom{-}21 & -21 & \phantom{-}7 \end{bmatrix} \\ \begin{bmatrix} w_{k_0}\phantom{,} w_{k_1}\phantom{,} w_{k_2}\phantom{,} w_{k_3} \end{bmatrix} = \frac{1}{18} \begin{bmatrix} 1 & \gamma & \gamma^2 & \gamma^3 \end{bmatrix} \begin{bmatrix} \phantom{-}1 & \phantom{-}16 & \phantom{-}1 & \phantom{-}0 \\ -9 & \phantom{-}0 & \phantom{-}9 & \phantom{-}0 \\ \phantom{-}15 & -36 & \phantom{-}27 & -6 \\ -7 & \phantom{-}21 & -21 & \phantom{-}7 \end{bmatrix} \end{aligned}`

The values of multiple texels, together with their weights, are combined to produce a filtered value.

The [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` **can** control the process by which multiple texels, together with their weights, are combined to produce a filtered texture value.

When the `reductionMode` is set (explicitly or implicitly) to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT) , a weighted average is computed:

`\begin{aligned} \tau_{3D} &= \sum_{k=j_0}^{k_3}\sum_{j=j_0}^{j_3}\sum_{i=i_0}^{i_3}(w_{i})(w_{j})(w_{k})\tau_{ijk} \\ \tau_{2D} &= \sum_{j=j_0}^{j_3}\sum_{i=i_0}^{i_3}(w_{i})(w_{j})\tau_{ij} \\ \tau_{1D} &= \sum_{i=i_0}^{i_3}(w_{i})\tau_{i} \end{aligned}`

However, if the reduction mode is [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT), the process operates on the above set of multiple texels, together with their weights, computing a component-wise minimum or maximum, respectively, of the components of the set of texels with non-zero weights.

#### Texel Range Clamp {#textures-texel-range-clamp}

When `reductionMode` is [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE_RANGECLAMP_QCOM](samplers.md#VkSamplerReductionModeEXT), the weighted average is clamped to be within the component-wise minimum and maximum of the set of texels with non-zero weights.

#### Texel Mipmap Filtering {#textures-texel-mipmap-filtering}

[VK_SAMPLER_MIPMAP_MODE_NEAREST](samplers.md#VkSamplerMipmapMode) filtering returns the value of a single mipmap level,

τ = τ\[d\].

[VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode) filtering combines the values of multiple mipmap levels (τ\[hi\] and τ\[lo\]), together with their linear weights.

The linear weights are derived from the fraction computed earlier:

`\begin{aligned} w_{hi} &= (1-\delta) \\ w_{lo} &= (\delta) \\ \end{aligned}`

The values of multiple mipmap levels, together with their weights, are combined to produce a final filtered value.

The [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` **can** control the process by which multiple texels, together with their weights, are combined to produce a filtered texture value.

When the `reductionMode` is set (explicitly or implicitly) to [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), a weighted average is computed:

`\begin{aligned} \tau &= (w_{hi})\tau[hi]+(w_{lo})\tau[lo] \end{aligned}`

However, if the reduction mode is [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT), the process operates on the above values, together with their weights, computing a component-wise minimum or maximum, respectively, of the components of the values with non-zero weights.

#### Texel Anisotropic Filtering {#textures-texel-anisotropic-filtering}

Anisotropic filtering is enabled by the `anisotropyEnable` in the sampler. When enabled, the image filtering scheme accounts for a degree of anisotropy.

The particular scheme for anisotropic texture filtering is implementation-dependent. Implementations **should** consider the `magFilter`, `minFilter` and `mipmapMode` of the sampler to control the specifics of the anisotropic filtering scheme used. In addition, implementations **should** consider `minLod` and `maxLod` of the sampler.

+-----------------------------------+------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+
|                                   | For historical reasons, vendor implementations of anisotropic filtering interpret these sampler parameters in different ways, particularly in corner cases such as `magFilter`, `minFilter` of [VK_FILTER_NEAREST](samplers.md#VkFilter) or `maxAnisotropy` equal to 1.0. Applications should not expect consistent behavior in such cases, and should use anisotropic filtering only with parameters which are expected to give a quality improvement relative to `LINEAR` filtering.                                                                                                                     |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
|                                   | The following describes one particular approach to implementing anisotropic filtering for the 2D Image case; implementations **may** choose other methods:                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
|                                   | Given a `magFilter`, `minFilter` of [VK_FILTER_LINEAR](samplers.md#VkFilter) and a `mipmapMode` of [VK_SAMPLER_MIPMAP_MODE_NEAREST](samplers.md#VkSamplerMipmapMode):                                                                                                                                                                                                                                                                                                                                                                                                                                      |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
|                                   | Instead of a single isotropic sample, N isotropic samples are sampled within the image footprint of the image level d to approximate an anisotropic filter. The sum τ~2Daniso~ is defined using the single isotropic τ~2D~(u,v) at level d.                                                                                                                                                                                                                                                                                                                                                                |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
|                                   | `\begin{aligned} \tau_{2Daniso} & = \frac{1}{N}\sum_{i=1}^{N} {\tau_{2D}\left ( u \left ( x - \frac{1}{2} + \frac{i}{N+1} , y \right ), v \left (x-\frac{1}{2}+\frac{i}{N+1}, y \right ) \right )}, & \text{when}\ \rho_{x} > \rho_{y} \\ \tau_{2Daniso} &= \frac{1}{N}\sum_{i=1}^{N} {\tau_{2D}\left ( u \left ( x, y - \frac{1}{2} + \frac{i}{N+1} \right ), v \left (x,y-\frac{1}{2}+\frac{i}{N+1} \right ) \right )}, & \text{when}\ \rho_{y} \geq \rho_{x} \end{aligned}`                                                                                                                             |
|                                   |                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
|                                   | When [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` is [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), the above summation is used. However, if the reduction mode is [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT), the process operates on the above values, together with their weights, computing a component-wise minimum or maximum, respectively, of the components of the values with non-zero weights. |
+-----------------------------------+------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------+

## Texel Footprint Evaluation {#textures-footprint}

The SPIR-V instruction `OpImageSampleFootprintNV` evaluates the set of texels from a single mip level that would be accessed during a [texel filtering](#textures-texel-filtering) operation. In addition to the inputs that would be accepted by an equivalent `OpImageSample*` instruction, `OpImageSampleFootprintNV` accepts two additional inputs. The `Granularity` input is an integer identifying the size of texel groups used to evaluate the footprint. Each bit in the returned footprint mask corresponds to an aligned block of texels whose size is given by the following table:

  `Granularity`   `Dim` = 2D    `Dim` = 3D
  --------------- ------------- -------------
  0               unsupported   unsupported
  1               2x2           2x2x2
  2               4x2           unsupported
  3               4x4           4x4x2
  4               8x4           unsupported
  5               8x8           unsupported
  6               16x8          unsupported
  7               16x16         unsupported
  8               unsupported   unsupported
  9               unsupported   unsupported
  10              unsupported   16x16x16
  11              64x64         32x16x16
  12              128x64        32x32x16
  13              128x128       32x32x32
  14              256x128       64x32x32
  15              256x256       unsupported

  : Table 5. Texel Footprint Granularity Values

The `Coarse` input is used to select between the two mip levels that **may** be accessed during texel filtering when using a `mipmapMode` of [VK_SAMPLER_MIPMAP_MODE_LINEAR](samplers.md#VkSamplerMipmapMode). When filtering between two mip levels, a `Coarse` value of `true` requests the footprint in the lower-resolution mip level (higher level number), while `false` requests the footprint in the higher-resolution mip level. If texel filtering would access only a single mip level, the footprint in that level would be returned when `Coarse` is `false`; an empty footprint would be returned when `Coarse` is `true`.

The footprint for `OpImageSampleFootprintNV` is returned in a structure with six members:

- The first member is a boolean value that is true if the texel filtering operation would access only a single mip level.

- The second member is a two- or three-component integer vector holding the footprint anchor location. For two-dimensional images, the returned components are in units of eight texel groups. For three-dimensional images, the returned components are in units of four texel groups.

- The third member is a two- or three-component integer vector holding a footprint offset relative to the anchor. All returned components are in units of texel groups.

- The fourth member is a two-component integer vector mask, which holds a bitfield identifying the set of texel groups in an 8x8 or 4x4x4 neighborhood relative to the anchor and offset.

- The fifth member is an integer identifying the mip level containing the footprint identified by the anchor, offset, and mask.

- The sixth member is an integer identifying the granularity of the returned footprint.

For footprints in two-dimensional images (`Dim2D`), the mask returned by `OpImageSampleFootprintNV` indicates whether each texel group in an 8x8 local neighborhood of texel groups would have one or more texels accessed during texel filtering. In the mask, the texel group with local group coordinates `(lgx,lgy)` is considered covered if and only if

`\begin{aligned} 0 \neq ((mask.x + (mask.y << 32)) \text{ \& } (1 << (lgy \times 8 + lgx))) \end{aligned}`

where:

- `0 \leq lgx < 8` and `0 \leq lgy < 8` ; and

- `mask` is the returned two-component mask.

The local group with coordinates `(lgx,lgy)` in the mask is considered covered if and only if the texel filtering operation would access one or more texels `\tau_{ij}` in the returned mip level where:

`\begin{aligned} i0 & = \begin{cases} gran.x \times (8 \times anchor.x + lgx), & \text{if } lgx + offset.x < 8 \\ gran.x \times (8 \times (anchor.x - 1) + lgx), & \text{otherwise} \end{cases} \\ i1 & = i0 + gran.x - 1 \\ j0 & = \begin{cases} gran.y \times (8 \times anchor.y + lgy), & \text{if } lgy + offset.y < 8 \\ gran.y \times (8 \times (anchor.y - 1) + lgy), & otherwise \end{cases} \\ j1 & = j0 + gran.y - 1 \end{aligned}`

and

- `i0 \leq i \leq i1` and `j0 \leq j \leq j1` ;

- `gran` is a two-component vector holding the width and height of the texel group identified by the granularity;

- `anchor` is the returned two-component anchor vector; and

- `offset` is the returned two-component offset vector.

For footprints in three-dimensional images (`Dim3D`), the mask returned by `OpImageSampleFootprintNV` indicates whether each texel group in a 4x4x4 local neighborhood of texel groups would have one or more texels accessed during texel filtering. In the mask, the texel group with local group coordinates `(lgx,lgy,lgz)` is considered covered if and only if:

`\begin{aligned} 0 \neq ((mask.x + (mask.y << 32)) \text{ \& } (1 << (lgz \times 16 + lgy \times 4 + lgx))) \end{aligned}`

where:

- `0 \leq lgx < 4` , `0 \leq lgy < 4` , and \\(0 \\leq lgz \< 4\\); and

- `mask` is the returned two-component mask.

The local group with coordinates `(lgx,lgy,lgz)` in the mask is considered covered if and only if the texel filtering operation would access one or more texels `\tau_{ijk}` in the returned mip level where:

`\begin{aligned} i0 & = \begin{cases} gran.x \times (4 \times anchor.x + lgx), & \text{if } lgx + offset.x < 4 \\ gran.x \times (4 \times (anchor.x - 1) + lgx), & \text{otherwise} \end{cases} \\ i1 & = i0 + gran.x - 1 \\ j0 & = \begin{cases} gran.y \times (4 \times anchor.y + lgy), & \text{if } lgy + offset.y < 4 \\ gran.y \times (4 \times (anchor.y - 1) + lgy), & otherwise \end{cases} \\ j1 & = j0 + gran.y - 1 \\ k0 & = \begin{cases} gran.z \times (4 \times anchor.z + lgz), & \text{if } lgz + offset.z < 4 \\ gran.z \times (4 \times (anchor.z - 1) + lgz), & otherwise \end{cases} \\ k1 & = k0 + gran.z - 1 \end{aligned}`

and

- `i0 \leq i \leq i1` , `j0 \leq j \leq j1` , `k0 \leq k \leq k1` ;

- `gran` is a three-component vector holding the width, height, and depth of the texel group identified by the granularity;

- `anchor` is the returned three-component anchor vector; and

- `offset` is the returned three-component offset vector.

If the sampler used by `OpImageSampleFootprintNV` enables anisotropic texel filtering via `anisotropyEnable`, it is possible that the set of texel groups accessed in a mip level may be too large to be expressed using an 8x8 or 4x4x4 mask using the granularity requested in the instruction. In this case, the implementation uses a texel group larger than the requested granularity. When a larger texel group size is used, `OpImageSampleFootprintNV` returns an integer granularity value that **can** be interpreted in the same manner as the granularity value provided to the instruction to determine the texel group size used. If anisotropic texel filtering is disabled in the sampler, or if an anisotropic footprint can be represented as an 8x8 or 4x4x4 mask with the requested granularity, `OpImageSampleFootprintNV` will use the requested granularity as-is and return a granularity value of zero.

`OpImageSampleFootprintNV` supports only two- and three-dimensional image accesses (`Dim2D` and `Dim3D`), and the footprint returned is [poison](fundamentals.md#fundamentals-poison) if a sampler uses an addressing mode other than [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode).

## Weight Image Sampling {#textures-weightimage}

The SPIR-V instruction `OpImageSampleWeightedQCOM` specifies a texture sampling operation involving two images: the *sampled image* and the *weight image*. It is similar to bilinear filtering except more than 2x2 texels may participate in the filter and the filter weights are application-specified rather than computed by fixed-function hardware. The weight image view defines a 2D kernel weights used during sampling.

The `OpImageSampleWeightedQCOM` supports normalized or unnormalized texel coordinates. In addition to the inputs that would be accepted by an equivalent `OpImageSample*` instruction, `OpImageSampleWeightedQCOM` accepts a `weight` input that specifies the view of a sample weight image.

The input `weight` **must** be a view of a 2D or 1D image with `miplevels` equal to `1`, `samples` equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits), created with an identity swizzle, and created with the [VK_IMAGE_USAGE_SAMPLE_WEIGHT_BIT_QCOM](resources.md#VkImageUsageFlagBits) usage flag set. The [VkImageViewSampleWeightCreateInfoQCOM](resources.md#VkImageViewSampleWeightCreateInfoQCOM) specifies additional parameters of the view: `filterCenter`, `filterSize`, and `numPhases`, described in more detail below.

The `weight` input **must** be bound using a [sample weight image](descriptors.md#descriptors-weightimage) descriptor type. The `weight` view defines a filtering kernel that is a region of the view's subresource range. The kernel spans a region from integer texel coordinate (0,0) to (`filterSize.x`-1, `filterSize.y`-1). It is valid for the view's subresource to have dimensions larger than the kernel but the texels with integer coordinates greater than (`filterSize.width`-1, `filterSize.height`-1) are ignored by weight sampling.

`filterCenter` designates an integer texel coordinate within the filter kernel as being the \'center\' of the kernel. The center **must** be in the range (0,0) to (`filterSize.x`-1, `filterSize.y`-1). `numPhases` describes the number of filter phases used to provide sub-pixel filtering. Both are described in more detail below.

### Weight Image Layout {#textures-weightimage-layout}

The weight image specifies filtering kernel weight values. A 2D image view can be used to specify a 2D matrix of filter weights. For separable filters, a 1D image view can be used to specify the horizontal and vertical weights.

#### 2D Non-Separable Weight Filters {#_2d_non_separable_weight_filters}

A 2D image view defined with [VkImageViewSampleWeightCreateInfoQCOM](resources.md#VkImageViewSampleWeightCreateInfoQCOM) describes a 2D matrix (`filterSize.width` × `filterSize.height`) of weight elements with the filter's center point at `filterCenter`. Note that `filterSize` can be smaller than the view's subresource, but the filter will always be located starting at integer texel coordinate (0,0).

The following figure illustrates a 2D convolution filter having `filterSize` of (4,3) and `filterCenter` at (1, 1).

![A two-dimensional convolution filter drawn as a grid of four columns by three rows of weight cells, labeled with their coordinates from (0,0) at the top left to (3,2) at the bottom right. The cell at (1,1) is labeled origin.](https://docs.vulkan.org/spec/latest/_images/weight_filter_2d.svg) Figure 10. 2D Convolution Filter

For a 2D weight filter, the phases are stored as layers of a 2D array image. The width and height of the view's subresource range **must** be less than or equal to [VkPhysicalDeviceImageProcessingPropertiesQCOM](devsandqueues.md#VkPhysicalDeviceImageProcessingPropertiesQCOM)::`maxWeightFilterDimension`. The layers are stored in horizontal phase major order. Expressed as a formula, the layer index for each filter phase is computed as:

    layerIndex(horizPhase,vertPhase,horizPhaseCount) = (vertPhase * horizPhaseCount) + horizPhase

#### 1D Separable Weight Filters {#_1d_separable_weight_filters}

A separable weight filter is a 2D filter that can be specified by two 1D filters in the x and y directions such that their product yields the 2D filter. The following example shows a 2D filter and its associated separable 1D horizontal and vertical filters.

![A separable two-dimensional filter with weights 3 and 6 in its top row and 4 and 8 in its bottom row, shown beside the two one-dimensional filters it is made from: a horizontal filter with weights 1 and 2, and a vertical filter with weights 3 and 4.](https://docs.vulkan.org/spec/latest/_images/weight_filter_1d_separable.svg) Figure 11. Separable 2D Convolution Filter

A 1D array image view defined with [VkImageViewSampleWeightCreateInfoQCOM](resources.md#VkImageViewSampleWeightCreateInfoQCOM) and with `layerCount` equal to \'2\' describes a separable weight filter. The horizontal weights are specified in slice \'0\' and the vertical weights in slice \'1\'. The `filterSize` and `filterCenter` specify the size and origin of the horizontal and vertical filters. For many use cases, 1D separable filters can offer a performance advantage over 2D filters.

For a 1D separable weight filter, the phases are arranged into a 1D array image with two layers. The horizontal weights are stored in layer 0 and the vertical weights in layer 1. Within each layer of the 1D array image, the weights are arranged into groups of 4, and then arranged by phase. Expressed as a formula, the 1D texel offset for each weight within each layer is computed as:

    // Let horizontal weights have a weightIndex of [0, filterSize.width - 1]
    // Let vertical weights have a weightIndex of [0, filterSize.height - 1]
    // Let phaseCount be the number of phases in either the vertical or horizontal direction.

    texelOffset(phaseIndex,weightIndex,phaseCount) = (phaseCount * 4 * (weightIndex / 4)) + (phaseIndex * 4) + (weightIndex % 4)

### Weight Sampling Phases {#textures-weightimage-filterphases}

When using weight image sampling, the texture coordinates may not align with a texel center in the sampled image. In this case, the filter weights can be adjusted based on the subpixel location. This is termed "subpixel filtering" to indicate that the origin of the filter lies at a subpixel location other than the texel center. Conceptually, this means that the weight filter is positioned such that filter taps do not align with sampled texels exactly. In such a case, modified filter weights may be needed to adjust for the off-center filter taps. Unlike bilinear filtering where the subpixel weights are computed by the implementation, subpixel weight image sampling requires that the per-phase filter weights are pre-computed by the application and stored in an array where each slice of the array is a "filter phase". The array is indexed by the implementation based on subpixel positioning. Rather than a single 2D kernel of filter weights, the application provides an array of kernels, one set of filter weights per phase.

The number of phases is restricted by the following requirements, which apply to both separable and non-separable filters:

- The number of phases in the vertical direction, phaseCount~vert~, **must** be a power of two (i.e., 1, 2, 4, etc.).

- The number of phases in the horizontal direction phaseCount~horiz~, **must** equal phaseCount~vert~.

- The total number of phases, phaseCount~vert~ × phaseCount~horiz~, **must** be less than or equal to [VkPhysicalDeviceImageProcessingPropertiesQCOM](devsandqueues.md#VkPhysicalDeviceImageProcessingPropertiesQCOM)::`maxWeightFilterPhases`.

### Weight Sampler Parameters {#textures-weightimage-sampler}

Weight sampling requires `VkSamplerCreateInfo` `addressModeU` and `addressModeV` **must** be [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) or [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_BORDER](samplers.md#VkSamplerAddressMode). If [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_BORDER](samplers.md#VkSamplerAddressMode) is used, then the border color **must** be [VK_BORDER_COLOR_FLOAT_TRANSPARENT_BLACK](samplers.md#VkBorderColor).

### Weight Sampling Operation {#textures-weightimage-filteroperation}

The 2D unnormalized texel coordinates `(u,v)` are transformed by `filterCenter` to specify coordinates `i_{0}, j_{0}` .

`\begin{aligned} i_{0} &= \left\lfloor u - filterCenter_{x} \right\rfloor \\[1em] j_{0} &= \left\lfloor v - filterCenter_{y} \right\rfloor \end{aligned}`

where `filterCenter` is specified by [VkImageViewSampleWeightCreateInfoQCOM](resources.md#VkImageViewSampleWeightCreateInfoQCOM)::`filterCenter`.

Two sets of neighboring integer 2D texel coordinates are generated. The first set is used for selecting texels from the sampled image `\tau` and the second set used for selecting texels from the weight image `w` . The first set of neighboring coordinates are combinations of `i_{0}` to `i_{filterWidth-1}` and `j_{0}` to `j_{filterHeight-1}` . The second set of neighboring coordinates are combinations of `k_{0}` to `k_{filterWidth-1}` and `l_{0}` to `l_{filterHeight-1}` . The first and second sets each contain \\((filterWidth \\times filterHeight)\\) of pairs of `(i,j)` and `(k,l)` coordinates respectively.

`\begin{aligned} \{i_q\}_{q=0}^{q=filterWidth-1} \quad &= i_{0} + q \\[1em] \{j_q\}_{q=0}^{q=filterHeight-1} \quad &= j_{0} + q \\[1em] \{k_q\}_{q=0}^{q=filterWidth-1} \quad &= q \\[1em] \{l_q\}_{q=0}^{q=filterHeight-1} \quad &= q \end{aligned}`

where `filterWidth` and `filterHeight` are specified by [VkImageViewSampleWeightCreateInfoQCOM](resources.md#VkImageViewSampleWeightCreateInfoQCOM)::`filterSize`.

Each of the generated integer coordinates `({i_q}, {j_q})` is transformed by [texture wrapping operation](#textures-wrapping-operation), followed by [integer texel coordinate validation](#textures-integer-coordinate-validation). If any coordinate fails coordinate validation, it is a Border Texel and [border replacement](#textures-border-replacement) is performed.

The phase index `\psi` is computed from the fraction bits of the unnormalized 2D texel coordinates:

`\begin{aligned} phaseCount_{h} = phaseCount_{v} &= \sqrt{numPhases} \\[1em] hPhase &= \left\lfloor\mathbin{frac}\left( u - 0.5 \right) \times phaseCount_{h} \right\rfloor \\[1em] vPhase &= \left\lfloor\mathbin{frac}\left( v - 0.5 \right) \times phaseCount_{v} \right\rfloor \\[1em] \psi &= \left(vPhase \times phaseCount_{h}\right) + hPhase \end{aligned}`

where the number of fraction bits retained is `\mathbin{log2}\left( \sqrt{numPhases} \right)` specified by [VkImageViewSampleWeightCreateInfoQCOM](resources.md#VkImageViewSampleWeightCreateInfoQCOM)::`numPhases`.

Each pair of texel coordinates `(i,j)` in the first set selects a single texel value `\tau_{ij}` from the sampled image. Each pair of texel coordinates `(k,l)` in the second set, combined with phaseIndex `\psi` , selects a single weight from the weight image `w(k,l,\psi)` .

`\begin{aligned} w(k,l,\psi) &= \begin{cases} w_{kl}[\psi]\quad\text{(}\psi\text{ as layer index)} & \text{for 2D array view (non-separable filter) } \\ weight_{h} \times weight_{v} & \text{for 1D array view (separable filter) } \\ \end{cases} \end{aligned}`

If `w` is a 2D array view, then non-separable filtering is specified, and integer coordinates `(k,l)` are used to select texels from layer `\psi` of `(w)` . If `w` is a 1D array view, then separable filtering is specified and integer coordinates `(k,l)` are transformed to `(k_{packed},l_{packed})` , and used to select horizontal weight `(weight_{h})` and vertical weight `(weight_{v})` texels from layer 0 and layer 1 of `(w)` respectively.

`\begin{aligned} k_{packed} & = \left(phaseCount_{h} \times 4 \times \left\lfloor k / 4 \right\rfloor\right) + \left(hPhase \times 4\right) + \left(k \mathbin{\%} 4\right) \\[1em] l_{packed} & = \left(phaseCount_{v} \times 4 \times \left\lfloor l / 4 \right\rfloor\right) + \left(vPhase \times 4\right) + \left(l \mathbin{\%} 4\right) \\[1em] weight_{h} & = w_{k_{packed}}[0] & \text{(horizontal weights packed in layer 0)} \\[1em] weight_{v} & = w_{l_{packed}}[1] & \text{(vertical weights packed in layer 1)} \end{aligned}`

Where `\mathbin{\%}` refers to the integer modulo operator.

Each selected texel is read with the operations specified in [Texel Reads](#textures-texel-reads), and their values are combined to produce a filtered value.

`\begin{aligned} \tau_{weightSampling} &= \sum_{{j=j_0} \atop {l=l_0}}^{j_{filterHeight-1} \atop {l_{filterHeight-1}}}\quad \sum_{{i=i_0}\atop {k=k_0}}^{i_{filterWidth-1} \atop {k_{filterWidth-1}}}w(k,l,\psi)\tau_{ij} \\ \end{aligned}`

When [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` is [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), the above summation is used. However, if the reduction mode is [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT), the process operates on the above values, computing a component-wise minimum or maximum of the texels with non-zero weights. If the reduction mode is [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT), each `w(k,l,\psi)` weight **must** be equal to 0.0 or 1.0, otherwise [poison](fundamentals.md#fundamentals-poison) is returned.

Finally, the operations described in [Component swizzle](#textures-component-swizzle) are performed and the final result is returned to the shader.

## Block Matching {#textures-blockmatch}

The SPIR-V instructions `opImageBlockMatchSAD` and `opImageBlockMatchSSD` specify texture block matching operations where a block or region of texels within a *target image* is compared with a same-sized region in a *reference image*. The instructions make use of two image views: the *target view* and the *reference view*. The target view and reference view can be the same view, allowing block matching of two blocks within a single image.

Similar to an equivalent `OpImageFetch` instruction, `opImageBlockMatchSAD` and `opImageBlockMatchSAD` specify an `image` and an integer texel `coordinate` which describes the bottom-left texel of the target block. There are three additional inputs. The `reference` and `refCoodinate` specify the bottom-left texel of the reference block. The `blockSize` specifies the integer width and height of the target and reference blocks to be compared, and **must** not be greater than [VkPhysicalDeviceImageProcessingPropertiesQCOM](devsandqueues.md#VkPhysicalDeviceImageProcessingPropertiesQCOM).`maxBlockMatchRegion`. If `blockSize` is specified with either dimension `0`, `Result` will return [poison](fundamentals.md#fundamentals-poison).

`opImageBlockMatchWindowSAD` and `opImageBlockMatchWindowSSD` take the same input parameters as the corresponding non-window instructions. The block matching comparison is performed for all pixel values within a 2D window whose dimensions are specified in the sampler.

### Block Matching Sampler Parameters {#textures-blockmatch-sampler}

Block matching operations **must** be specified with identical samplers to use with the *target* and *reference* images, which is defined as the *input* sampler.

The *input* sampler **must** be created with: \* For `opImageBlockMatchSAD` and `opImageBlockMatchSSD`, `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), or [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_BORDER](samplers.md#VkSamplerAddressMode) with [VK_BORDER_COLOR_FLOAT_TRANSPARENT_BLACK](samplers.md#VkBorderColor) \* For `opImageBlockMatchWindowSAD`, `opImageBlockMatchWindowSSD`, `opImageBlockMatchGatherSAD`, or `opImageBlockMatchGatherSSD` instructions, `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_BORDER](samplers.md#VkSamplerAddressMode) with [VK_BORDER_COLOR_FLOAT_TRANSPARENT_BLACK](samplers.md#VkBorderColor) , or if the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is enabled, equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) \* For `opImageBlockMatchWindowSAD`, `opImageBlockMatchWindowSSD`, `opImageBlockMatchGatherSAD`, or `opImageBlockMatchGatherSSD` instructions, with either `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode) \* `unnormalizedCoordinates` equal to [VK_TRUE](fundamentals.md#VK_TRUE) \* `components` equal to [VK_COMPONENT_SWIZZLE_IDENTITY](resources.md#VkComponentSwizzle) \* `minFilter` equal to [VK_FILTER_NEAREST](samplers.md#VkFilter) \* `mipmapMode` equal to [VK_SAMPLER_MIPMAP_MODE_NEAREST](samplers.md#VkSamplerMipmapMode) \* `minLod` and `maxLod` equal to `0` \* `anisotropyEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) \* `compareEnable` equal to [VK_FALSE](fundamentals.md#VK_FALSE) \* For `opImageBlockMatchWindowSAD` and `opImageBlockMatchWindowSSD` instructions, [VkSamplerBlockMatchWindowCreateInfoQCOM](samplers.md#VkSamplerBlockMatchWindowCreateInfoQCOM) **must** be included in the `pNext` chain.

Other sampler states are ignored.

  -- -----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------
     *Reference* image does not support wrap modes and the coordinates **must** remain inside the image. Application **must** specify wrap modes in the sampler object because it **must** be identical with the *target* image's sampler object, which does support wrap modes.
  -- -----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------

The *target* and *reference* images **must** be created with: \* `imageType` equal to [VK_IMAGE_TYPE_2D](resources.md#VkImageType) \* `mipLevels` equal to `1` \* `arrayLayers` equal to `1` \* `samples` equal to [VK_SAMPLE_COUNT_1_BIT](limits.md#VkSampleCountFlagBits) \* `format` equal to a compatible [block matching format](descriptors.md#descriptors-blockmatch) \* `usage` equal to `VK_IMAGE_USAGE_SAMPLE_BLOCK_MATCH_BIT_QCOM`

### Block Matching Operation {#textures-blockmatch-filteroperation}

Block matching SPIR-V instructions `opImageBlockMatchSAD` and `opImageBlockMatchSSD` specify two sets of 2D integer texel coordinates: target coordinates `(u,v)` and reference coordinates `(s,t)` .

The coordinates define the bottom-left texel of the target block `(i_{0}, j_{0})` and the reference block \\((k\_{0}, l\_{0})\\).

`\begin{aligned} i_{0} &= u \\[1em] j_{0} &= v \\[1em] k_{0} &= s \\[1em] l_{0} &= t \end{aligned}`

For the target block, a set of neighboring integer texel coordinates are generated. The neighboring coordinates are combinations of `i_{0}` to `i_{blockWidth-1}` and `j_{0}` to `j_{blockHeight-1}` . The set is of size `blockWidth \times blockHeight` .

`\begin{aligned} \{i_q\}_{q=0}^{q=blockWidth-1} \quad &= i_{0} + q \\[1em] \{j_q\}_{q=0}^{q=blockHeight-1} \quad &= j_{0} + q \end{aligned}`

where `blockWidth` and `blockHeight` are specified by the `blockSize` operand.

If any target integer texel coordinate `(i,j)` in the set fails [integer texel coordinate validation](#textures-integer-coordinate-validation), then the texel is an invalid texel and [border replacement](#textures-border-replacement) is performed.

Similarly for the reference block, a set of neighboring integer texel coordinates are generated.

`\begin{aligned} \{k_q\}_{q=0}^{q=blockWidth-1} \quad &= k_{0} + q \\[1em] \{l_q\}_{q=0}^{q=blockHeight-1} \quad &= l_{0} + q \end{aligned}`

If the [`blockMatchExtendedClampToEdge`](features.md#features-blockMatchExtendedClampToEdge) feature is enabled, and the *input* sampler was created with `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), then any reference texel coordinate `(k,l)` in the set that fails [integer texel coordinate validation](#textures-integer-coordinate-validation) is an invalid texel and [border replacement](#textures-border-replacement) is performed. Otherwise, each reference texel coordinate `(k,l)` in the set **must** not fail integer texel coordinate validation. To avoid **undefined** behavior, application shader **must** guarantee that the reference block is fully within the bounds of the reference image.

Each pair of texel coordinates `(i,j)` in the set selects a single texel from the target image `\tau_{ij}` . Each pair of texel coordinates `(k,l)` in the set selects a single texel from the reference image `\upsilon_{kl}` .

Each selected texel is read with the operations specified in [Texel Reads](#textures-texel-reads), without performing [Component Substitution](images.md#images-component-substitution).

The difference between target and reference texel values is summed to compute a difference metric. The `opImageBlockMatchSAD` computes the sum of absolute differences.

`\begin{aligned} \tau_{SAD} &= \sum_{{j=j_0} \atop {l=l_0}}^{{j_{blockHeight-1}} \atop {l_{blockHeight-1}}} \quad\sum_{{i=i_0} \atop {k=k_0}}^{{i_{blockWidth-1}} \atop {k_{blockWidth-1}}}|\upsilon_{kl}-\tau_{ij}| \\ \end{aligned}`

The `opImageBlockMatchSSD` computes the sum of the squared differences.

`\begin{aligned} \tau_{SSD} &= \sum_{{j=j_0} \atop {l=l_0}}^{{j_{blockHeight-1}} \atop {l_{blockHeight-1}}} \quad\sum_{{i=i_0} \atop {k=k_0}}^{{i_{blockWidth-1}} \atop {k_{blockWidth-1}}}|\upsilon_{kl}-\tau_{ij}|^2 \\ \end{aligned}`

When [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` is [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), the above summation is used. However, if the reduction mode is [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT), the process operates on the above values, computing a component-wise minimum or maximum of `|\upsilon_{kl}-\tau_{ij}|` , respectively. For `\tau_{SAD}` , the minimum or maximum difference is computed and for `\tau_{SSD}` , the square of the minimum or maximum is computed.

Finally, the operations described in [Component Substitution](images.md#images-component-substitution) and [Component swizzle](#textures-component-swizzle) are performed and the final result is returned to the shader. The component swizzle is specified by the *target image* descriptor; any swizzle specified by the *reference image* descriptor is ignored.

#### Block Matching Window Operation {#textures-blockmatchwindow-filteroperation}

Window block matching SPIR-V instructions `opImageBlockMatchWindowSAD` and `opImageBlockMatchWindowSSD` specify two sets of 2D integer texel coordinates: target coordinates `(u,v)` and reference coordinates `(s,t)` . The [block matching operation](#textures-blockmatch-filteroperation) is performed repeatedly, for multiple sets of target integer coordinates within the specified window. These instructions effectively search a region or "window" within the target texture and identify the window coordinates where the minimum or maximum error metric is found. These instructions only support single component image formats.

The target coordinates are combinations of coordinates from `(u,v)` to `(u + windowWidth - 1, v + windowHeight - 1)` where `windowHeight` and `windowWidth` are specified by [VkSamplerBlockMatchWindowCreateInfoQCOM](samplers.md#VkSamplerBlockMatchWindowCreateInfoQCOM)::`windowExtent`. At each target coordinate, a [block matching operation](#textures-blockmatch-filteroperation) is performed, resulting in a difference metric. The reference coordinate `(s,t)` is fixed. The block matching operation is repeated \\(windowWidth \\times windowHeight\\) times.

The resulting minimum or maximum error is returned in the R component of the output. The integer window coordinates `(x,y)` are returned in the G and B components of the output. The A component is 0. The minimum or maximum behavior is selected by [VkSamplerBlockMatchWindowCreateInfoQCOM](samplers.md#VkSamplerBlockMatchWindowCreateInfoQCOM)::`windowCompareMode`.

The following pseudocode describes the operation `opImageBlockMatchWindowSAD`. The pseudocode for `opImageBlockMatchWindowSSD` follows an identical pattern.

    vec4 opImageBlockMatchGatherSAD( sampler2D target,
                                     uvec2 targetCoord,
                                     sampler2D reference,
                                     uvec2 refCoord,
                                     uvec2 blocksize) {
        // Two parameters are sourced from the VkSampler associated with
        // `target`:
        //    compareMode  (which can be either `MIN` or `MAX`)
        //    uvec2 window (which defines the search window)

        minSAD = INF;
        maxSAD = -INF;
        uvec2 minCoord;
        uvec2 maxCoord;

        for (uint x=0, x<window.width; x++) {
            for (uint y=0; y<window.height; y++) {
                float SAD = textureBlockMatchSAD(target,
                                                 targetCoord + uvec2(x, y),
                                                 reference,
                                                 refCoord,
                                                 blocksize).x;
                if (SAD < minSAD) {
                    minSAD = SAD;
                    minCoord = uvec2(x,y);
                }
                if (SAD > maxSAD) {
                    maxSAD = SAD;
                    maxCoord = uvec2(x,y);
                }
            }
        }
        if (compareMode==MIN) {
            return vec4(minSAD, minCoord.x, minCoord.y, 0.0);
        } else {
            return vec4(maxSAD, maxCoord.x, maxCoord.y, 0.0);
        }
    }

#### Block Matching Gather Operation {#textures-blockmatchgather-filteroperation}

Block matching Gather SPIR-V instructions `opImageBlockMatchGatherSAD` and `opImageBlockMatchGatherSSD` specify two sets of 2D integer texel coordinates: target coordinates `(u,v)` and reference coordinates `(s,t)` .

These instructions perform the [block matching operation](#textures-blockmatch-filteroperation) 4 times, using integer target coordinates `(u,v)` , `(u+1,v)` , `(u+2,v)` , and `(u+3,v)` . The R component from each of those 4 operations is gathered and returned in the R, G, B, and A components of the output respectively. For each block match operation, the reference coordinate is `(s,t)` . For each block match operation, only the R component of the target and reference images is compared. The following pseudocode describes the operation opImageBlockMatchGatherSAD. The pseudocode for opImageBlockMatchGatherSSD follows an identical pattern.

    vec4 opImageBlockMatchGatherSAD(sampler2D target,
                                    uvec2 targetCoord,
                                    sampler2D reference,
                                    uvec2 refCoord,
                                    uvec2 blocksize) {
        vec4 out;
        for (uint x=0, x<4; x++) {
                float SAD = textureBlockMatchSAD(target,
                                                 targetCoord + uvec2(x, 0),
                                                 reference,
                                                 refCoord,
                                                 blocksize).x;
                if (x == 0) {
                    out.x = SAD;
                }
                if (x == 1) {
                    out.y = SAD;
                }
                if (x == 2) {
                    out.z = SAD;
                }
                if (x == 3) {
                    out.w = SAD;
                }
        }
        return out;
    }

## Box Filter Sampling {#textures-boxfilter}

The SPIR-V instruction `OpImageBoxFilterQCOM` specifies a texture box filtering operation where a weighted average of a region of texels is computed, with the weights proportional to the coverage of each of the texels.

In addition to the inputs that would be accepted by an equivalent `OpImageSample*` instruction, `OpImageBoxFilterQCOM` accepts one additional input, `boxSize` which specifies the width and height in texels of the region to be averaged.

The figure below shows an example of using `OpImageBoxFilterQCOM` to sample from a 8 × 4 texel two-dimensional image, with unnormalized texture coordinates (4.125, 2.625) and `boxSize` of (2.75, 2.25). The filter will read 12 texel values and compute a weights based portion of each texel covered by the box.

![Box filter sampling example on the eight by four texel grid. A filled box centered on the sample point (u, v) = (4.125, 2.625) has boxWidth 2.75, with startFracU = 0.75 and endFracU = 0.5 marking the partly covered texel columns at its left and right edges. A bracket along the bottom marks a filterWidth of 4 texels, from i=2 to i=5.](https://docs.vulkan.org/spec/latest/_images/vulkantexture_boxFilter.svg) Figure 12. Box Filter Sampling Example

If `boxSize` has height and width both equal to 1.0, then this instruction will behave as traditional bilinear filtering. The `boxSize` parameter **must** be greater than or equal to 1.0 and **must** not be greater than [VkPhysicalDeviceImageProcessingPropertiesQCOM](devsandqueues.md#VkPhysicalDeviceImageProcessingPropertiesQCOM).`maxBoxFilterBlockSize`.

### Box Filter Sampler Parameters {#textures-boxfilter-sampler}

The input `sampler` **must** be created with `addressModeU` and `addressModeV` equal to [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE](samplers.md#VkSamplerAddressMode), or [VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_BORDER](samplers.md#VkSamplerAddressMode) with [VK_BORDER_COLOR_FLOAT_TRANSPARENT_BLACK](samplers.md#VkBorderColor).

### Box Filter Operation {#textures-boxfilter-filteroperation}

The 2D unnormalized texel coordinates `(u,v)` are transformed by `boxSize` to specify integer texel coordinates \\((i\_{0}, j\_{0})\\) of the bottom left texel for the filter.

`\begin{aligned} i_{0} &= \left\lfloor u - \frac{boxWidth}{2} \right\rfloor \\[1em] j_{0} &= \left\lfloor v - \frac{boxHeight}{2} \right\rfloor \end{aligned}`

where `boxWidth` and `boxHeight` are specified by the code:(x,y) components of the `boxSize` operand.

The filter dimensions `(filterWidth \times filterHeight)` are computed from the fractional portion of the `(u,v)` coordinates and the `boxSize` .

`\begin{aligned} startFracU &= \mathbin{frac}\left(u - \frac{boxWidth}{2} \right) \\[1em] startFracV &= \mathbin{frac}\left(v - \frac{boxHeight}{2} \right) \\[1em] endFracU &= \mathbin{frac}\left( startFracU + boxWidth \right) \\[1em] endFracV &= \mathbin{frac}\left( startFracV + boxHeight \right) \\[1em] filterWidth &= \left\lceil startFracU + boxWidth \right\rceil \\[1em] filterHeight &= \left\lceil startFracV + boxHeight \right\rceil \end{aligned}`

where the number of fraction bits retained by `frac()` is specified by `VkPhysicalDeviceLimits`::`subTexelPrecisionBits`.

A set of neighboring integer texel coordinates are generated. The neighboring coordinates are combinations of `i_{0}` to `i_{filterWidth-1}` and `j_{0}` to `j_{filterHeight-1}` , with `i_{0}, j_{0}` being the top-left coordinate of this set. The set is of size `(filterWidth \times filterHeight)` .

`\begin{aligned} \{i_q\}_{q=0}^{q=filterWidth-1} \quad &= i_{0} + q \\[1em] \{j_q\}_{q=0}^{q=filterHeight-1} \quad &= j_{0} + q \end{aligned}`

Each of the generated integer coordinates `({i_q}, {j_q})` is transformed by [texture wrapping operation](#textures-wrapping-operation), followed by [integer texel coordinate validation](#textures-integer-coordinate-validation). If any coordinate fails coordinate validation, it is a Border Texel and [border replacement](#textures-border-replacement) is performed.

Horizontal weights `horizWeight_{0}` to `horizWeight_{boxWidth-1}` and vertical weights `vertWeight_{0}` to `vertWeight_{boxHeight-1}` are computed. Texels that are fully covered by the box will have a horizontal and vertical weight of 1. Texels partially covered by the box will have reduced weights proportional to the coverage.

`\begin{aligned} horizWeight_{i} &= \begin{cases} \left(1-startFracU \right), & \text{for } (i == 0) \\ \left(endFracU \right), & \text{for } (i == filterWidth-1) \text{ and } (endFracU != 0) \\ \left(1\right), & \text{otherwise} \\ \end{cases} \end{aligned}` `\begin{aligned} vertWeight_{j} &= \begin{cases} \left(1-startFracV \right), & \text{for } (j == 0) \\ \left(endFracV \right), & \text{for } (j == filterHeight-1) \text{ and } (endFracV !=0) \\ \left(1\right), & \text{otherwise} \\ \end{cases} \end{aligned}`

The values of multiple texels, together with their horizontal and vertical weights, are combined to produce a box filtered value.

`\begin{aligned} \tau_{boxFilter} &= \frac{1}{boxHeight \times boxWidth} \sum_{j=j_0}^{j_{filterHeight-1}}\quad\sum_{i=i_0}^{i_{filterWidth-1}}(horizWeight_i)(vertWeight_j)\tau_{ij} \\ \end{aligned}`

When [VkSamplerReductionModeCreateInfo](samplers.md#VkSamplerReductionModeCreateInfo)::`reductionMode` is [VK_SAMPLER_REDUCTION_MODE_WEIGHTED_AVERAGE](samplers.md#VkSamplerReductionModeEXT), the above summation is used. However, if the reduction mode is [VK_SAMPLER_REDUCTION_MODE_MIN](samplers.md#VkSamplerReductionModeEXT) or [VK_SAMPLER_REDUCTION_MODE_MAX](samplers.md#VkSamplerReductionModeEXT), the process operates on the above values, computing a component-wise minimum or maximum of the texels.

## Image Operation Steps {#textures-instructions}

Each step described in this chapter is performed by a subset of the image instructions:

- Texel Input Validation Operations, Format Conversion, Texel Replacement, Conversion to RGBA, and Component Swizzle: Performed by all sampling instructions.

- Depth Comparison: Performed by `OpImage*Dref` instructions.

- Projection: Performed by all `OpImage*Proj` instructions.

- Derivative Image Operations, Cube Map Operations, Scale Factor Operation, LOD Operation and Image Level(s) Selection, and Texel Anisotropic Filtering: Performed by all `OpImageSample*` and `OpImageSparseSample*` instructions.

- (s,t,r,q,a) to (u,v,w,a) Transformation, Wrapping, and (u,v,w,a) to (i,j,k,l,n) Transformation And Array Layer Selection: Performed by all `OpImageSample`, `OpImageSparseSample`, `OpImageGatherQCOM`, and `OpImage*Gather` instructions.

- Texel Gathering: Performed by `OpImage*Gather` and `OpImageGatherQCOM` instructions.

- Texel Footprint Evaluation: Performed by `OpImageSampleFootprint` instructions.

- Texel Filtering: Performed by all `OpImageSample*` and `OpImageSparseSample*` instructions.

- Sparse Residency: Performed by all `OpImageSparse*` instructions.

- (s,t,r,q,a) to (u,v,w,a) Transformation, Wrapping, and Weight Image Sampling: Performed by `OpImageSampleWeighted*` instructions.

- (s,t,r,q,a) to (u,v,w,a) Transformation, Wrapping, and Block Matching: Performed by `opImageBlockMatch*` instructions.

- (s,t,r,q,a) to (u,v,w,a) Transformation, Wrapping, and Box Filter Sampling: Performed by `OpImageBoxFilter*` instructions.

## LOD Query {#textures-lod-query}

`OpImageQueryLod` returns the LOD parameters that would be used in a sampling instruction with the given image and coordinates. If the descriptor that would be accessed is a null descriptor then (0,0) is returned. Otherwise, the steps described in this chapter are performed as if for `OpImageSampleImplicitLod`, up to [Scale Factor Operation, LOD Operation and Image Level(s) Selection](#textures-lod-and-scale-factor). The return value is the vector (d~l~ - level~base~, λ\'). These values **may** be subject to implementation-specific maxima and minima for very large, out-of-range values.

If the image is a [weight image](#textures-weightimage), the value returned by `OpImageQueryLod` is [poison](fundamentals.md#fundamentals-poison).
