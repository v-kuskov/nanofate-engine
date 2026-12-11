// SPDX-License-Identifier: GPL-3.0-or-later

use crate::shaders::Stage;
use backend::{
    Attachment, AttachmentFormatsDecl, BackendError, Barrier, BlendFactor, BlendOp, BufferCopy,
    BufferDecl, BufferHandle, BufferSlice, CompareOp, CullMode, Descriptor, Draw, Format,
    FragmentShader, GraphicsPipelineHandle, ImageAccess, ImageAspect, ImageDecl, ImageHandle,
    ImageSize, PipelineBlendDecl, RasterPipelineDecl, Scissor, Topology, VertexShader, Viewport,
};

use crate::{context::Ctx, gold, shaders, tests::expect_panic};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 64;
const CLEAR: [f32; 4] = [0.2, 0.4, 0.6, 1.0];
const TRIANGLE: Draw = Draw {
    vertex_count: 3,
    instance_count: 1,
    first_vertex: 0,
    first_instance: 0,
};

struct Program {
    vertex: Vec<u8>,
    fragment: Vec<u8>,
}

impl Program {
    fn new(vertex: &str, fragment: &str) -> Self {
        Self {
            vertex: shaders::compile(vertex, Stage::Vertex, "render_vertex"),
            fragment: shaders::compile(fragment, Stage::Fragment, "render_fragment"),
        }
    }

    fn pipeline(&self, context: &Ctx<'_>, decl: RasterPipelineDecl<'_>) -> GraphicsPipelineHandle {
        context
            .device
            .create_graphics_pipeline(
                VertexShader::new(&self.vertex),
                FragmentShader::new(&self.fragment),
                decl,
            )
            .expect("the raster Pipeline is created from the compiled shaders")
    }
}

fn color_only(color: &[Format]) -> RasterPipelineDecl<'_> {
    RasterPipelineDecl::new(AttachmentFormatsDecl { color, depth: None })
        .cull_none()
        .depth_test(None)
        .depth_write(false)
}

fn depth_tested(color: &[Format]) -> RasterPipelineDecl<'_> {
    RasterPipelineDecl::new(AttachmentFormatsDecl {
        color,
        depth: Some(Format::Depth32Float),
    })
    .cull_none()
    .depth_test(Some(CompareOp::Less))
    .depth_write(true)
}

fn color_target(context: &Ctx<'_>, name: &str) -> ImageHandle {
    context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(WIDTH, HEIGHT))
                .color_attachment()
                .transfer_src()
                .name(name),
        )
        .expect("the color render target is created")
}

fn depth_target(context: &Ctx<'_>, name: &str) -> ImageHandle {
    context
        .device
        .create_image(
            ImageDecl::new(Format::Depth32Float, ImageSize::image2d(WIDTH, HEIGHT))
                .depth_attachment()
                .name(name),
        )
        .expect("the depth render target is created")
}

fn render_once(
    context: &Ctx<'_>,
    image: ImageHandle,
    pipeline: GraphicsPipelineHandle,
    descriptors: &[Descriptor],
    draws: &[Draw],
    clear: [f32; 4],
) {
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ColorAttachmentWrite,
            )])
            .expect("the render target reaches the color attachment layout");
        let mut pass = command_buffer
            .render(&[Attachment::color(image).clear_color(clear)], None)
            .expect("the Render Pass opens over the color Attachment");
        {
            let bound = pass
                .bind(pipeline, descriptors)
                .expect("the raster Pipeline binds");
            bound.draw(draws);
        }
        pass.end();
    });
}

