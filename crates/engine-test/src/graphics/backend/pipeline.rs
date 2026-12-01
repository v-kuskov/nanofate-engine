use std::sync::Arc;

use backend::vk;

use ::backend::vulkan::{
    AttachmentLayoutDecl, ComputeShader, Device, FragmentShader, PipelineBlendDecl,
    RasterPipelineDecl, VertexShader,
};

static ONE_COLOR: [vk::Format; 1] = [vk::Format::R8G8B8A8_UNORM];
static TWO_COLOR: [vk::Format; 2] = [vk::Format::R8G8B8A8_UNORM, vk::Format::R16G16B16A16_SFLOAT];
static NO_COLOR: [vk::Format; 0] = [];

const DEPTH: vk::Format = vk::Format::D32_SFLOAT;

const VERTEX_GLSL: &str = r#"
#version 450
layout(set = 0, binding = 0) readonly buffer Vertices { vec4 v[]; } vertices;
void main() {
    gl_Position = vertices.v[gl_VertexIndex];
    gl_PointSize = 1.0;
}
"#;

const FRAGMENT_GLSL: &str = r#"
#version 450
layout(set = 0, binding = 1) uniform texture2D tex;
layout(set = 0, binding = 2) uniform sampler samp;
layout(location = 0) out vec4 out_color;
void main() {
    out_color = texture(sampler2D(tex, samp), vec2(0.5));
}
"#;

const COMPUTE_GLSL: &str = r#"
#version 450
layout(set = 0, binding = 0) buffer Data { uint v[]; } data;
layout(local_size_x = 8, local_size_y = 4, local_size_z = 1) in;
void main() {
    data.v[gl_GlobalInvocationID.x] = 0;
}
"#;

const BINDLESS_COMPUTE_GLSL: &str = r#"
#version 450
#extension GL_EXT_samplerless_texture_functions : require
layout(set = 0, binding = 0) buffer Data { uint v; } data;
layout(set = 0, binding = 1) uniform texture2D textures[];
layout(local_size_x = 8, local_size_y = 4, local_size_z = 1) in;
void main() {
    data.v = uint(textureSize(textures[0], 0).x);
}
"#;

pub(super) fn compile(source: &str, kind: shaderc::ShaderKind) -> Vec<u8> {
    let compiler = shaderc::Compiler::new().expect("shaderc compiler is available");
    compiler
        .compile_into_spirv(source, kind, "test.glsl", "main", None)
        .expect("shader compiles to SPIR-V")
        .as_binary_u8()
        .to_vec()
}

fn raster_configs() -> Vec<(&'static str, RasterPipelineDecl<'static>)> {
    let single = AttachmentLayoutDecl {
        color: &ONE_COLOR,
        depth: None,
    };
    let double = AttachmentLayoutDecl {
        color: &TWO_COLOR,
        depth: None,
    };
    let with_depth = AttachmentLayoutDecl {
        color: &ONE_COLOR,
        depth: Some(DEPTH),
    };
    let depth_only = AttachmentLayoutDecl {
        color: &NO_COLOR,
        depth: Some(DEPTH),
    };
    vec![
        ("opaque_single", RasterPipelineDecl::new(single)),
        (
            "alpha_blend_single",
            RasterPipelineDecl::new(single).alpha_blend(),
        ),
        (
            "additive_blend_single",
            RasterPipelineDecl::new(single).additive_blend(),
        ),
        (
            "premultiplied_blend_single",
            RasterPipelineDecl::new(single).premultiplied_blend(),
        ),
        (
            "custom_blend_single",
            RasterPipelineDecl::new(single)
                .blend(PipelineBlendDecl::blend(), PipelineBlendDecl::additive()),
        ),
        (
            "named_opaque_single",
            RasterPipelineDecl::new(single).name("named_pipeline"),
        ),
        ("cull_none", RasterPipelineDecl::new(single).cull_none()),
        ("cull_back", RasterPipelineDecl::new(single).cull_back()),
        (
            "cull_front",
            RasterPipelineDecl::new(single).cull(vk::CullModeFlags::FRONT),
        ),
        (
            "topology_lines",
            RasterPipelineDecl::new(single).topology(vk::PrimitiveTopology::LINE_LIST),
        ),
        (
            "topology_points",
            RasterPipelineDecl::new(single).topology(vk::PrimitiveTopology::POINT_LIST),
        ),
        (
            "topology_strip",
            RasterPipelineDecl::new(single).topology(vk::PrimitiveTopology::TRIANGLE_STRIP),
        ),
        (
            "alpha_blend_double",
            RasterPipelineDecl::new(double).alpha_blend(),
        ),
        (
            "depth_test_write",
            RasterPipelineDecl::new(with_depth)
                .depth_test(Some(vk::CompareOp::LESS))
                .depth_write(true),
        ),
        (
            "depth_test_no_write",
            RasterPipelineDecl::new(with_depth)
                .depth_test(Some(vk::CompareOp::GREATER))
                .depth_write(false),
        ),
        (
            "depth_no_test_write",
            RasterPipelineDecl::new(with_depth).depth_write(true),
        ),
        (
            "depth_disabled",
            RasterPipelineDecl::new(with_depth)
                .depth_test(Some(vk::CompareOp::ALWAYS))
                .depth_write(false)
                .alpha_blend(),
        ),
        (
            "depth_only",
            RasterPipelineDecl::new(depth_only)
                .depth_test(Some(vk::CompareOp::LESS))
                .name("depth_only"),
        ),
    ]
}

pub fn compute_pipeline_create(device: &Arc<Device>) {
    let compute = compile(COMPUTE_GLSL, shaderc::ShaderKind::Compute);
    let shader = ComputeShader::new(&compute);
    let pipeline = device
        .create_compute_pipeline(shader)
        .unwrap_or_else(|error| panic!("compute: {error}"));
    assert_eq!(pipeline.group_size(), [8, 4, 1], "compute group size");
}

pub fn compute_pipeline_bindless(device: &Arc<Device>) {
    let compute = compile(BINDLESS_COMPUTE_GLSL, shaderc::ShaderKind::Compute);
    let shader = ComputeShader::new(&compute);
    let pipeline = device
        .create_compute_pipeline(shader)
        .unwrap_or_else(|error| panic!("bindless compute: {error}"));
    assert_eq!(pipeline.group_size(), [8, 4, 1], "bindless group size");
}

pub fn raster_pipeline_config_matrix(device: &Arc<Device>) {
    let vertex = compile(VERTEX_GLSL, shaderc::ShaderKind::Vertex);
    let fragment = compile(FRAGMENT_GLSL, shaderc::ShaderKind::Fragment);
    for (name, decl) in raster_configs() {
        let vertex_shader = VertexShader::new(&vertex);
        let fragment_shader = FragmentShader::new(&fragment);
        drop(
            device
                .create_graphics_pipeline(vertex_shader, fragment_shader, decl)
                .unwrap_or_else(|error| panic!("{name}: {error}")),
        );
    }
}
