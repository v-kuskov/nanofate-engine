// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the raster Pipeline: the Render Pass it draws into, the Viewport and Scissor it maps,
//! and the Draw Calls it runs.

use backend::{
    AttachmentFormatsDecl, BufferDecl, BufferHandle, FragmentShader, GraphicsPipelineHandle,
    ImageDecl, ImageHandle, ImageSize, PipelineBlendDecl, RasterPipelineDecl, Resolver,
    VertexShader, vk,
};

use crate::{
    commands::{self, Commands},
    context::{
        Ctx, begin_rendering, color_attachment, color_view, copy_buffer, depth_attachment,
        depth_view, end_rendering, image_barrier, loaded_color_attachment, set_area, set_scissor,
        set_viewport,
    },
    gold,
    shaders::{self, Stage},
    tests::expect_panic,
};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 64;
const CLEAR: [f32; 4] = [0.2, 0.4, 0.6, 1.0];
const TRIANGLE: vk::DrawIndirectCommand = vk::DrawIndirectCommand {
    vertex_count: 3,
    instance_count: 1,
    first_vertex: 0,
    first_instance: 0,
};

/// The SPIR-V of one raster program.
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

fn color_only(color: &[vk::Format]) -> RasterPipelineDecl<'_> {
    RasterPipelineDecl::new(AttachmentFormatsDecl { color, depth: None })
        .cull_none()
        .depth_test(None)
        .depth_write(false)
}

fn depth_tested(color: &[vk::Format]) -> RasterPipelineDecl<'_> {
    RasterPipelineDecl::new(AttachmentFormatsDecl {
        color,
        depth: Some(vk::Format::D32_SFLOAT),
    })
    .cull_none()
    .depth_test(Some(vk::CompareOp::LESS))
    .depth_write(true)
}

fn color_target(context: &Ctx<'_>, name: &str) -> ImageHandle {
    context
        .device
        .create_image(
            ImageDecl::new(
                vk::Format::R8G8B8A8_UNORM,
                ImageSize::image2d(WIDTH, HEIGHT),
            )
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
            ImageDecl::new(vk::Format::D32_SFLOAT, ImageSize::image2d(WIDTH, HEIGHT))
                .depth_attachment()
                .name(name),
        )
        .expect("the depth render target is created")
}

fn extent() -> vk::Extent2D {
    vk::Extent2D {
        width: WIDTH,
        height: HEIGHT,
    }
}

/// Sets the Viewport to `area` and keeps the Scissor at the whole render area.
fn viewport(resolver: &Resolver, command_buffer: vk::CommandBuffer, area: vk::Rect2D) {
    set_viewport(resolver, command_buffer, area, 0.0..1.0);
    set_scissor(
        resolver,
        command_buffer,
        vk::Rect2D::default().extent(extent()),
    );
}

fn area(x: i32, y: i32, width: u32, height: u32) -> vk::Rect2D {
    vk::Rect2D {
        offset: vk::Offset2D { x, y },
        extent: vk::Extent2D { width, height },
    }
}

fn verify(context: &Ctx<'_>, name: &str, image: ImageHandle, tolerance: u8) {
    let pixels = context.read_rgba8(
        image,
        WIDTH,
        HEIGHT,
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    );
    gold::assert_matches_gold(name, WIDTH, HEIGHT, &pixels, tolerance);
}

/// Binds `pipeline` for the Draw Calls that follow, and returns its Pipeline Layout.
fn bind_graphics(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    pipeline: GraphicsPipelineHandle,
) -> vk::PipelineLayout {
    let (raw, layout) = resolver
        .graphics_pipeline(pipeline)
        .expect("the raster Pipeline is live");
    // SAFETY: `command_buffer` is recording inside a Render Pass on the device that owns `raw`.
    unsafe {
        resolver
            .device()
            .cmd_bind_pipeline(command_buffer, vk::PipelineBindPoint::GRAPHICS, raw);
    }
    layout
}