fn verify(context: &Ctx<'_>, name: &str, image: ImageHandle, tolerance: u8) {
    let pixels = context.read_back(image, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
    gold::assert_matches_gold(name, WIDTH, HEIGHT, &pixels, tolerance);
}

fn draw_indirect_command(
    vertex_count: u32,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
) -> [u8; 16] {
    let mut bytes = [0u8; 16];
    for (index, value) in [vertex_count, instance_count, first_vertex, first_instance]
        .into_iter()
        .enumerate()
    {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn indirect_buffer(context: &Ctx<'_>, bytes: &[u8]) -> BufferHandle {
    let source = context.upload(bytes);
    let target = context
        .device
        .create_buffer(
            BufferDecl::device(bytes.len() as u32)
                .indirect()
                .transfer_dst(),
        )
        .expect("the indirect Buffer is created");
    context.run(|command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(
                source,
                target,
                &[BufferCopy {
                    src_offset: 0,
                    dst_offset: 0,
                    size: bytes.len() as u64,
                }],
            )
            .expect("the indirect arguments copy into the device Buffer");
    });
    context.device.destroy_buffer(source);
    target
}

pub fn raster_pipeline_decl_matrix(context: &Ctx<'_>) {
    let single = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        shaders::render::CLEAR_COLOR_FRAGMENT,
    );
    let double = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        shaders::render::TWO_ATTACHMENTS_FRAGMENT,
    );
    let points = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_POINT_VERTEX,
        shaders::render::CLEAR_COLOR_FRAGMENT,
    );
    let unorm = [Format::R8G8B8A8Unorm];
    let srgb = [Format::R8G8B8A8Srgb];
    let half = [Format::R16G16B16A16Sfloat];
    let single_float = [Format::R32Sfloat];
    let pair = [Format::R8G8B8A8Unorm, Format::R16G16B16A16Sfloat];

    for topology in [
        Topology::PointList,
        Topology::LineList,
        Topology::LineStrip,
        Topology::TriangleList,
        Topology::TriangleStrip,
        Topology::TriangleFan,
    ] {
        let program = if topology == Topology::PointList {
            &points
        } else {
            &single
        };
        let pipeline = program.pipeline(context, color_only(&unorm).topology(topology));
        context.device.destroy_graphics_pipeline(pipeline);
    }
    for cull in [CullMode::None, CullMode::Front, CullMode::Back] {
        let pipeline = single.pipeline(context, color_only(&unorm).cull(cull));
        context.device.destroy_graphics_pipeline(pipeline);
    }
    for compare in [
        CompareOp::Never,
        CompareOp::Less,
        CompareOp::Equal,
        CompareOp::LessOrEqual,
        CompareOp::Greater,
        CompareOp::NotEqual,
        CompareOp::GreaterOrEqual,
        CompareOp::Always,
    ] {
        for write in [true, false] {
            let pipeline = single.pipeline(
                context,
                depth_tested(&unorm)
                    .depth_test(Some(compare))
                    .depth_write(write),
            );
            context.device.destroy_graphics_pipeline(pipeline);
        }
    }
    for factor in [
        BlendFactor::Zero,
        BlendFactor::One,
        BlendFactor::SrcAlpha,
        BlendFactor::OneMinusSrcAlpha,
        BlendFactor::DstAlpha,
        BlendFactor::OneMinusDstAlpha,
        BlendFactor::SrcColor,
        BlendFactor::OneMinusSrcColor,
        BlendFactor::DstColor,
        BlendFactor::OneMinusDstColor,
        BlendFactor::SrcAlphaSaturate,
    ] {
        let blend = PipelineBlendDecl::new(factor, factor, BlendOp::Add);
        let pipeline = single.pipeline(context, color_only(&unorm).blend(blend, blend));
        context.device.destroy_graphics_pipeline(pipeline);
    }
    for op in [
        BlendOp::Add,
        BlendOp::Subtract,
        BlendOp::ReverseSubtract,
        BlendOp::Min,
        BlendOp::Max,
    ] {
        let blend = PipelineBlendDecl::new(BlendFactor::One, BlendFactor::Zero, op);
        let pipeline = single.pipeline(
            context,
            color_only(&unorm).blend(blend, PipelineBlendDecl::additive()),
        );
        context.device.destroy_graphics_pipeline(pipeline);
    }
    for blend in [
        PipelineBlendDecl::blend(),
        PipelineBlendDecl::additive(),
        PipelineBlendDecl::premultiplied(),
    ] {
        let pipeline = single.pipeline(context, color_only(&unorm).blend(blend, blend));
        context.device.destroy_graphics_pipeline(pipeline);
    }
    for color in [&unorm[..], &srgb[..], &half[..], &single_float[..]] {
        let pipeline = single.pipeline(
            context,
            color_only(color).name("raster_pipeline_config_matrix"),
        );
        context.device.destroy_graphics_pipeline(pipeline);
    }
    let unnamed = single.pipeline(context, color_only(&unorm));
    context.device.destroy_graphics_pipeline(unnamed);
    let two_attachments = double.pipeline(context, color_only(&pair));
    context.device.destroy_graphics_pipeline(two_attachments);
    context.pump();
}

