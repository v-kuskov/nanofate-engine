// SPDX-License-Identifier: GPL-3.0-or-later

//! Slang the mesh and task tests compile.

pub const TILE_MESH: &str = r#"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

struct Vertex {
    float4 position : SV_Position;
    [[vk::location(0)]] uint tile;
};

[outputtopology("triangle")]
[numthreads(1, 1, 1)]
void main(uint3 group : SV_GroupID,
          out vertices Vertex vertices[4],
          out indices uint3 triangles[2]) {
    SetMeshOutputCounts(4, 2);
    float x0 = -1.0 + float(group.x);
    float y0 = -1.0 + float(group.y);
    float x1 = x0 + 1.0;
    float y1 = y0 + 1.0;
    vertices[0].position = float4(x0, y0, 0.0, 1.0);
    vertices[1].position = float4(x1, y0, 0.0, 1.0);
    vertices[2].position = float4(x1, y1, 0.0, 1.0);
    vertices[3].position = float4(x0, y1, 0.0, 1.0);
    uint tile = group.y * 2u + group.x;
    for (uint index = 0u; index < 4u; index++) {
        vertices[index].tile = tile;
    }
    triangles[0] = uint3(0u, 1u, 2u);
    triangles[1] = uint3(0u, 2u, 3u);
}
"#;

pub const CULL_TASK: &str = r#"struct Payload {
    float unused;
};

[[vk::binding(0, 0)]] Texture2D<float4> textures[];

[numthreads(1, 1, 1)]
void main(uint3 group : SV_GroupID) {
    Payload payload;
    payload.unused = 0.0;
    uint workgroups = group.x == 0u ? 1u : 0u;
    DispatchMesh(workgroups, workgroups, workgroups, payload);
}
"#;

pub const TILE_FRAGMENT: &str = r#"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

float4 main([[vk::location(0)]] nointerpolation uint tile : TILE0) : SV_Target {
    if (tile == 0u) {
        return float4(1.0, 0.0, 0.0, 1.0);
    } else if (tile == 1u) {
        return float4(0.0, 1.0, 0.0, 1.0);
    } else if (tile == 2u) {
        return float4(0.0, 0.0, 1.0, 1.0);
    }
    return float4(1.0, 1.0, 1.0, 1.0);
}
"#;
