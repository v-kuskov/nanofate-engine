// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of the Mesh Pipeline and the task and mesh shaders it runs.

use backend::{
    AttachmentFormatsDecl, BufferDecl, BufferHandle, FragmentShader, ImageDecl, ImageHandle,
    ImageSize, MeshPipelineHandle, MeshShader, RasterPipelineDecl, Resolver, TaskShader, vk,
};

use crate::{
    commands::{self, Commands},
    context::{
        Ctx, begin_rendering, color_attachment, color_view, copy_buffer, end_rendering,
        image_barrier, set_area,
    },
    gold,
    shaders::{self, Stage},
};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 64;
const CLEAR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const ARGUMENTS: usize = 12;

pub fn mesh_pipeline_create_and_destroy(context: &Ctx<'_>) {
    let task = compile_task();
    let with_task = pipeline(context, Some(&task), "mesh_with_task");
    let without_task = pipeline(context, None, "mesh_without_task");
    context.device.destroy_mesh_pipeline(with_task);
    let image = target(context);
    draw(context, image, without_task, [1, 1, 1], None);
    let pixels = context.read_rgba8(
        image,
        WIDTH,
        HEIGHT,
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    );
    // One workgroup of the mesh shader emits one tile, and the tile covers the top-left quadrant
    // of the render area. Every other texel keeps the clear colour.
    let (width, height) = (WIDTH as usize, HEIGHT as usize);
    for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        let inside = index % width < width / 2 && index / width < height / 2;
        let expected = if inside {
            [255, 0, 0, 255]
        } else {
            [0, 0, 0, 255]
        };
        assert_eq!(
            pixel, &expected,
            "a live Mesh Pipeline draws the tile its mesh shader emits, and pixel {index} differs after another Pipeline was destroyed"
        );
    }
    context.device.destroy_mesh_pipeline(without_task);
    context.device.destroy_image(image);
}

pub fn mesh_draw_tasks(context: &Ctx<'_>) {
    let image = target(context);
    let pipeline = pipeline(context, None, "mesh_draw_tasks");
    draw(context, image, pipeline, [2, 2, 1], None);
    verify(context, "mesh_draw_tasks", image);
    context.device.destroy_mesh_pipeline(pipeline);
    context.device.destroy_image(image);
}

pub fn mesh_draw_tasks_indirect(context: &Ctx<'_>) {
    let image = target(context);
    let pipeline = pipeline(context, None, "mesh_draw_tasks_indirect");
    let arguments = indirect(context, [2, 1, 1]);
    draw(context, image, pipeline, [0, 0, 0], Some(arguments));
    verify(context, "mesh_draw_tasks_indirect", image);
    context.device.destroy_mesh_pipeline(pipeline);
    context.device.destroy_image(image);
    context.device.destroy_buffer(arguments);
}

pub fn mesh_task_shader_culls(context: &Ctx<'_>) {
    let image = target(context);
    let task = compile_task();
    let pipeline = pipeline(context, Some(&task), "mesh_task_shader_culls");
    draw(context, image, pipeline, [2, 1, 1], None);
    verify(context, "mesh_task_shader_culls", image);
    context.device.destroy_mesh_pipeline(pipeline);
    context.device.destroy_image(image);
}

/// Compiles the task shader the mesh tests run.
fn compile_task() -> Vec<u8> {
    shaders::compile_for(
        shaders::mesh::CULL_TASK,
        Stage::Task,
        "cull_task",
        shaders::Target::Vulkan12,
    )
}

fn target(context: &Ctx<'_>) -> ImageHandle {
    context
        .device
        .create_image(
            ImageDecl::new(
                vk::Format::R8G8B8A8_UNORM,
                ImageSize::image2d(WIDTH, HEIGHT),
            )
            .color_attachment()
            .transfer_src(),
        )
        .expect("the render target is created")
}