pub fn raster_pipeline_decl_panics(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        shaders::render::CLEAR_COLOR_FRAGMENT,
    );
    let unorm = [Format::R8G8B8A8Unorm];

    expect_panic(
        "a Pipeline declared with no color and no depth format",
        "pipeline requires at least one color or depth attachment format",
        || {
            program.pipeline(context, color_only(&[]).depth_test(None).depth_write(false));
        },
    );
    expect_panic(
        "a Pipeline declared with blend state and no color format",
        "blend state requires a color attachment format",
        || {
            program.pipeline(
                context,
                RasterPipelineDecl::new(AttachmentFormatsDecl {
                    color: &[],
                    depth: Some(Format::Depth32Float),
                })
                .cull_none()
                .depth_test(None)
                .depth_write(false)
                .blend(PipelineBlendDecl::additive(), PipelineBlendDecl::additive()),
            );
        },
    );
    expect_panic(
        "a Pipeline declared with a depth test and no depth format",
        "depth test requires a depth attachment format",
        || {
            program.pipeline(
                context,
                color_only(&unorm).depth_test(Some(CompareOp::Less)),
            );
        },
    );
    expect_panic(
        "a Pipeline declared with depth writes and no depth format",
        "depth write requires a depth attachment format",
        || {
            program.pipeline(context, color_only(&unorm).depth_write(true));
        },
    );
}

pub fn render_clear_color(context: &Ctx<'_>) {
    let vertex = shaders::compile(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        Stage::Vertex,
        "fullscreen_triangle_vertex",
    );
    let fragment = shaders::compile(
        shaders::render::CLEAR_COLOR_FRAGMENT,
        Stage::Fragment,
        "clear_color_fragment",
    );
    let formats = [Format::R8G8B8A8Unorm];
    let pipeline = context
        .device
        .create_graphics_pipeline(
            VertexShader::new(&vertex),
            FragmentShader::new(&fragment),
            RasterPipelineDecl::new(AttachmentFormatsDecl {
                color: &formats,
                depth: None,
            })
            .cull_none()
            .depth_test(None)
            .depth_write(false)
            .name("render_clear_color"),
        )
        .expect("the raster Pipeline is created");
    let image = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(WIDTH, HEIGHT))
                .color_attachment()
                .transfer_src()
                .name("render_clear_color"),
        )
        .expect("the render target is created");
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ColorAttachmentWrite,
            )])
            .expect("the render target reaches color-attachment layout");
        let pass = command_buffer
            .render(
                &[Attachment::color(image).clear_color([0.0, 0.0, 0.0, 1.0])],
                None,
            )
            .expect("the Render Pass opens");
        pass.viewport(Viewport::new(WIDTH as f32, HEIGHT as f32));
        pass.scissor(Scissor::new(WIDTH, HEIGHT));
        pass.end();
    });
    let cleared = context.read_back(image, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
    for (index, pixel) in cleared.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(
            pixel,
            &[0, 0, 0, 255],
            "a Render Pass that clears and draws nothing must leave the clear colour, and pixel {index} differs"
        );
    }
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::TransferRead,
                ImageAccess::ColorAttachmentReadWrite,
            )])
            .expect("the render target reaches color-attachment layout");
        let mut pass = command_buffer
            .render(&[Attachment::color(image).load()], None)
            .expect("the Render Pass opens");
        pass.viewport(Viewport::new(WIDTH as f32, HEIGHT as f32));
        pass.scissor(Scissor::new(WIDTH, HEIGHT));
        {
            let draws = pass.bind(pipeline, &[]).expect("the raster Pipeline binds");
            draws.draw(&[TRIANGLE]);
        }
        pass.end();
    });
    let pixels = context.read_back(image, ImageAccess::ColorAttachmentReadWrite, WIDTH, HEIGHT);
    gold::assert_matches_gold("render_clear_color", WIDTH, HEIGHT, &pixels, 0);
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_image(image);
}