/// Records `draws` with the bound Pipeline.
fn record_draws(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    draws: &[vk::DrawIndirectCommand],
) {
    for draw in draws {
        // SAFETY: `command_buffer` is recording inside a Render Pass with a Pipeline bound, and
        // that Pipeline reads no vertex buffer, so the Draw Call needs no binding.
        unsafe {
            resolver.device().cmd_draw(
                command_buffer,
                draw.vertex_count,
                draw.instance_count,
                draw.first_vertex,
                draw.first_instance,
            );
        }
    }
}

/// Binds `pipeline` with `writes` at set one, and records `draws`.
fn draw_with(
    commands: &Commands,
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    pipeline: GraphicsPipelineHandle,
    writes: &[vk::WriteDescriptorSet<'_>],
    draws: &[vk::DrawIndirectCommand],
) {
    let layout = bind_graphics(resolver, command_buffer, pipeline);
    commands::bind_descriptors(
        commands,
        resolver,
        command_buffer,
        vk::PipelineBindPoint::GRAPHICS,
        layout,
        writes,
    );
    record_draws(resolver, command_buffer, draws);
}

/// Records `draws` with `pipeline`, which reads no Descriptor of set one.
fn draw(
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    pipeline: GraphicsPipelineHandle,
    draws: &[vk::DrawIndirectCommand],
) {
    let layout = bind_graphics(resolver, command_buffer, pipeline);
    commands::bind_table(
        resolver,
        command_buffer,
        vk::PipelineBindPoint::GRAPHICS,
        layout,
    );
    record_draws(resolver, command_buffer, draws);
}

/// Opens a Render Pass that clears `image` to `clear`, and hands `record` the recording.
fn render(
    context: &Ctx<'_>,
    image: ImageHandle,
    clear: [f32; 4],
    record: impl FnOnce(&Resolver, vk::CommandBuffer) + 'static,
) {
    context.run(move |command_buffer, resolver| {
        let raw = resolver.image(image).expect("the render target is live");
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        );
        let attachment = color_attachment(color_view(resolver, image), clear);
        begin_rendering(
            resolver,
            command_buffer,
            extent(),
            std::slice::from_ref(&attachment),
            None,
        );
        set_area(
            resolver,
            command_buffer,
            vk::Rect2D::default().extent(extent()),
        );
        record(resolver, command_buffer);
        end_rendering(resolver, command_buffer);
    });
}

