pub const FETCH_TEXELS: &str = r"#version 460
#extension GL_EXT_samplerless_texture_functions : require
layout(set = 0, binding = 0) uniform utexture2D textures[];
layout(local_size_x = 4, local_size_y = 4, local_size_z = 1) in;
layout(set = 1, binding = 0) buffer Output {
    uvec4 values[];
} output_buffer;
void main() {
    ivec2 coord = ivec2(gl_GlobalInvocationID.xy);
    output_buffer.values[coord.y * 4 + coord.x] = texelFetch(textures[0], coord, 0);
}
";