pub fn render_fullscreen_triangle(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        shaders::render::QUADRANT_FRAGMENT,
    );
    let pipeline = program.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm]).name("render_fullscreen_triangle"),
    );
    let image = color_target(context, "render_fullscreen_triangle");
    render_once(
        context,
        image,
        pipeline,
        &[],
        &[TRIANGLE],
        [0.0, 0.0, 0.0, 1.0],
    );
    verify(context, "render_fullscreen_triangle", image, 0);
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_image(image);
}

pub fn render_viewport_and_scissor(context: &Ctx<'_>) {
    let red = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        &shaders::render::solid_fragment([1.0, 0.0, 0.0, 1.0]),
    );
    let green = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        &shaders::render::solid_fragment([0.0, 1.0, 0.0, 1.0]),
    );
    let red = red.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm]).name("render_viewport_and_scissor_red"),
    );
    let green = green.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm]).name("render_viewport_and_scissor_green"),
    );
    let image = color_target(context, "render_viewport_and_scissor");
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ColorAttachmentWrite,
            )])
            .expect("the render target reaches the color attachment layout");
        let mut pass = command_buffer
            .render(
                &[Attachment::color(image).clear_color([0.0, 0.0, 0.0, 1.0])],
                None,
            )
            .expect("the Render Pass opens");
        pass.viewport(Viewport::new(32.0, 32.0));
        pass.scissor(Scissor::new(WIDTH, HEIGHT));
        {
            let bound = pass.bind(red, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.viewport(Viewport::new(WIDTH as f32, HEIGHT as f32));
        pass.scissor(Scissor {
            x: 40,
            y: 40,
            width: 16,
            height: 16,
        });
        {
            let bound = pass.bind(green, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.end();
    });
    verify(context, "render_viewport_and_scissor", image, 0);
    context.device.destroy_graphics_pipeline(red);
    context.device.destroy_graphics_pipeline(green);
    context.device.destroy_image(image);
}

pub fn render_load_keeps_previous_contents(context: &Ctx<'_>) {
    let red = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        &shaders::render::solid_fragment([1.0, 0.0, 0.0, 1.0]),
    );
    let green = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        &shaders::render::solid_fragment([0.0, 1.0, 0.0, 1.0]),
    );
    let first = red.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm]).name("render_load_keeps_previous_contents_first"),
    );
    let second = green.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm]).name("render_load_keeps_previous_contents_second"),
    );
    let image = color_target(context, "render_load_keeps_previous_contents");
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ColorAttachmentWrite,
            )])
            .expect("the render target reaches the color attachment layout");
        let mut pass = command_buffer
            .render(&[Attachment::color(image).clear_color(CLEAR)], None)
            .expect("the first Render Pass opens");
        pass.viewport(Viewport::new(32.0, 32.0));
        {
            let bound = pass.bind(first, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.end();
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::ColorAttachmentWrite,
                ImageAccess::ColorAttachmentReadWrite,
            )])
            .expect("the first pass's writes are visible to the second pass");
        let mut pass = command_buffer
            .render(&[Attachment::color(image).load()], None)
            .expect("the second Render Pass opens");
        pass.viewport(Viewport {
            x: 32.0,
            y: 0.0,
            width: 32.0,
            height: 32.0,
            min_depth: 0.0,
            max_depth: 1.0,
        });
        {
            let bound = pass.bind(second, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.end();
    });
    let pixels = context.read_back(image, ImageAccess::ColorAttachmentReadWrite, WIDTH, HEIGHT);
    gold::assert_matches_gold(
        "render_load_keeps_previous_contents",
        WIDTH,
        HEIGHT,
        &pixels,
        0,
    );
    context.device.destroy_graphics_pipeline(first);
    context.device.destroy_graphics_pipeline(second);
    context.device.destroy_image(image);
}

