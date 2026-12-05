pub const WRITE_PATTERN: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
layout(set = 1, binding = 0) buffer Output {
    uint values[];
} output_buffer;
void main() {
    uint index = gl_GlobalInvocationID.x;
    output_buffer.values[index] = index * 7u + 3u;
}
";

pub const SINGLE_INVOCATION: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
layout(set = 1, binding = 0) buffer Output {
    uint values[];
} output_buffer;
void main() {
    output_buffer.values[0] = 1u;
}
";

pub const UNIFORM_PARAMS: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
layout(set = 1, binding = 0) uniform Params {
    uint base;
    uint scale;
} params;
layout(set = 1, binding = 1) buffer Output {
    uint values[];
} output_buffer;
void main() {
    uint index = gl_GlobalInvocationID.x;
    output_buffer.values[index] = params.base + index * params.scale;
}
";

pub const SAMPLED_IMAGE: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
layout(set = 1, binding = 0) uniform sampler2D combined_nearest;
layout(set = 1, binding = 1) uniform sampler2D combined_linear;
layout(set = 1, binding = 2) uniform sampler2D combined_repeat;
layout(set = 1, binding = 3) uniform sampler2D combined_clamp;
layout(set = 1, binding = 4) uniform sampler2D combined_border;
layout(set = 1, binding = 5) uniform sampler separate_sampler;
layout(set = 1, binding = 6) uniform texture2D sampled_texture;
layout(set = 1, binding = 7) buffer Output {
    uint values[];
} output_buffer;

const uint TEXELS = 16u;
const uint SIDE = 4u;

vec2 texel_uv(uint index) {
    return (vec2(float(index % SIDE), float(index / SIDE)) + 0.5) / float(SIDE);
}

uint pack(vec4 color) {
    uvec4 bytes = uvec4(round(color * 255.0));
    return bytes.r | (bytes.g << 8) | (bytes.b << 16) | (bytes.a << 24);
}

void main() {
    uint index = gl_GlobalInvocationID.x;
    vec4 color = vec4(0.0);
    if (index < TEXELS) {
        color = texture(combined_nearest, texel_uv(index));
    } else if (index < 2u * TEXELS) {
        color = texture(combined_linear, texel_uv(index - TEXELS));
    } else if (index < 3u * TEXELS) {
        color = texture(
            sampler2D(sampled_texture, separate_sampler),
            texel_uv(index - 2u * TEXELS));
    } else if (index == 48u) {
        color = texture(combined_repeat, vec2(-0.125, 0.125));
    } else if (index == 49u) {
        color = texture(combined_clamp, vec2(-0.125, 0.125));
    } else if (index == 50u) {
        color = texture(combined_border, vec2(-0.125, 0.125));
    } else if (index == 51u) {
        color = texture(combined_repeat, vec2(1.125, 0.125));
    } else if (index == 52u) {
        color = texture(combined_linear, vec2(0.5, 0.5));
    }
    output_buffer.values[index] = pack(color);
}
";

pub const STORAGE_IMAGE_WRITE: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 4, local_size_y = 4, local_size_z = 1) in;
layout(set = 1, binding = 0, rgba8) uniform image2D target;
void main() {
    ivec2 texel = ivec2(gl_GlobalInvocationID.xy);
    vec4 color = vec4(
        40.0 + 50.0 * float(texel.x),
        200.0 - 40.0 * float(texel.y),
        60.0 + 30.0 * float(texel.y),
        255.0 - 40.0 * float(texel.y)
    ) / 255.0;
    imageStore(target, texel, color);
}
";

pub const DEPTH_SAMPLE: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
layout(set = 1, binding = 0) uniform sampler2D combined_depth;
layout(set = 1, binding = 1) uniform sampler separate_sampler;
layout(set = 1, binding = 2) uniform texture2D sampled_depth;
layout(set = 1, binding = 3) buffer Output {
    uint values[];
} output_buffer;

void main() {
    ivec2 texel = ivec2(gl_GlobalInvocationID.xy);
    vec2 uv = (vec2(texel) + 0.5) / 4.0;
    uint index = uint(texel.y) * 4u + uint(texel.x);
    output_buffer.values[index * 2u] = floatBitsToUint(texture(combined_depth, uv).r);
    output_buffer.values[index * 2u + 1u] = floatBitsToUint(
        texture(sampler2D(sampled_depth, separate_sampler), uv).r);
}
";

pub const DESCRIPTOR_GAP: &str = r"#version 460
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
layout(set = 1, binding = 0) buffer Input {
    uint values[];
} input_buffer;
layout(set = 1, binding = 2) buffer Output {
    uint values[];
} output_buffer;
void main() {
    uint index = gl_GlobalInvocationID.x;
    output_buffer.values[index] = input_buffer.values[index] * 2u + 1u;
}
";
