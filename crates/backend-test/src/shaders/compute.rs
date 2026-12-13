// SPDX-License-Identifier: GPL-3.0-or-later

//! Slang the compute tests compile.

pub const WRITE_PATTERN: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

[[vk::binding(0, 1)]] RWStructuredBuffer<uint> output_buffer;

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    output_buffer[id.x] = id.x * 7u + 3u;
}
";

pub const STORAGE_IMAGE_WRITE: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] RWTexture2D<float4> target;

[numthreads(4, 4, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    int2 texel = int2(id.xy);
    float4 color = float4(
        40.0 + 50.0 * float(texel.x),
        200.0 - 40.0 * float(texel.y),
        60.0 + 30.0 * float(texel.y),
        255.0 - 40.0 * float(texel.y)) / 255.0;
    target[texel] = color;
}
";