pub fn render_depth_test_keeps_nearer(context: &Ctx<'_>) {
    let far = Program::new(
        &shaders::render::fullscreen_triangle_vertex_at(0.9),
        &shaders::render::solid_fragment([0.8, 0.2, 0.2, 1.0]),
    );
    let near = Program::new(
        &shaders::render::fullscreen_triangle_vertex_at(0.5),
        &shaders::render::solid_fragment([0.2, 0.8, 0.2, 1.0]),
    );
    let between = Program::new(
        &shaders::render::fullscreen_triangle_vertex_at(0.6),
        &shaders::render::solid_fragment([0.8, 0.8, 0.2, 1.0]),
    );
    let farther = Program::new(
        &shaders::render::fullscreen_triangle_vertex_at(0.95),
        &shaders::render::solid_fragment([0.2, 0.2, 0.8, 1.0]),
    );
    let unorm = [Format::R8G8B8A8Unorm];
    let far = far.pipeline(
        context,
        depth_tested(&unorm).name("render_depth_test_keeps_nearer_far"),
    );
    let near = near.pipeline(
        context,
        depth_tested(&unorm).name("render_depth_test_keeps_nearer_near"),
    );
    let between = between.pipeline(
        context,
        depth_tested(&unorm).name("render_depth_test_keeps_nearer_between"),
    );
    let farther = farther.pipeline(
        context,
        depth_tested(&unorm).name("render_depth_test_keeps_nearer_farther"),
    );
    let image = color_target(context, "render_depth_test_keeps_nearer");
    let depth = depth_target(context, "render_depth_test_keeps_nearer_depth");
    let left = Viewport {
        x: 0.0,
        y: 0.0,
        width: 32.0,
        height: HEIGHT as f32,
        min_depth: 0.0,
        max_depth: 1.0,
    };
    let right = Viewport {
        x: 32.0,
        y: 0.0,
        width: 32.0,
        height: HEIGHT as f32,
        min_depth: 0.0,
        max_depth: 1.0,
    };
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[
                Barrier::image(
                    image,
                    ImageAspect::Color,
                    ImageAccess::None,
                    ImageAccess::ColorAttachmentWrite,
                ),
                Barrier::image(
                    depth,
                    ImageAspect::Depth,
                    ImageAccess::None,
                    ImageAccess::DepthAttachmentWrite,
                ),
            ])
            .expect("both render targets reach their attachment layout");
        let mut pass = command_buffer
            .render(
                &[Attachment::color(image).clear_color([0.0, 0.0, 0.0, 1.0])],
                Some(Attachment::depth(depth).clear_depth(1.0)),
            )
            .expect("the Render Pass opens over a color and a depth Attachment");
        {
            let bound = pass.bind(far, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.viewport(left);
        {
            let bound = pass.bind(near, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        {
            let bound = pass.bind(between, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.viewport(right);
        {
            let bound = pass.bind(farther, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.end();
    });
    verify(context, "render_depth_test_keeps_nearer", image, 0);
    for pipeline in [far, near, between, farther] {
        context.device.destroy_graphics_pipeline(pipeline);
    }
    context.device.destroy_image(image);
    context.device.destroy_image(depth);
}

pub fn render_cull_culls_one_winding(context: &Ctx<'_>) {
    let fragment = shaders::render::solid_fragment([1.0, 0.0, 0.0, 1.0]);
    let program = Program::new(shaders::render::FULLSCREEN_TRIANGLE_VERTEX, &fragment);
    let unorm = [Format::R8G8B8A8Unorm];
    let draw = |name: &str, cull: CullMode| {
        let image = color_target(context, name);
        let pipeline = program.pipeline(context, color_only(&unorm).cull(cull).name(name));
        render_once(
            context,
            image,
            pipeline,
            &[],
            &[TRIANGLE],
            [0.0, 0.0, 0.0, 1.0],
        );
        let pixels = context.read_back(image, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
        context.device.destroy_graphics_pipeline(pipeline);
        context.device.destroy_image(image);
        pixels
    };
    let front = draw("render_cull_front", CullMode::Front);
    let back = draw("render_cull_back", CullMode::Back);
    let cleared = vec![[0u8, 0, 0, 255]; (WIDTH * HEIGHT) as usize].concat();
    assert_ne!(
        front, back,
        "culling one side must remove the triangle from exactly one of the two windings"
    );
    assert!(
        front == cleared || back == cleared,
        "the winding the Gpu culls must leave the clear colour in every pixel"
    );
}

pub fn render_depth_write_off_keeps_earlier_depth(context: &Ctx<'_>) {
    let unorm = [Format::R8G8B8A8Unorm];
    let far = Program::new(
        &shaders::render::fullscreen_triangle_vertex_at(0.9),
        &shaders::render::solid_fragment([0.0, 0.0, 1.0, 1.0]),
    );
    let near = Program::new(
        &shaders::render::fullscreen_triangle_vertex_at(0.1),
        &shaders::render::solid_fragment([1.0, 0.0, 0.0, 1.0]),
    );
    let middle = Program::new(
        &shaders::render::fullscreen_triangle_vertex_at(0.5),
        &shaders::render::solid_fragment([0.0, 1.0, 0.0, 1.0]),
    );
    let far = far.pipeline(
        context,
        depth_tested(&unorm).name("render_depth_write_off_far"),
    );
    let near = near.pipeline(
        context,
        depth_tested(&unorm)
            .depth_write(false)
            .name("render_depth_write_off_near"),
    );
    let middle = middle.pipeline(
        context,
        depth_tested(&unorm).name("render_depth_write_off_middle"),
    );
    let image = color_target(context, "render_depth_write_off_keeps_earlier_depth");
    let depth = depth_target(context, "render_depth_write_off_keeps_earlier_depth_depth");
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[
                Barrier::image(
                    image,
                    ImageAspect::Color,
                    ImageAccess::None,
                    ImageAccess::ColorAttachmentWrite,
                ),
                Barrier::image(
                    depth,
                    ImageAspect::Depth,
                    ImageAccess::None,
                    ImageAccess::DepthAttachmentWrite,
                ),
            ])
            .expect("both render targets reach their attachment layout");
        let mut pass = command_buffer
            .render(
                &[Attachment::color(image).clear_color([0.0, 0.0, 0.0, 1.0])],
                Some(Attachment::depth(depth).clear_depth(1.0)),
            )
            .expect("the Render Pass opens over a color and a depth Attachment");
        for pipeline in [far, near, middle] {
            let bound = pass.bind(pipeline, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.end();
    });
    let pixels = context.read_back(image, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
    for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(
            pixel,
            &[0, 255, 0, 255],
            "a Pipeline with depth_write off leaves the depth the 0.9 Pipeline wrote, so the 0.5 Pipeline passes it; pixel {index} differs"
        );
    }
    for pipeline in [far, near, middle] {
        context.device.destroy_graphics_pipeline(pipeline);
    }
    context.device.destroy_image(image);
    context.device.destroy_image(depth);
}

pub fn render_blend_additive(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        &shaders::render::solid_fragment([0.2, 0.2, 0.2, 0.0]),
    );
    let pipeline = program.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm])
            .blend(PipelineBlendDecl::additive(), PipelineBlendDecl::additive())
            .name("render_blend_additive"),
    );
    let image = color_target(context, "render_blend_additive");
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ColorAttachmentWrite,
            )])
            .expect("the render target reaches the color attachment layout");
        let mut pass = command_buffer
            .render(&[Attachment::color(image).clear_color(CLEAR)], None)
            .expect("the Render Pass opens");
        pass.viewport(Viewport {
            x: 0.0,
            y: 0.0,
            width: 32.0,
            height: HEIGHT as f32,
            min_depth: 0.0,
            max_depth: 1.0,
        });
        {
            let bound = pass.bind(pipeline, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.end();
    });
    verify(context, "render_blend_additive", image, 0);
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_image(image);
}

