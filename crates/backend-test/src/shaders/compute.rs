// SPDX-License-Identifier: GPL-3.0-or-later

//! Slang the compute tests compile.

pub const WRITE_PATTERN: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

[[vk::binding(0, 1)]] RWStructuredBuffer<uint> output_buffer;

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    output_buffer[id.x] = id.x * 7u + 3u;
}
";

pub const SINGLE_INVOCATION: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

[[vk::binding(0, 1)]] RWStructuredBuffer<uint> output_buffer;

[numthreads(1, 1, 1)]
void main() {
    output_buffer[0] = 1u;
}
";

pub const UNIFORM_PARAMS: &str = r"struct Params {
    uint base;
    uint scale;
};

[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] ConstantBuffer<Params> params;
[[vk::binding(1, 1)]] RWStructuredBuffer<uint> output_buffer;

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    output_buffer[id.x] = params.base + id.x * params.scale;
}
";

pub const SAMPLED_IMAGE: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] Sampler2D<float4> combined_nearest;
[[vk::binding(1, 1)]] Sampler2D<float4> combined_linear;
[[vk::binding(2, 1)]] Sampler2D<float4> combined_repeat;
[[vk::binding(3, 1)]] Sampler2D<float4> combined_clamp;
[[vk::binding(4, 1)]] Sampler2D<float4> combined_border;
[[vk::binding(5, 1)]] SamplerState separate_sampler;
[[vk::binding(6, 1)]] Texture2D<float4> sampled_texture;
[[vk::binding(7, 1)]] RWStructuredBuffer<uint> output_buffer;

static const uint TEXELS = 16u;
static const uint SIDE = 4u;

float2 texel_uv(uint index) {
    return (float2(float(index % SIDE), float(index / SIDE)) + 0.5) / float(SIDE);
}

uint pack(float4 color) {
    uint4 bytes = uint4(round(saturate(color) * 255.0));
    return bytes.x | (bytes.y << 8) | (bytes.z << 16) | (bytes.w << 24);
}

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint index = id.x;
    float4 color = float4(0.0, 0.0, 0.0, 0.0);
    if (index < TEXELS) {
        color = combined_nearest.SampleLevel(texel_uv(index), 0.0);
    } else if (index < 2u * TEXELS) {
        color = combined_linear.SampleLevel(texel_uv(index - TEXELS), 0.0);
    } else if (index < 3u * TEXELS) {
        color = sampled_texture.SampleLevel(separate_sampler, texel_uv(index - 2u * TEXELS), 0.0);
    } else if (index == 48u) {
        color = combined_repeat.SampleLevel(float2(-0.125, 0.125), 0.0);
    } else if (index == 49u) {
        color = combined_clamp.SampleLevel(float2(-0.125, 0.125), 0.0);
    } else if (index == 50u) {
        color = combined_border.SampleLevel(float2(-0.125, 0.125), 0.0);
    } else if (index == 51u) {
        color = combined_repeat.SampleLevel(float2(1.125, 0.125), 0.0);
    } else if (index == 52u) {
        color = combined_linear.SampleLevel(float2(0.5, 0.5), 0.0);
    }
    output_buffer[index] = pack(color);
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

pub const DEPTH_SAMPLE: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] Sampler2D<float> combined_depth;
[[vk::binding(1, 1)]] SamplerState separate_sampler;
[[vk::binding(2, 1)]] Texture2D<float> sampled_depth;
[[vk::binding(3, 1)]] RWStructuredBuffer<uint> output_buffer;

[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    int2 texel = int2(id.xy);
    float2 uv = (float2(texel) + 0.5) / 4.0;
    uint index = uint(texel.y) * 4u + uint(texel.x);
    output_buffer[index * 2u] = asuint(combined_depth.SampleLevel(uv, 0.0));
    output_buffer[index * 2u + 1u] = asuint(sampled_depth.SampleLevel(separate_sampler, uv, 0.0));
}
";

pub const DESCRIPTOR_GAP: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] StructuredBuffer<uint> input_buffer;
[[vk::binding(2, 1)]] RWStructuredBuffer<uint> output_buffer;

[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    output_buffer[id.x] = input_buffer[id.x] * 2u + 1u;
}
";
