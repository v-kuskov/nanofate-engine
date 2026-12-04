pub const FULLSCREEN_TRIANGLE_VERTEX: &str = r"#version 460
void main() {
    vec2 corner = vec2(float((gl_VertexIndex << 1) & 2), float(gl_VertexIndex & 2));
    gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}
";

pub const CLEAR_COLOR_FRAGMENT: &str = r"#version 460
layout(location = 0) out vec4 color;
void main() {
    color = vec4(0.2, 0.4, 0.6, 1.0);
}
";