pub fn render_multiple_color_attachments(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        shaders::render::TWO_ATTACHMENTS_FRAGMENT,
    );
    let formats = [Format::R8G8B8A8Unorm, Format::R8G8B8A8Unorm];
    let pipeline = program.pipeline(
        context,
        color_only(&formats).name("render_multiple_color_attachments"),
    );
    let first = color_target(context, "render_multiple_color_attachments_first");
    let second = color_target(context, "render_multiple_color_attachments_second");
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[
                Barrier::image(
                    first,
                    ImageAspect::Color,
                    ImageAccess::None,
                    ImageAccess::ColorAttachmentWrite,
                ),
                Barrier::image(
                    second,
                    ImageAspect::Color,
                    ImageAccess::None,
                    ImageAccess::ColorAttachmentWrite,
                ),
            ])
            .expect("both render targets reach the color attachment layout");
        let mut pass = command_buffer
            .render(
                &[
                    Attachment::color(first).clear_color([0.0, 0.0, 0.0, 1.0]),
                    Attachment::color(second).clear_color([0.0, 0.0, 0.0, 1.0]),
                ],
                None,
            )
            .expect("the Render Pass opens over two color Attachments");
        {
            let bound = pass.bind(pipeline, &[]).expect("the raster Pipeline binds");
            bound.draw(&[TRIANGLE]);
        }
        pass.end();
    });
    let first_pixels = context.read_back(first, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
    let second_pixels = context.read_back(second, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
    assert!(
        first_pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == [255, 0, 0, 255]),
        "the fragment shader's location 0 output must reach the first color attachment in every pixel"
    );
    assert!(
        second_pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| *pixel == [0, 255, 0, 255]),
        "the fragment shader's location 1 output must reach the second color attachment in every pixel"
    );
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_image(first);
    context.device.destroy_image(second);
}

