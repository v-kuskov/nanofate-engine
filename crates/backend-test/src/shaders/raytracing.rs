// SPDX-License-Identifier: GPL-3.0-or-later

//! Slang the ray tracing tests compile.

pub const TRACE_RAYGEN: &str = r#"struct Payload {
    uint value;
};

[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] RWTexture2D<float4> output_image;
[[vk::binding(1, 1)]] RaytracingAccelerationStructure top_level;

[shader("raygeneration")]
void main() {
    float2 uv = (float2(DispatchRaysIndex().xy) + float2(0.5)) / float2(DispatchRaysDimensions().xy);
    float3 origin = float3(uv * 2.0 - 1.0, -1.0);
    Payload payload;
    payload.value = 0u;
    RayDesc ray;
    ray.Origin = origin;
    ray.TMin = 0.0;
    ray.Direction = float3(0.0, 0.0, 1.0);
    ray.TMax = 10000.0;
    TraceRay(top_level, RAY_FLAG_NONE, 0xff, 0, 0, 0, ray, payload);
}
"#;

pub const TRACE_MISS: &str = r#"struct Payload {
    uint value;
};

[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] RWTexture2D<float4> output_image;

[shader("miss")]
void main(inout Payload payload) {
    payload.value = 0u;
    output_image[int2(DispatchRaysIndex().xy)] = float4(0.0, 0.0, 1.0, 1.0);
}
"#;

pub const TRACE_CLOSEST_HIT: &str = r#"struct Payload {
    uint value;
};

[[vk::binding(0, 0)]] Texture2D<float4> textures[];
[[vk::binding(0, 1)]] RWTexture2D<float4> output_image;

[shader("closesthit")]
void main(inout Payload payload) {
    payload.value = 1u;
    output_image[int2(DispatchRaysIndex().xy)] = float4(1.0, 1.0, 0.0, 1.0);
}
"#;
