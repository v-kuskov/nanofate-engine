// SPDX-License-Identifier: GPL-3.0-or-later

use crate::shaders::Stage;
use backend::{
    Attachment, AttachmentFormatsDecl, BackendError, Barrier, BufferCopy, BufferDecl, BufferHandle,
    BufferSlice, Format, FragmentShader, ImageAccess, ImageAspect, ImageDecl, ImageHandle,
    ImageSize, MeshDraws, MeshPipelineHandle, MeshShader, RasterPipelineDecl, TaskShader,
};

use crate::{context::Ctx, gold, shaders};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 64;
const CLEAR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const ARGUMENTS: usize = 12;

pub fn mesh_pipeline_create_and_destroy(context: &Ctx<'_>) {
    let mesh = shaders::compile_for(
        shaders::mesh::TILE_MESH,
        Stage::Mesh,
        "tile_mesh",
        shaders::Target::Vulkan12,
    );
    let task = shaders::compile_for(
        shaders::mesh::CULL_TASK,
        Stage::Task,
        "cull_task",
        shaders::Target::Vulkan12,
    );
    let fragment = shaders::compile(
        shaders::mesh::TILE_FRAGMENT,
        Stage::Fragment,
        "tile_fragment",
    );
    let formats = [Format::R8G8B8A8Unorm];
    let decl = || {
        RasterPipelineDecl::new(AttachmentFormatsDecl {
            color: &formats,
            depth: None,
        })
        .cull_none()
        .depth_test(None)
        .depth_write(false)
    };
    let with_task = context
        .device
        .create_mesh_pipeline(
            Some(TaskShader::new(&task)),
            MeshShader::new(&mesh),
            FragmentShader::new(&fragment),
            decl().name("mesh_with_task"),
        )
        .expect("a mesh Pipeline with a task shader is created");
    let without_task = context
        .device
        .create_mesh_pipeline(
            None,
            MeshShader::new(&mesh),
            FragmentShader::new(&fragment),
            decl().name("mesh_without_task"),
        )
        .expect("a mesh Pipeline without a task shader is created");
    context.device.destroy_mesh_pipeline(with_task);
    context.device.destroy_mesh_pipeline(without_task);
    context.pump();
    let image = target(context);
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
        match pass.bind_mesh(with_task, &[]) {
            Err(BackendError::InvalidMeshPipelineHandle(handle)) => assert_eq!(
                handle, with_task,
                "bind_mesh reports the Pipeline handle that is no longer live"
            ),
            Err(other) => panic!(
                "bind_mesh on a destroyed mesh Pipeline must report InvalidMeshPipelineHandle, not {other:?}"
            ),
            Ok(_) => panic!("bind_mesh on a destroyed mesh Pipeline must not bind anything"),
        }
        pass.end();
    });
    context.device.destroy_image(image);
}

pub fn mesh_draw_tasks(context: &Ctx<'_>) {
    let image = target(context);
    let pipeline = pipeline(context, None, "mesh_draw_tasks");
    draw(context, image, pipeline, |mesh| mesh.draw_tasks([2, 2, 1]));
    let pixels = context.read_back(image, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
    gold::assert_matches_gold("mesh_draw_tasks", WIDTH, HEIGHT, &pixels, 0);
    context.device.destroy_mesh_pipeline(pipeline);
    context.device.destroy_image(image);
}

pub fn mesh_draw_tasks_indirect(context: &Ctx<'_>) {
    let image = target(context);
    let pipeline = pipeline(context, None, "mesh_draw_tasks_indirect");
    let arguments = indirect_arguments(context, [2, 1, 1]);
    draw(context, image, pipeline, |mesh| {
        mesh.draw_tasks_indirect(BufferSlice {
            buffer: arguments,
            offset: 0,
            size: ARGUMENTS as u32,
        })
        .expect("draw_tasks_indirect reads the arguments Buffer")
    });
    let pixels = context.read_back(image, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
    gold::assert_matches_gold("mesh_draw_tasks_indirect", WIDTH, HEIGHT, &pixels, 0);
    context.device.destroy_mesh_pipeline(pipeline);
    context.device.destroy_image(image);
    context.device.destroy_buffer(arguments);
}

pub fn mesh_task_shader_culls(context: &Ctx<'_>) {
    let image = target(context);
    let task = shaders::compile_for(
        shaders::mesh::CULL_TASK,
        Stage::Task,
        "cull_task",
        shaders::Target::Vulkan12,
    );
    let pipeline = pipeline(context, Some(&task), "mesh_task_shader_culls");
    draw(context, image, pipeline, |mesh| mesh.draw_tasks([2, 1, 1]));
    let pixels = context.read_back(image, ImageAccess::ColorAttachmentWrite, WIDTH, HEIGHT);
    gold::assert_matches_gold("mesh_task_shader_culls", WIDTH, HEIGHT, &pixels, 0);
    context.device.destroy_mesh_pipeline(pipeline);
    context.device.destroy_image(image);
}

fn target(context: &Ctx<'_>) -> ImageHandle {
    context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(WIDTH, HEIGHT))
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
    let formats = [Format::R8G8B8A8Unorm];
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

fn draw(
    context: &Ctx<'_>,
    image: ImageHandle,
    pipeline: MeshPipelineHandle,
    record: impl FnOnce(&MeshDraws<'_, '_, '_>),
) {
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
        {
            let mesh = pass
                .bind_mesh(pipeline, &[])
                .expect("the mesh Pipeline binds");
            record(&mesh);
        }
        pass.end();
    });
}

fn indirect_arguments(context: &Ctx<'_>, workgroups: [u32; 3]) -> BufferHandle {
    let bytes = workgroups
        .iter()
        .flat_map(|count| count.to_le_bytes())
        .collect::<Vec<_>>();
    let source = context.upload(&bytes);
    let arguments = context
        .device
        .create_buffer(
            BufferDecl::device(ARGUMENTS as u32)
                .indirect()
                .transfer_dst(),
        )
        .expect("the mesh draw arguments Buffer is created");
    let copy = BufferCopy {
        src_offset: 0,
        dst_offset: 0,
        size: ARGUMENTS as u64,
    };
    context.run(|command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(source, arguments, &[copy])
            .expect("the mesh draw arguments are copied");
    });
    context.device.destroy_buffer(source);
    arguments
}