pub fn render_draw_indirect(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::INSTANCE_VERTEX,
        shaders::render::INSTANCE_HALVES_FRAGMENT,
    );
    let pipeline = program.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm]).name("render_draw_indirect"),
    );
    let image = color_target(context, "render_draw_indirect");
    let arguments = indirect_buffer(context, &draw_indirect_command(3, 2, 0, 0));
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ColorAttachmentWrite,
            )])
            .expect("the render target reaches the color attachment layout");
        let mut pass = command_buffer
            .render(
                &[Attachment::color(image).clear_color([0.0, 0.0, 0.0, 1.0])],
                None,
            )
            .expect("the Render Pass opens");
        {
            let bound = pass.bind(pipeline, &[]).expect("the raster Pipeline binds");
            bound
                .draw_indirect(BufferSlice {
                    buffer: arguments,
                    offset: 0,
                    size: 16,
                })
                .expect("the Draw Call reads its arguments from the indirect Buffer");
        }
        pass.end();
    });
    verify(context, "render_draw_indirect", image, 0);
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_buffer(arguments);
    context.device.destroy_image(image);
}

pub fn render_draw_indirect_count(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::INSTANCE_VERTEX,
        shaders::render::INSTANCE_STRIPES_FRAGMENT,
    );
    let pipeline = program.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm]).name("render_draw_indirect_count"),
    );
    let image = color_target(context, "render_draw_indirect_count");
    let mut arguments = Vec::new();
    arguments.extend_from_slice(&draw_indirect_command(3, 1, 0, 0));
    arguments.extend_from_slice(&draw_indirect_command(3, 1, 0, 1));
    let arguments = indirect_buffer(context, &arguments);
    let count = indirect_buffer(context, &1u32.to_le_bytes());
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ColorAttachmentWrite,
            )])
            .expect("the render target reaches the color attachment layout");
        let mut pass = command_buffer
            .render(
                &[Attachment::color(image).clear_color([0.0, 0.0, 0.0, 1.0])],
                None,
            )
            .expect("the Render Pass opens");
        {
            let bound = pass.bind(pipeline, &[]).expect("the raster Pipeline binds");
            bound
                .draw_indirect_count(
                    BufferSlice {
                        buffer: arguments,
                        offset: 0,
                        size: 32,
                    },
                    BufferSlice {
                        buffer: count,
                        offset: 0,
                        size: 4,
                    },
                    2,
                )
                .expect("the Draw Calls read their arguments and their count from the Gpu Buffers");
        }
        pass.end();
    });
    verify(context, "render_draw_indirect_count", image, 0);
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_buffer(arguments);
    context.device.destroy_buffer(count);
    context.device.destroy_image(image);
}

