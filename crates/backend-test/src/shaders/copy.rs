// SPDX-License-Identifier: GPL-3.0-or-later

//! Slang the copy and barrier tests compile.

pub const SAMPLE_TO_BUFFER: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] Sampler2D<float4> source_image;
[[vk::binding(1, 1)]] RWStructuredBuffer<uint> output_buffer;

uint pack(float4 color) {
    uint4 bytes = uint4(round(saturate(color) * 255.0));
    return bytes.x | (bytes.y << 8) | (bytes.z << 16) | (bytes.w << 24);
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    int2 coord = int2(id.xy);
    float4 texel = source_image.Load(int3(coord, 0));
    output_buffer[coord.y * 8 + coord.x] = pack(texel);
}
";

pub const SAMPLE_TO_IMAGE: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] Sampler2D<float4> source_image;
[[vk::binding(1, 1)]] RWTexture2D<float4> target_image;

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    int2 coord = int2(id.xy);
    target_image[coord] = source_image.Load(int3(coord, 0));
}
";

pub const WRITE_PATTERN: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] RWStructuredBuffer<uint> data_buffer;

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    data_buffer[id.x] = id.x * 3u + 1u;
}
";

pub const TRANSFORM_PATTERN: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] StructuredBuffer<uint> data_buffer;
[[vk::binding(1, 1)]] RWStructuredBuffer<uint> result_buffer;

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    result_buffer[id.x] = data_buffer[id.x] * 2u + 7u;
}
";
