// SPDX-License-Identifier: GPL-3.0-or-later

//! Slang the texture tests compile.

pub const FETCH_TEXELS: &str = r"[[vk::binding(0, 0)]] Texture2D<uint4> textures[];
[[vk::binding(0, 1)]] RWStructuredBuffer<uint4> output_buffer;

[numthreads(4, 4, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    int2 coord = int2(id.xy);
    output_buffer[coord.y * 4 + coord.x] = textures[0].Load(int3(coord, 0));
}
";