fn pipeline(context: &Ctx<'_>, task: Option<&[u8]>, name: &str) -> MeshPipelineHandle {
    let mesh = shaders::compile_for(
        shaders::mesh::TILE_MESH,
        Stage::Mesh,
        "tile_mesh",
        shaders::Target::Vulkan12,
    );
    let fragment = shaders::compile(
        shaders::mesh::TILE_FRAGMENT,
        Stage::Fragment,
        "tile_fragment",
    );
    let formats = [vk::Format::R8G8B8A8_UNORM];
    context
        .device
        .create_mesh_pipeline(
            task.map(TaskShader::new),
            MeshShader::new(&mesh),
            FragmentShader::new(&fragment),
            RasterPipelineDecl::new(AttachmentFormatsDecl {
                color: &formats,
                depth: None,
            })
            .cull_none()
            .depth_test(None)
            .depth_write(false)
            .name(name),
        )
        .expect("the mesh Pipeline is created")
}

/// Records one Render Pass over `image` that draws `groups` mesh shader workgroups, or the
/// workgroups `arguments` names.
fn draw(
    context: &Ctx<'_>,
    image: ImageHandle,
    pipeline: MeshPipelineHandle,
    groups: [u32; 3],
    arguments: Option<BufferHandle>,
) {
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        let raw = resolver.image(image).expect("the render target is live");
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        );
        let attachment = color_attachment(color_view(resolver, image), CLEAR);
        let extent = vk::Extent2D {
            width: WIDTH,
            height: HEIGHT,
        };
        begin_rendering(
            resolver,
            command_buffer,
            extent,
            std::slice::from_ref(&attachment),
            None,
        );
        set_area(
            resolver,
            command_buffer,
            vk::Rect2D::default().extent(extent),
        );
        bind_mesh(&commands, resolver, command_buffer, pipeline);
        match arguments {
            Some(arguments) => commands::draw_mesh_tasks_indirect(
                &commands,
                command_buffer,
                resolver
                    .buffer(arguments)
                    .expect("the mesh draw arguments are live"),
                1,
            ),
            None => commands::draw_mesh_tasks(&commands, command_buffer, groups),
        }
        end_rendering(resolver, command_buffer);
    });
}

/// Binds `pipeline` for the Draw Calls that follow.
fn bind_mesh(
    commands: &Commands,
    resolver: &Resolver,
    command_buffer: vk::CommandBuffer,
    pipeline: MeshPipelineHandle,
) {
    let (raw, layout) = resolver
        .mesh_pipeline(pipeline)
        .expect("the mesh Pipeline is live");
    // SAFETY: `command_buffer` is recording inside a Render Pass on the device that owns `raw`.
    unsafe {
        resolver
            .device()
            .cmd_bind_pipeline(command_buffer, vk::PipelineBindPoint::GRAPHICS, raw);
    }
    commands::bind_descriptors(
        commands,
        resolver,
        command_buffer,
        vk::PipelineBindPoint::GRAPHICS,
        layout,
        &[],
    );
}

fn verify(context: &Ctx<'_>, name: &str, image: ImageHandle) {
    let pixels = context.read_rgba8(
        image,
        WIDTH,
        HEIGHT,
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
    );
    gold::assert_matches_gold(name, WIDTH, HEIGHT, &pixels, 0);
}

/// Creates a device Buffer holding the mesh draw arguments of `workgroups`.
fn indirect(context: &Ctx<'_>, workgroups: [u32; 3]) -> BufferHandle {
    let bytes = workgroups
        .iter()
        .flat_map(|count| count.to_le_bytes())
        .collect::<Vec<_>>();
    let source = context.upload(&bytes);
    let arguments = context
        .device
        .create_buffer(
            BufferDecl::device(u32::try_from(ARGUMENTS).expect("the arguments fit a Buffer"))
                .indirect()
                .transfer_dst(),
        )
        .expect("the mesh draw arguments Buffer is created");
    context.run(move |command_buffer, resolver| {
        copy_buffer(
            resolver,
            command_buffer,
            source,
            arguments,
            ARGUMENTS as u64,
        );
    });
    context.device.destroy_buffer(source);
    arguments
}
