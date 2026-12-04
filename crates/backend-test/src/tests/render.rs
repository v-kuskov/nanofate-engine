use backend::vulkan::{
    Attachment, AttachmentFormatsDecl, Barrier, Draw, Format, FragmentShader, ImageAccess,
    ImageAspect, ImageDecl, ImageSize, RasterPipelineDecl, Scissor, VertexShader, Viewport,
};
use shaderc::ShaderKind;

use crate::{context::Ctx, gold, shaders};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 64;
const CLEAR: [f32; 4] = [0.2, 0.4, 0.6, 1.0];

pub fn raster_pipeline_config_matrix(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn raster_pipeline_decl_panics(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_clear_color(context: &Ctx<'_>) {
    let vertex = shaders::compile(
        shaders::render::FULLSCREEN_TRIANGLE_VERTEX,
        ShaderKind::Vertex,
        "fullscreen_triangle_vertex",
    );
    let fragment = shaders::compile(
        shaders::render::CLEAR_COLOR_FRAGMENT,
        ShaderKind::Fragment,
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
        let mut pass = command_buffer
            .render(&[Attachment::color(image).clear_color(CLEAR)], None)
            .expect("the Render Pass opens");
        pass.viewport(Viewport::new(WIDTH as f32, HEIGHT as f32));
        pass.scissor(Scissor::new(WIDTH, HEIGHT));
        {
            let draws = pass.bind(pipeline, &[]).expect("the raster Pipeline binds");
            draws.draw(&[Draw {
                vertex_count: 3,
                instance_count: 1,
                first_vertex: 0,
                first_instance: 0,
            }]);
        }
        pass.end();
    });
    let pixels = context.read_back(image, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
    gold::assert_matches_gold("render_clear_color", WIDTH, HEIGHT, &pixels, 0);
    context.device.destroy_graphics_pipeline(pipeline);
    context.device.destroy_image(image);
}

pub fn render_fullscreen_triangle(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_viewport_and_scissor(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_load_keeps_previous_contents(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_depth_test_keeps_nearer(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_blend_additive(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_multiple_color_attachments(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_draw_indirect(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_draw_indirect_count(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_vertex_fetch_by_index(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_attachment_extent_mismatch_panics(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_no_attachments_panics(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn render_bind_invalid_pipeline_errors(_context: &Ctx<'_>) {
    unimplemented!()
}