pub fn render_vertex_fetch_by_index(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::INDEXED_POSITIONS_VERTEX,
        &shaders::render::solid_fragment([0.8, 0.4, 0.2, 1.0]),
    );
    let pipeline = program.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm]).name("render_vertex_fetch_by_index"),
    );
    let image = color_target(context, "render_vertex_fetch_by_index");
    let positions: [[f32; 2]; 6] = [
        [-0.5, -0.5],
        [0.5, -0.5],
        [-0.5, 0.5],
        [0.5, -0.5],
        [0.5, 0.5],
        [-0.5, 0.5],
    ];
    let mut bytes = Vec::with_capacity(48);
    for position in positions {
        for coordinate in position {
            bytes.extend_from_slice(&coordinate.to_le_bytes());
        }
    }
    let vertices = context
        .device
        .create_buffer(BufferDecl::upload(48).storage())
        .expect("the vertex Buffer is created");
    context.write_bytes(vertices, &bytes);
    render_once(
        context,
        image,
        pipeline,
        &[Descriptor::StorageBuffer(BufferSlice {
            buffer: vertices,
            offset: 0,
            size: 48,
        })],
        &[Draw {
            vertex_count: 6,
            instance_count: 1,
            first_vertex: 0,
            first_instance: 0,
        }],
        CLEAR,
    );
    verify(context, "render_vertex_fetch_by_index", image, 0);
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_buffer(vertices);
    context.device.destroy_image(image);
}

pub fn render_attachment_extent_mismatch_panics(context: &Ctx<'_>) {
    let wide = color_target(context, "render_attachment_extent_mismatch_wide");
    let narrow = context
        .device
        .create_image(
            ImageDecl::new(
                Format::R8G8B8A8Unorm,
                ImageSize::image2d(WIDTH / 2, HEIGHT / 2),
            )
            .color_attachment(),
        )
        .expect("the smaller render target is created");
    let mut command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens");
    expect_panic(
        "a Render Pass over Attachments of different extents",
        "every attachment shares the render area",
        || {
            drop(
                command_buffer.render(&[Attachment::color(wide), Attachment::color(narrow)], None),
            );
        },
    );
    drop(command_buffer);
    context.device.destroy_image(wide);
    context.device.destroy_image(narrow);
}

pub fn render_attachment_count_follows_the_gpu(context: &Ctx<'_>) {
    let limit = context.limits.max_color_attachments as usize;
    let targets: Vec<ImageHandle> = (0..=limit)
        .map(|_| color_target(context, "render_attachment_count_follows_the_gpu"))
        .collect();
    let over: Vec<Attachment> = targets.iter().copied().map(Attachment::color).collect();
    let mut command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens");
    expect_panic(
        "a Render Pass over one color Attachment more than the Gpu reports",
        &format!("at most {limit} color attachments per render"),
        || {
            drop(command_buffer.render(&over, None));
        },
    );
    let exact: Vec<Attachment> = targets[..limit]
        .iter()
        .copied()
        .map(Attachment::color)
        .collect();
    let pass = command_buffer
        .render(&exact, None)
        .expect("a Render Pass over the Attachments the Gpu allows opens");
    pass.end();
    drop(command_buffer);
    for image in targets {
        context.device.destroy_image(image);
    }
}

pub fn render_no_attachments_panics(context: &Ctx<'_>) {
    let mut command_buffer = context
        .device
        .command_buffer()
        .expect("a Command Buffer opens");
    expect_panic(
        "a Render Pass over no Attachments at all",
        "render requires at least one attachment",
        || {
            drop(command_buffer.render(&[], None));
        },
    );
    drop(command_buffer);
}

pub fn render_bind_invalid_pipeline_errors(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        shaders::render::CLEAR_COLOR_FRAGMENT,
    );
    let pipeline = program.pipeline(
        context,
        color_only(&[Format::R8G8B8A8Unorm]).name("render_bind_invalid_pipeline_errors"),
    );
    let image = color_target(context, "render_bind_invalid_pipeline_errors");
    context.device.destroy_graphics_pipeline(pipeline);
    context.pump();
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ColorAttachmentWrite,
            )])
            .expect("the render target reaches the color attachment layout");
        let mut pass = command_buffer
            .render(&[Attachment::color(image).clear_color(CLEAR)], None)
            .expect("the Render Pass opens");
        let error = pass
            .bind(pipeline, &[])
            .expect_err("binding a destroyed raster Pipeline must fail");
        assert!(
            matches!(
                error,
                BackendError::InvalidGraphicsPipelineHandle(handle) if handle == pipeline
            ),
            "binding a destroyed raster Pipeline must report InvalidGraphicsPipelineHandle, not {error:?}"
        );
        pass.end();
    });
    context.device.destroy_image(image);
}