pub fn render_clear_color(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        shaders::render::CLEAR_COLOR_FRAGMENT,
    );
    let pipeline = program.pipeline(
        context,
        color_only(&[vk::Format::R8G8B8A8_UNORM]).name("render_clear_color"),
    );
    let image = color_target(context, "render_clear_color");
    render(context, image, [0.0, 0.0, 0.0, 1.0], |_, _| {});
    let cleared = context.read_rgba8(
        image,
        WIDTH,
        HEIGHT,
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    );
    for (index, pixel) in cleared.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(
            pixel,
            &[0, 0, 0, 255],
            "a Render Pass that clears and draws nothing must leave the clear colour, and pixel {index} differs"
        );
    }
    context.run(move |command_buffer, resolver| {
        let raw = resolver.image(image).expect("the render target is live");
        // The read back above left the Image in the transfer-source layout.
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        );
        let attachment = loaded_color_attachment(color_view(resolver, image));
        begin_rendering(
            resolver,
            command_buffer,
            extent(),
            std::slice::from_ref(&attachment),
            None,
        );
        set_area(
            resolver,
            command_buffer,
            vk::Rect2D::default().extent(extent()),
        );
        draw(resolver, command_buffer, pipeline, &[TRIANGLE]);
        end_rendering(resolver, command_buffer);
    });
    verify(context, "render_clear_color", image, 0);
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
        color_only(&[vk::Format::R8G8B8A8_UNORM]).name("render_fullscreen_triangle"),
    );
    let image = color_target(context, "render_fullscreen_triangle");
    render(
        context,
        image,
        [0.0, 0.0, 0.0, 1.0],
        move |resolver, command_buffer| {
            draw(resolver, command_buffer, pipeline, &[TRIANGLE]);
        },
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
        color_only(&[vk::Format::R8G8B8A8_UNORM]).name("render_viewport_and_scissor_red"),
    );
    let green = green.pipeline(
        context,
        color_only(&[vk::Format::R8G8B8A8_UNORM]).name("render_viewport_and_scissor_green"),
    );
    let image = color_target(context, "render_viewport_and_scissor");
    render(
        context,
        image,
        [0.0, 0.0, 0.0, 1.0],
        move |resolver, command_buffer| {
            viewport(resolver, command_buffer, area(0, 0, 32, 32));
            draw(resolver, command_buffer, red, &[TRIANGLE]);
            set_area(
                resolver,
                command_buffer,
                vk::Rect2D::default().extent(extent()),
            );
            set_scissor(resolver, command_buffer, area(40, 40, 16, 16));
            draw(resolver, command_buffer, green, &[TRIANGLE]);
        },
    );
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
        color_only(&[vk::Format::R8G8B8A8_UNORM]).name("render_load_keeps_previous_contents_first"),
    );
    let second = green.pipeline(
        context,
        color_only(&[vk::Format::R8G8B8A8_UNORM])
            .name("render_load_keeps_previous_contents_second"),
    );
    let image = color_target(context, "render_load_keeps_previous_contents");
    render(context, image, CLEAR, move |resolver, command_buffer| {
        viewport(resolver, command_buffer, area(0, 0, 32, 32));
        draw(resolver, command_buffer, first, &[TRIANGLE]);
    });
    context.run(move |command_buffer, resolver| {
        let raw = resolver.image(image).expect("the render target is live");
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        );
        let attachment = loaded_color_attachment(color_view(resolver, image));
        begin_rendering(
            resolver,
            command_buffer,
            extent(),
            std::slice::from_ref(&attachment),
            None,
        );
        viewport(resolver, command_buffer, area(32, 0, 32, 32));
        draw(resolver, command_buffer, second, &[TRIANGLE]);
        end_rendering(resolver, command_buffer);
    });
    verify(context, "render_load_keeps_previous_contents", image, 0);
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
    let unorm = [vk::Format::R8G8B8A8_UNORM];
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
    context.run(move |command_buffer, resolver| {
        let color = resolver.image(image).expect("the color target is live");
        let raw_depth = resolver.image(depth).expect("the depth target is live");
        image_barrier(
            resolver,
            command_buffer,
            color,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        );
        image_barrier(
            resolver,
            command_buffer,
            raw_depth,
            vk::ImageAspectFlags::DEPTH,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
        );
        let attachment = color_attachment(color_view(resolver, image), [0.0, 0.0, 0.0, 1.0]);
        let depth = depth_attachment(depth_view(resolver, depth), 1.0);
        begin_rendering(
            resolver,
            command_buffer,
            extent(),
            std::slice::from_ref(&attachment),
            Some(&depth),
        );
        set_area(
            resolver,
            command_buffer,
            vk::Rect2D::default().extent(extent()),
        );
        draw(resolver, command_buffer, far, &[TRIANGLE]);
        viewport(resolver, command_buffer, area(0, 0, 32, HEIGHT));
        draw(resolver, command_buffer, near, &[TRIANGLE]);
        draw(resolver, command_buffer, between, &[TRIANGLE]);
        viewport(resolver, command_buffer, area(32, 0, 32, HEIGHT));
        draw(resolver, command_buffer, farther, &[TRIANGLE]);
        end_rendering(resolver, command_buffer);
    });
    verify(context, "render_depth_test_keeps_nearer", image, 0);
    for pipeline in [far, near, between, farther] {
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
        color_only(&[vk::Format::R8G8B8A8_UNORM])
            .blend(PipelineBlendDecl::additive(), PipelineBlendDecl::additive())
            .name("render_blend_additive"),
    );
    let image = color_target(context, "render_blend_additive");
    render(context, image, CLEAR, move |resolver, command_buffer| {
        viewport(resolver, command_buffer, area(0, 0, 32, HEIGHT));
        draw(resolver, command_buffer, pipeline, &[TRIANGLE]);
    });
    verify(context, "render_blend_additive", image, 0);
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_image(image);
}

