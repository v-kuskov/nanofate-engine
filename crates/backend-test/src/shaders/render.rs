pub const FULLSCREEN_TRIANGLE_VERTEX: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
void main() {
    vec2 corner = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
";

pub const CLEAR_COLOR_FRAGMENT: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) out vec4 color;
void main() {
    color = vec4(0.2, 0.4, 0.6, 1.0);
}
";

pub const FULLSCREEN_TRIANGLE_POINT_VERTEX: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
void main() {
    vec2 corner = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    gl_PointSize = 1.0;
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
";

pub const QUADRANT_FRAGMENT: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) out vec4 color;
void main() {
    vec2 quadrant = step(vec2(32.0), gl_FragCoord.xy);
    color = vec4(0.2 + 0.6 * quadrant.x, 0.4 + 0.4 * quadrant.y, 0.6 - 0.4 * quadrant.x, 1.0);
}
";

pub const INSTANCE_VERTEX: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) out flat uint instance;
void main() {
    instance = uint(gl_InstanceIndex);
    vec2 corner = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
";

pub const INSTANCE_HALVES_FRAGMENT: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) in flat uint instance;
layout(location = 0) out vec4 color;
void main() {
    if (instance == 0u && gl_FragCoord.x >= 32.0) {
        discard;
    }
    if (instance != 0u && gl_FragCoord.x < 32.0) {
        discard;
    }
    color = instance == 0u ? vec4(0.8, 0.0, 0.0, 1.0) : vec4(0.0, 0.0, 0.8, 1.0);
}
";

pub const INSTANCE_STRIPES_FRAGMENT: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) in flat uint instance;
layout(location = 0) out vec4 color;
void main() {
    if (instance != 0u) {
        color = vec4(1.0, 0.0, 1.0, 1.0);
        return;
    }
    vec4 bands[4] = vec4[4](
        vec4(1.0, 0.0, 0.0, 1.0),
        vec4(0.0, 1.0, 0.0, 1.0),
        vec4(0.0, 0.0, 1.0, 1.0),
        vec4(1.0, 1.0, 0.0, 1.0)
    );
    color = bands[uint(gl_FragCoord.y) / 16u];
}
";

pub const TWO_ATTACHMENTS_FRAGMENT: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) out vec4 first;
layout(location = 1) out vec4 second;
void main() {
    first = vec4(1.0, 0.0, 0.0, 1.0);
    second = vec4(0.0, 1.0, 0.0, 1.0);
}
";

pub const INDEXED_POSITIONS_VERTEX: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(set = 1, binding = 0) readonly buffer Positions {
    vec2 positions[6];
} vertices;
void main() {
    gl_Position = vec4(vertices.positions[gl_VertexIndex], 0.0, 1.0);
}
";

/// The fullscreen triangle drawn at `depth`, so a Draw Call can place itself in the depth range.
#[must_use]
pub fn fullscreen_triangle_vertex_at(depth: f32) -> String {
    format!(
        r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
void main() {{
    vec2 corner = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    gl_Position = vec4(corner * 2.0 - 1.0, {depth:?}, 1.0);
}}
"
    )
}

/// A fragment shader writing `color` to every fragment it shades.
#[must_use]
pub fn solid_fragment(color: [f32; 4]) -> String {
    format!(
        r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) out vec4 color;
void main() {{
    color = vec4({:?}, {:?}, {:?}, {:?});
}}
",
        color[0], color[1], color[2], color[3]
    )
}
