pub const WRITE_PATTERN: &str = r"#version 460
layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
layout(set = 1, binding = 0) buffer Output {
    uint values[];
} output_buffer;
void main() {
    uint index = gl_GlobalInvocationID.x;
    output_buffer.values[index] = index * 7u + 3u;
}
";