pub fn render_draw_indirect(context: &Ctx<'_>) {
    let program = Program::new(
        shaders::render::INSTANCE_VERTEX,
        shaders::render::INSTANCE_HALVES_FRAGMENT,
    );
    let pipeline = program.pipeline(
        context,
        color_only(&[vk::Format::R8G8B8A8_UNORM]).name("render_draw_indirect"),
    );
    let image = color_target(context, "render_draw_indirect");
    // The fragment shader colours one half of the target per instance, so the Draw Call names both.
    let arguments = indirect_buffer(
        context,
        &[vk::DrawIndirectCommand {
            instance_count: 2,
            ..TRIANGLE
        }],
    );
    render(
        context,
        image,
        [0.0, 0.0, 0.0, 1.0],
        move |resolver, command_buffer| {
            let (raw, layout) = resolver
                .graphics_pipeline(pipeline)
                .expect("the raster Pipeline is live");
            // SAFETY: `command_buffer` is recording inside a Render Pass on the device that owns
            // `raw`.
            unsafe {
                resolver.device().cmd_bind_pipeline(
                    command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    raw,
                );
            }
            commands::bind_table(
                resolver,
                command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                layout,
            );
            // SAFETY: `command_buffer` is recording inside a Render Pass with `raw` bound, and the
            // Buffer holds one Draw Call of `vk::DrawIndirectCommand`.
            unsafe {
                resolver.device().cmd_draw_indirect(
                    command_buffer,
                    resolver
                        .buffer(arguments)
                        .expect("the indirect Buffer is live"),
                    0,
                    1,
                    u32::try_from(std::mem::size_of::<vk::DrawIndirectCommand>())
                        .expect("a Draw Call fits a stride"),
                );
            }
        },
    );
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
        color_only(&[vk::Format::R8G8B8A8_UNORM]).name("render_draw_indirect_count"),
    );
    let image = color_target(context, "render_draw_indirect_count");
    let arguments = indirect_buffer(
        context,
        &[
            TRIANGLE,
            vk::DrawIndirectCommand {
                first_instance: 1,
                ..TRIANGLE
            },
        ],
    );
    let count = indirect_bytes(context, &1u32.to_le_bytes());
    render(
        context,
        image,
        [0.0, 0.0, 0.0, 1.0],
        move |resolver, command_buffer| {
            let (raw, layout) = resolver
                .graphics_pipeline(pipeline)
                .expect("the raster Pipeline is live");
            // SAFETY: `command_buffer` is recording inside a Render Pass on the device that owns
            // `raw`.
            unsafe {
                resolver.device().cmd_bind_pipeline(
                    command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    raw,
                );
            }
            commands::bind_table(
                resolver,
                command_buffer,
                vk::PipelineBindPoint::GRAPHICS,
                layout,
            );
            // SAFETY: `command_buffer` is recording inside a Render Pass with `raw` bound, the
            // Buffer holds two Draw Calls, and the count Buffer holds one u32.
            unsafe {
                resolver.device().cmd_draw_indirect_count(
                    command_buffer,
                    resolver
                        .buffer(arguments)
                        .expect("the indirect Buffer is live"),
                    0,
                    resolver.buffer(count).expect("the count Buffer is live"),
                    0,
                    2,
                    u32::try_from(std::mem::size_of::<vk::DrawIndirectCommand>())
                        .expect("a Draw Call fits a stride"),
                );
            }
        },
    );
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
        color_only(&[vk::Format::R8G8B8A8_UNORM]).name("render_vertex_fetch_by_index"),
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
    let bytes = positions
        .iter()
        .flat_map(|position| position.iter().flat_map(|value| value.to_le_bytes()))
        .collect::<Vec<_>>();
    let vertices = context
        .device
        .create_buffer(
            BufferDecl::upload(u32::try_from(bytes.len()).expect("the vertices fit a Buffer"))
                .storage()
                .name("render_vertex_fetch_by_index"),
        )
        .expect("the vertex Buffer is created");
    context.write_bytes(vertices, &bytes);
    let drawn = vk::DrawIndirectCommand {
        vertex_count: 6,
        ..TRIANGLE
    };
    render(context, image, CLEAR, move |resolver, command_buffer| {
        let commands = Commands::new(resolver);
        let size = resolver
            .buffer_size(vertices)
            .expect("the vertex Buffer is live");
        let info = [vk::DescriptorBufferInfo::default()
            .buffer(
                resolver
                    .buffer(vertices)
                    .expect("the vertex Buffer is live"),
            )
            .offset(0)
            .range(u64::from(size))];
        let writes = [vk::WriteDescriptorSet::default()
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
            .buffer_info(&info)];
        draw_with(
            &commands,
            resolver,
            command_buffer,
            pipeline,
            &writes,
            &[drawn],
        );
    });
    verify(context, "render_vertex_fetch_by_index", image, 0);
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_buffer(vertices);
    context.device.destroy_image(image);
}

