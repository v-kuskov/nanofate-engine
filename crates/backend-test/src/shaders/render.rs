// SPDX-License-Identifier: GPL-3.0-or-later

//! Slang the render tests compile.

pub const FULLSCREEN_TRIANGLE_VERTEX: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

float4 main(uint vertex_index : SV_VertexID) : SV_Position {
    float2 corner = float2(float((vertex_index << 1) & 2), float(vertex_index & 2));
    return float4(corner * 2.0 - 1.0, 0.0, 1.0);
}
";

pub const CLEAR_COLOR_FRAGMENT: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

float4 main() : SV_Target {
    return float4(0.2, 0.4, 0.6, 1.0);
}
";

pub const FULLSCREEN_TRIANGLE_POINT_VERTEX: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

struct Output {
    float4 position : SV_Position;
    float point_size : SV_PointSize;
};

Output main(uint vertex_index : SV_VertexID) {
    float2 corner = float2(float((vertex_index << 1) & 2), float(vertex_index & 2));
    Output output;
    output.position = float4(corner * 2.0 - 1.0, 0.0, 1.0);
    output.point_size = 1.0;
    return output;
}
";

pub const QUADRANT_FRAGMENT: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

float4 main(float4 position : SV_Position) : SV_Target {
    float2 quadrant = float2(position.x >= 32.0 ? 1.0 : 0.0, position.y >= 32.0 ? 1.0 : 0.0);
    return float4(0.2 + 0.6 * quadrant.x, 0.4 + 0.4 * quadrant.y, 0.6 - 0.4 * quadrant.x, 1.0);
}
";

pub const INSTANCE_VERTEX: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

struct Output {
    float4 position : SV_Position;
    nointerpolation uint instance : INSTANCE0;
};

Output main(uint vertex_index : SV_VertexID, uint instance_index : SV_InstanceID) {
    Output output;
    output.instance = instance_index;
    float2 corner = float2(float((vertex_index << 1) & 2), float(vertex_index & 2));
    output.position = float4(corner * 2.0 - 1.0, 0.0, 1.0);
    return output;
}
";

pub const INSTANCE_HALVES_FRAGMENT: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

float4 main(float4 position : SV_Position, nointerpolation uint instance : INSTANCE0) : SV_Target {
    if (instance == 0u && position.x >= 32.0) {
        discard;
    }
    if (instance != 0u && position.x < 32.0) {
        discard;
    }
    return instance == 0u ? float4(0.8, 0.0, 0.0, 1.0) : float4(0.0, 0.0, 0.8, 1.0);
}
";

pub const INSTANCE_STRIPES_FRAGMENT: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

float4 main(float4 position : SV_Position, nointerpolation uint instance : INSTANCE0) : SV_Target {
    if (instance != 0u) {
        return float4(1.0, 0.0, 1.0, 1.0);
    }
    float4 bands[4] = {
        float4(1.0, 0.0, 0.0, 1.0),
        float4(0.0, 1.0, 0.0, 1.0),
        float4(0.0, 0.0, 1.0, 1.0),
        float4(1.0, 1.0, 0.0, 1.0),
    };
    return bands[uint(position.y) / 16u];
}
";

pub const TWO_ATTACHMENTS_FRAGMENT: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

struct Output {
    float4 first : SV_Target0;
    float4 second : SV_Target1;
};

Output main() {
    Output output;
    output.first = float4(1.0, 0.0, 0.0, 1.0);
    output.second = float4(0.0, 1.0, 0.0, 1.0);
    return output;
}
";

pub const INDEXED_POSITIONS_VERTEX: &str = r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] StructuredBuffer<float2> vertices;

float4 main(uint vertex_index : SV_VertexID) : SV_Position {
    return float4(vertices[vertex_index], 0.0, 1.0);
}
";

/// The fullscreen triangle drawn at `depth`, so a Draw Call can place itself in the depth range.
#[must_use]
pub fn fullscreen_triangle_vertex_at(depth: f32) -> String {
    format!(
        r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

float4 main(uint vertex_index : SV_VertexID) : SV_Position {{
    float2 corner = float2(float((vertex_index << 1) & 2), float(vertex_index & 2));
    return float4(corner * 2.0 - 1.0, {depth:?}, 1.0);
}}
"
    )
}

/// A fragment shader writing `color` to every fragment it shades.
#[must_use]
pub fn solid_fragment(color: [f32; 4]) -> String {
    format!(
        r"[[vk::binding(0, 0)]] Texture2D<float4> textures[];

float4 main() : SV_Target {{
    return float4({:?}, {:?}, {:?}, {:?});
}}
",
        color[0], color[1], color[2], color[3]
    )
}
