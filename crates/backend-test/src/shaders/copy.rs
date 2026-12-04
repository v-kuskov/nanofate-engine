//! GLSL the copy and barrier tests compile.

pub const SAMPLE_TO_BUFFER: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;
layout(set = 1, binding = 0) uniform sampler2D source_image;
layout(set = 1, binding = 1) buffer Output {
    uint values[];
} output_buffer;
void main() {
    ivec2 coord = ivec2(gl_GlobalInvocationID.xy);
    vec4 texel = texelFetch(source_image, coord, 0);
    output_buffer.values[coord.y * 8 + coord.x] = packUnorm4x8(texel);
}
";

pub const SAMPLE_TO_IMAGE: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;
layout(set = 1, binding = 0) uniform sampler2D source_image;
layout(set = 1, binding = 1, rgba8) uniform image2D target_image;
void main() {
    ivec2 coord = ivec2(gl_GlobalInvocationID.xy);
    imageStore(target_image, coord, texelFetch(source_image, coord, 0));
}
";

pub const WRITE_PATTERN: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
layout(set = 1, binding = 0) buffer Data {
    uint values[];
} data_buffer;
void main() {
    uint index = gl_GlobalInvocationID.x;
    data_buffer.values[index] = index * 3u + 1u;
}
";

pub const TRANSFORM_PATTERN: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
layout(set = 1, binding = 0) buffer Data {
    uint values[];
} data_buffer;
layout(set = 1, binding = 1) buffer Result {
    uint values[];
} result_buffer;
void main() {
    uint index = gl_GlobalInvocationID.x;
    result_buffer.values[index] = data_buffer.values[index] * 2u + 7u;
}
";