pub fn raster_pipeline_decl_panics(context: &Ctx<'_>) {
    let vertex = shaders::compile(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        Stage::Vertex,
        "raster_pipeline_decl_panics",
    );
    let fragment = shaders::compile(
        shaders::render::CLEAR_COLOR_FRAGMENT,
        Stage::Fragment,
        "raster_pipeline_decl_panics",
    );
    let unorm = [vk::Format::R8G8B8A8_UNORM];
    expect_panic(
        "a raster Pipeline with no Attachment format",
        "attachment",
        || {
            let _ = context.device.create_graphics_pipeline(
                VertexShader::new(&vertex),
                FragmentShader::new(&fragment),
                RasterPipelineDecl::new(AttachmentFormatsDecl {
                    color: &[],
                    depth: None,
                }),
            );
        },
    );
    expect_panic(
        "a raster Pipeline that blends without a color format",
        "blend",
        || {
            let _ = context.device.create_graphics_pipeline(
                VertexShader::new(&vertex),
                FragmentShader::new(&fragment),
                RasterPipelineDecl::new(AttachmentFormatsDecl {
                    color: &[],
                    depth: Some(vk::Format::D32_SFLOAT),
                })
                .blend(PipelineBlendDecl::additive(), PipelineBlendDecl::additive()),
            );
        },
    );
    expect_panic(
        "a raster Pipeline that depth-tests without a depth format",
        "depth",
        || {
            let _ = context.device.create_graphics_pipeline(
                VertexShader::new(&vertex),
                FragmentShader::new(&fragment),
                RasterPipelineDecl::new(AttachmentFormatsDecl {
                    color: &unorm,
                    depth: None,
                })
                .depth_test(Some(vk::CompareOp::LESS)),
            );
        },
    );
}

/// Creates a device Buffer holding `commands`, which a Draw Call reads.
fn indirect_buffer(context: &Ctx<'_>, commands: &[vk::DrawIndirectCommand]) -> BufferHandle {
    let bytes = commands
        .iter()
        .flat_map(|command| {
            [
                command.vertex_count,
                command.instance_count,
                command.first_vertex,
                command.first_instance,
            ]
            .into_iter()
            .flat_map(u32::to_le_bytes)
        })
        .collect::<Vec<_>>();
    let source = context.upload(&bytes);
    let target = context
        .device
        .create_buffer(
            BufferDecl::device(u32::try_from(bytes.len()).expect("the commands fit a Buffer"))
                .indirect()
                .transfer_dst(),
        )
        .expect("the indirect Buffer is created");
    context.run(move |command_buffer, resolver| {
        copy_buffer(
            resolver,
            command_buffer,
            source,
            target,
            u64::try_from(bytes.len()).expect("the commands fit a Buffer"),
        );
    });
    context.device.destroy_buffer(source);
    target
}

/// Creates a device Buffer holding `bytes`, which a Draw Call reads its count from.
fn indirect_bytes(context: &Ctx<'_>, bytes: &[u8]) -> BufferHandle {
    let source = context.upload(bytes);
    let size = u32::try_from(bytes.len()).expect("the count fits a Buffer");
    let target = context
        .device
        .create_buffer(BufferDecl::device(size).indirect().transfer_dst())
        .expect("the count Buffer is created");
    context.run(move |command_buffer, resolver| {
        copy_buffer(resolver, command_buffer, source, target, u64::from(size));
    });
    context.device.destroy_buffer(source);
    target
}
