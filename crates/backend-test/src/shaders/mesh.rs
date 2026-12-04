pub const TILE_MESH: &str = r"#version 460
#extension GL_EXT_mesh_shader : require
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
layout(triangles, max_vertices = 4, max_primitives = 2) out;
layout(location = 0) flat out uint tiles[];
void main() {
    uint tile_x = gl_WorkGroupID.x;
    uint tile_y = gl_WorkGroupID.y;
    float x0 = -1.0 + float(tile_x);
    float y0 = -1.0 + float(tile_y);
    float x1 = x0 + 1.0;
    float y1 = y0 + 1.0;
    gl_MeshVerticesEXT[0].gl_Position = vec4(x0, y0, 0.0, 1.0);
    gl_MeshVerticesEXT[1].gl_Position = vec4(x1, y0, 0.0, 1.0);
    gl_MeshVerticesEXT[2].gl_Position = vec4(x1, y1, 0.0, 1.0);
    gl_MeshVerticesEXT[3].gl_Position = vec4(x0, y1, 0.0, 1.0);
    uint tile = tile_y * 2u + tile_x;
    for (uint index = 0u; index < 4u; index++) {
        tiles[index] = tile;
    }
    gl_PrimitiveTriangleIndicesEXT[0] = uvec3(0u, 1u, 2u);
    gl_PrimitiveTriangleIndicesEXT[1] = uvec3(0u, 2u, 3u);
    SetMeshOutputsEXT(4u, 2u);
}
";

pub const CULL_TASK: &str = r"#version 460
#extension GL_EXT_mesh_shader : require
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main() {
    if (gl_WorkGroupID.x == 0u) {
        EmitMeshTasksEXT(1u, 1u, 1u);
    } else {
        EmitMeshTasksEXT(0u, 0u, 0u);
    }
}
";

pub const TILE_FRAGMENT: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) flat in uint tile;
layout(location = 0) out vec4 color;
void main() {
    if (tile == 0u) {
        color = vec4(1.0, 0.0, 0.0, 1.0);
    } else if (tile == 1u) {
        color = vec4(0.0, 1.0, 0.0, 1.0);
    } else if (tile == 2u) {
        color = vec4(0.0, 0.0, 1.0, 1.0);
    } else {
        color = vec4(1.0, 1.0, 1.0, 1.0);
    }
}
";
