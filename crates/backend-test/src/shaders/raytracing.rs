pub const TRACE_RAYGEN: &str = r"#version 460
#extension GL_EXT_ray_tracing : require
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(set = 1, binding = 0, rgba8) uniform image2D output_image;
layout(set = 1, binding = 1) uniform accelerationStructureEXT top_level;
layout(location = 0) rayPayloadEXT uint payload;
void main() {
    vec2 uv = (vec2(gl_LaunchIDEXT.xy) + vec2(0.5)) / vec2(gl_LaunchSizeEXT.xy);
    vec3 origin = vec3(uv * 2.0 - 1.0, -1.0);
    payload = 0u;
    traceRayEXT(top_level, gl_RayFlagsOpaqueEXT, 0xff, 0, 0, 0, origin, 0.0, vec3(0.0, 0.0, 1.0), 10000.0, 0);
}
";

pub const TRACE_MISS: &str = r"#version 460
#extension GL_EXT_ray_tracing : require
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(set = 1, binding = 0, rgba8) uniform image2D output_image;
layout(location = 0) rayPayloadInEXT uint payload;
void main() {
    payload = 0u;
    imageStore(output_image, ivec2(gl_LaunchIDEXT.xy), vec4(0.0, 0.0, 1.0, 1.0));
}
";

pub const TRACE_CLOSEST_HIT: &str = r"#version 460
#extension GL_EXT_ray_tracing : require
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(set = 1, binding = 0, rgba8) uniform image2D output_image;
layout(location = 0) rayPayloadInEXT uint payload;
void main() {
    payload = 1u;
    imageStore(output_image, ivec2(gl_LaunchIDEXT.xy), vec4(1.0, 1.0, 0.0, 1.0));
}
";

pub const INTERSECTION: &str = r"#version 460
#extension GL_EXT_ray_tracing : require
layout(set = 0, binding = 0) uniform texture2D textures[];
void main() {
    reportIntersectionEXT(1.0, 0u);
}
";

pub const DESCRIPTOR_RAYGEN: &str = r"#version 460
#extension GL_EXT_ray_tracing : require
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(set = 1, binding = 0, rgba8) uniform image2D output_image;
layout(set = 1, binding = 1) uniform sampler plain_sampler;
layout(set = 1, binding = 2) uniform texture2D sampled_texture;
layout(set = 1, binding = 3) uniform accelerationStructureEXT top_level;
layout(set = 1, binding = 4) uniform Uniforms { uint enabled; } uniforms;
layout(set = 1, binding = 5) buffer Values { uint value; } values;
layout(location = 0) rayPayloadEXT uint payload;
void main() {
    vec4 texel = texture(sampler2D(sampled_texture, plain_sampler), vec2(0.5, 0.5));
    uint flags = 0u;
    if (texel.r > 0.5) {
        flags |= 1u;
    }
    if (uniforms.enabled == 1u) {
        flags |= 2u;
    }
    if (values.value == 7u) {
        flags |= 4u;
    }
    vec2 uv = (vec2(gl_LaunchIDEXT.xy) + vec2(0.5)) / vec2(gl_LaunchSizeEXT.xy);
    vec3 origin = vec3(uv * 2.0 - 1.0, -1.0);
    payload = 0u;
    traceRayEXT(top_level, gl_RayFlagsOpaqueEXT, 0xff, 0, 0, 0, origin, 0.0, vec3(0.0, 0.0, 1.0), 10000.0, 0);
    if (payload == 1u) {
        flags |= 8u;
    }
    vec4 color = flags == 15u ? vec4(1.0, 1.0, 1.0, 1.0) : vec4(1.0, 0.0, 0.0, 1.0);
    imageStore(output_image, ivec2(gl_LaunchIDEXT.xy), color);
}
";

pub const DESCRIPTOR_MISS: &str = r"#version 460
#extension GL_EXT_ray_tracing : require
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) rayPayloadInEXT uint payload;
void main() {
    payload = 0u;
}
";

pub const DESCRIPTOR_CLOSEST_HIT: &str = r"#version 460
#extension GL_EXT_ray_tracing : require
layout(set = 0, binding = 0) uniform texture2D textures[];
layout(location = 0) rayPayloadInEXT uint payload;
void main() {
    payload = 1u;
}
";
