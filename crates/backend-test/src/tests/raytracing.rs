// SPDX-License-Identifier: GPL-3.0-or-later

use std::mem::size_of;

use crate::shaders::Stage;
use backend::{
    AabbsGeometry, AccelerationStructureBuild, AccelerationStructureDecl,
    AccelerationStructureHandle, AccelerationStructureInstance, Attachment, Barrier, BufferCopy,
    BufferDecl, BufferHandle, BufferSlice, BuildFlags, BuildMode, Descriptor, DeviceAddress,
    Format, ImageAccess, ImageAspect, ImageCopy, ImageDecl, ImageHandle, ImageSize,
    RayClosestHitShader, RayGenShader, RayIntersectionShader, RayMissShader, RayTracingGroup,
    RayTracingPipelineDecl, RayTracingPipelineFlags, RayTracingPipelineHandle, SamplerDecl, Traces,
    TrianglesGeometry,
};
use nalgebra::{Matrix4, Vector3};

use crate::{context::Ctx, gold, shaders, tests::expect_panic};

const WIDTH: u32 = 32;
const HEIGHT: u32 = 32;
const HIT: [u8; 4] = [255, 255, 0, 255];
const MISS: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 255];
const RECORD: usize = 64;
const VERTEX_BYTES: usize = 4 * 12;
const INDEX_BYTES: usize = 6 * 4;
const AABB_BYTES: usize = 6 * 4;

struct Triangles {
    vertices: BufferHandle,
    indices: BufferHandle,
    structure: AccelerationStructureHandle,
}

pub fn ray_tracing_scratch_size_reports_alignment(context: &Ctx<'_>) {
    let alignment = context.limits.scratch_alignment;
    assert!(
        alignment.is_power_of_two(),
        "the Gpu reports a scratch alignment of {alignment} bytes, which must be a power of two"
    );
    let triangles = triangles(context, -1.0, 0.0, BuildFlags::fast_trace());
    let address = context
        .device
        .acceleration_structure_address(triangles.structure)
        .expect("the bottom-level Acceleration Structure has a Device Address");
    let instances = input(context, &instance_record([0.0, 0.0, 0.0], address));
    let scene = AccelerationStructureDecl::instances(whole(instances, RECORD));
    let geometry = [TrianglesGeometry::new(
        whole(triangles.vertices, VERTEX_BYTES),
        4,
        whole(triangles.indices, INDEX_BYTES),
    )];
    let mesh = AccelerationStructureDecl::triangles(&geometry);
    let bottom = context
        .device
        .acceleration_structure_scratch_size(&mesh, BuildMode::Build)
        .expect("the bottom-level scratch size is reported");
    let top = context
        .device
        .acceleration_structure_scratch_size(&scene, BuildMode::Build)
        .expect("the top-level scratch size is reported");
    assert!(
        bottom > 0 && top > 0,
        "a build needs scratch memory, but the Gpu reports {bottom} bytes for a bottom-level \
         structure and {top} bytes for a top-level one"
    );
    let updatable = AccelerationStructureDecl::triangles(&geometry)
        .build_flags(BuildFlags::fast_trace().allow_update());
    let update = context
        .device
        .acceleration_structure_scratch_size(&updatable, BuildMode::Update)
        .expect("the update scratch size is reported");
    assert!(
        update > 0,
        "refitting a structure in place needs scratch memory, but the Gpu reports none"
    );
    let (buffer, aligned) = scratch(context, bottom);
    if alignment > 1 {
        let misaligned = BufferSlice {
            buffer,
            offset: aligned.offset + 1,
            size: bottom,
        };
        expect_panic(
            "a build whose scratch slice starts off the scratch alignment",
            "requires an address aligned",
            || {
                let command_buffer = context
                    .device
                    .command_buffer()
                    .expect("a Command Buffer opens");
                command_buffer
                    .build_acceleration_structures(&[AccelerationStructureBuild::new(
                        triangles.structure,
                        misaligned,
                        AccelerationStructureDecl::triangles(&geometry),
                    )])
                    .expect("the misaligned build records");
            },
        );
    }
    context.device.destroy_buffer(buffer);
    context
        .device
        .destroy_acceleration_structure(triangles.structure);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
    context.device.destroy_buffer(instances);
}

pub fn ray_tracing_blas_triangles_build(context: &Ctx<'_>) {
    let triangles = triangles(context, -1.0, 0.0, BuildFlags::fast_trace());
    let pipeline = plain_pipeline(context, "ray_tracing_blas_triangles_build");
    let scene = scene(context, triangles.structure);
    let pixels = trace_through(context, pipeline, scene, [WIDTH, HEIGHT, 1]);
    assert_pattern(&pixels, |x, _| if x < WIDTH / 2 { HIT } else { MISS });
    context.device.destroy_ray_tracing_pipeline(pipeline);
    context.device.destroy_acceleration_structure(scene);
    context
        .device
        .destroy_acceleration_structure(triangles.structure);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
}

pub fn ray_tracing_blas_aabbs_build(context: &Ctx<'_>) {
    let boxes = input(
        context,
        &[-1.0f32, -1.0, -1.0, 0.0, 1.0, 0.0]
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect::<Vec<_>>(),
    );
    let geometry = [AabbsGeometry::new(whole(boxes, AABB_BYTES), 1)];
    let decl = AccelerationStructureDecl::aabbs(&geometry);
    let structure = context
        .device
        .create_acceleration_structure(decl)
        .expect("the box Acceleration Structure is created");
    build(context, structure, decl, BuildMode::Build);
    let address = context
        .device
        .acceleration_structure_address(structure)
        .expect("the built Acceleration Structure reports its Device Address");
    let instances = input(context, &instance_record([0.0, 0.0, 0.0], address));
    let scene = top_level(context, instances, 1);
    let intersection = shaders::compile(
        shaders::raytracing::INTERSECTION,
        Stage::Intersection,
        "intersection",
    );
    let pipeline = trace_pipeline(
        context,
        "ray_tracing_blas_aabbs_build",
        &plain_ray_gen(),
        &plain_miss(),
        &plain_closest_hit(),
        Some(&intersection),
    );
    let pixels = trace_through(context, pipeline, scene, [WIDTH, HEIGHT, 1]);
    assert_pattern(&pixels, |x, _| if x < WIDTH / 2 { HIT } else { MISS });
    context.device.destroy_ray_tracing_pipeline(pipeline);
    context.device.destroy_acceleration_structure(scene);
    context.device.destroy_acceleration_structure(structure);
    context.device.destroy_buffer(instances);
    context.device.destroy_buffer(boxes);
}

pub fn ray_tracing_tlas_build_from_instances(context: &Ctx<'_>) {
    let triangles = triangles(context, -1.0, 0.0, BuildFlags::fast_trace());
    let address = context
        .device
        .acceleration_structure_address(triangles.structure)
        .expect("the bottom-level Acceleration Structure has a Device Address");
    let instances = input(
        context,
        &[
            instance_record([0.0, 0.0, 0.0], address),
            instance_record([1.0, 0.0, 0.0], address),
        ]
        .concat(),
    );
    let scene = top_level(context, instances, 2);
    let pipeline = plain_pipeline(context, "ray_tracing_tlas_build_from_instances");
    let pixels = trace_through(context, pipeline, scene, [WIDTH, HEIGHT, 1]);
    assert_pattern(&pixels, |_, _| HIT);
    context.device.destroy_ray_tracing_pipeline(pipeline);
    context.device.destroy_acceleration_structure(scene);
    context
        .device
        .destroy_acceleration_structure(triangles.structure);
    context.device.destroy_buffer(instances);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
}

pub fn ray_tracing_trace_hit_and_miss(context: &Ctx<'_>) {
    let triangles = triangles(context, -1.0, 0.0, BuildFlags::fast_trace());
    let pipeline = plain_pipeline(context, "ray_tracing_trace_hit_and_miss");
    let scene = scene(context, triangles.structure);
    let pixels = trace_through(context, pipeline, scene, [WIDTH, HEIGHT, 1]);
    gold::assert_matches_gold("ray_tracing_trace_hit_and_miss", WIDTH, HEIGHT, &pixels, 0);
    context.device.destroy_ray_tracing_pipeline(pipeline);
    context
        .device
        .destroy_acceleration_structure(triangles.structure);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
}

pub fn ray_tracing_trace_indirect(context: &Ctx<'_>) {
    let triangles = triangles(context, -1.0, 0.0, BuildFlags::fast_trace());
    let pipeline = plain_pipeline(context, "ray_tracing_trace_indirect");
    let arguments = indirect_arguments(context, [WIDTH, HEIGHT / 2, 1]);
    let image = storage_target(context);
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::ColorAttachmentWrite,
            )])
            .expect("the trace target reaches color-attachment layout");
        let pass = command_buffer
            .render(&[Attachment::color(image).clear_color(clear_color())], None)
            .expect("the clearing Render Pass opens");
        pass.end();
    });
    let scene = scene(context, triangles.structure);
    trace(
        context,
        image,
        pipeline,
        &[
            Descriptor::StorageImage(image),
            Descriptor::AccelerationStructure(scene),
        ],
        ImageAccess::ColorAttachmentWrite,
        |traces| {
            traces
                .trace_indirect(
                    0,
                    BufferSlice {
                        buffer: arguments,
                        offset: 0,
                        size: 12,
                    },
                )
                .expect("trace_indirect reads the arguments Buffer")
        },
    );
    let pixels = context.read_back(image, ImageAccess::RayTracingShaderWrite, WIDTH, HEIGHT);
    assert_pattern(&pixels, |x, y| {
        if y >= HEIGHT / 2 {
            CLEAR
        } else if x < WIDTH / 2 {
            HIT
        } else {
            MISS
        }
    });
    context.device.destroy_ray_tracing_pipeline(pipeline);
    context
        .device
        .destroy_acceleration_structure(triangles.structure);
    context.device.destroy_image(image);
    context.device.destroy_buffer(arguments);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
}

pub fn ray_tracing_build_update_refits(context: &Ctx<'_>) {
    let triangles = triangles(context, -1.0, 0.0, BuildFlags::fast_trace().allow_update());
    let pipeline = plain_pipeline(context, "ray_tracing_build_update_refits");
    let built = scene(context, triangles.structure);
    let before = trace_through(context, pipeline, built, [WIDTH, HEIGHT, 1]);
    assert_pattern(&before, |x, _| if x < WIDTH / 2 { HIT } else { MISS });
    context.write_bytes(triangles.vertices, &quad_vertices(0.0, 1.0));
    let geometry = [TrianglesGeometry::new(
        whole(triangles.vertices, VERTEX_BYTES),
        4,
        whole(triangles.indices, INDEX_BYTES),
    )];
    let decl = AccelerationStructureDecl::triangles(&geometry)
        .build_flags(BuildFlags::fast_trace().allow_update());
    build(context, triangles.structure, decl, BuildMode::Update);
    let refit = scene(context, triangles.structure);
    let after = trace_through(context, pipeline, refit, [WIDTH, HEIGHT, 1]);
    assert_pattern(&after, |x, _| if x < WIDTH / 2 { MISS } else { HIT });
    context.device.destroy_ray_tracing_pipeline(pipeline);
    context
        .device
        .destroy_acceleration_structure(triangles.structure);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
}

pub fn ray_tracing_compaction_shrinks_storage(context: &Ctx<'_>) {
    let triangles = triangles(
        context,
        -1.0,
        0.0,
        BuildFlags::fast_trace().allow_compaction(),
    );
    let address = context
        .device
        .acceleration_structure_address(triangles.structure)
        .expect("the bottom-level Acceleration Structure has a Device Address");
    let instances = input(context, &instance_record([0.0, 0.0, 0.0], address));
    let source_scene = top_level(context, instances, 1);
    let pipeline = plain_pipeline(context, "ray_tracing_compaction_shrinks_storage");
    let before = trace_through(context, pipeline, source_scene, [WIDTH, HEIGHT, 1]);
    assert_pattern(&before, |x, _| if x < WIDTH / 2 { HIT } else { MISS });
    let query = context
        .device
        .create_compaction_query(1)
        .expect("a compaction query is created");
    context.run(|command_buffer| {
        command_buffer
            .write_compaction_sizes(query, &[triangles.structure])
            .expect("the compacted size query records");
    });
    let sizes = context
        .device
        .compaction_sizes(query)
        .expect("the compacted size is readable once the query finished");
    let compacted = context
        .device
        .create_compacted_acceleration_structure(triangles.structure, sizes[0])
        .expect("a compacted structure is created");
    context.run(|command_buffer| {
        command_buffer
            .compact_acceleration_structures(&[(triangles.structure, compacted)])
            .expect("the compaction copy records");
    });
    context.device.destroy_compaction_query(query);
    let source = context
        .device
        .acceleration_structure_storage(triangles.structure)
        .expect("the source structure reports its storage")
        .size;
    let target = context
        .device
        .acceleration_structure_storage(compacted)
        .expect("the compacted structure reports its storage")
        .size;
    assert!(
        target < source,
        "a compacted structure holds only the bytes a trace reads, so its {target} bytes must be \
         fewer than the {source} bytes of the structure it was compacted from"
    );
    let address = context
        .device
        .acceleration_structure_address(compacted)
        .expect("the compacted structure has a Device Address");
    context.write_bytes(instances, &instance_record([0.0, 0.0, 0.0], address));
    let scene = top_level(context, instances, 1);
    let after = trace_through(context, pipeline, scene, [WIDTH, HEIGHT, 1]);
    assert_pattern(&after, |x, _| if x < WIDTH / 2 { HIT } else { MISS });
    context.device.destroy_ray_tracing_pipeline(pipeline);
    context.device.destroy_acceleration_structure(scene);
    context.device.destroy_acceleration_structure(source_scene);
    context.device.destroy_acceleration_structure(compacted);
    context
        .device
        .destroy_acceleration_structure(triangles.structure);
    context.device.destroy_buffer(instances);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
}

pub fn ray_tracing_descriptor_variants_bind_together(context: &Ctx<'_>) {
    let triangles = triangles(context, -1.0, 0.0, BuildFlags::fast_trace());
    let address = context
        .device
        .acceleration_structure_address(triangles.structure)
        .expect("the bottom-level Acceleration Structure has a Device Address");
    let instances = input(context, &instance_record([0.0, 0.0, 0.0], address));
    let scene = top_level(context, instances, 1);
    let sampled = context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(1, 1))
                .sampled()
                .transfer_dst(),
        )
        .expect("the sampled Image is created");
    let texel = context.upload(&[255, 0, 0, 255]);
    let copy = ImageCopy {
        buffer_offset: 0,
        buffer_row_length: None,
        buffer_image_height: None,
        aspect: ImageAspect::Color,
        mip_level: 0,
        base_array_layer: 0,
        layer_count: 1,
        offset: [0, 0, 0],
        extent: [1, 1, 1],
    };
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                sampled,
                ImageAspect::Color,
                ImageAccess::None,
                ImageAccess::TransferWrite,
            )])
            .expect("the sampled Image reaches transfer-destination layout");
        command_buffer
            .copy_buffer_to_image(texel, sampled, &[copy])
            .expect("the sampled texel is copied in");
        command_buffer
            .barrier(&[Barrier::image(
                sampled,
                ImageAspect::Color,
                ImageAccess::TransferWrite,
                ImageAccess::SampledShaderRead,
            )])
            .expect("the sampled Image reaches shader-read layout");
    });
    let uniforms = context
        .device
        .create_buffer(BufferDecl::shared(16).uniform())
        .expect("the uniform Buffer is created");
    context.write_bytes(uniforms, &1u32.to_le_bytes());
    let values = context
        .device
        .create_buffer(BufferDecl::shared(16).storage())
        .expect("the storage Buffer is created");
    context.write_bytes(values, &7u32.to_le_bytes());
    let ray_gen = shaders::compile(
        shaders::raytracing::DESCRIPTOR_RAYGEN,
        Stage::RayGeneration,
        "descriptor_raygen",
    );
    let miss = shaders::compile(
        shaders::raytracing::DESCRIPTOR_MISS,
        Stage::Miss,
        "descriptor_miss",
    );
    let closest_hit = shaders::compile(
        shaders::raytracing::DESCRIPTOR_CLOSEST_HIT,
        Stage::ClosestHit,
        "descriptor_closest_hit",
    );
    let pipeline = trace_pipeline(
        context,
        "ray_tracing_descriptor_variants_bind_together",
        &ray_gen,
        &miss,
        &closest_hit,
        None,
    );
    let image = storage_target(context);
    let descriptors = [
        Descriptor::StorageImage(image),
        Descriptor::Sampler(SamplerDecl::nearest()),
        Descriptor::SampledColorImage(sampled),
        Descriptor::AccelerationStructure(scene),
        Descriptor::UniformBuffer(whole(uniforms, 16)),
        Descriptor::StorageBuffer(whole(values, 16)),
    ];
    trace(
        context,
        image,
        pipeline,
        &descriptors,
        ImageAccess::None,
        |traces| traces.trace(0, [WIDTH, HEIGHT, 1]),
    );
    let pixels = context.read_back(image, ImageAccess::RayTracingShaderWrite, WIDTH, HEIGHT);
    assert_pattern(&pixels, |x, _| {
        if x < WIDTH / 2 {
            [255, 255, 255, 255]
        } else {
            [255, 0, 0, 255]
        }
    });
    context.device.destroy_ray_tracing_pipeline(pipeline);
    context.device.destroy_acceleration_structure(scene);
    context.device.destroy_image(image);
    context.device.destroy_image(sampled);
    context.device.destroy_buffer(uniforms);
    context.device.destroy_buffer(values);
    context.device.destroy_buffer(texel);
    context.device.destroy_buffer(instances);
    context
        .device
        .destroy_acceleration_structure(triangles.structure);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
}

pub fn acceleration_structure_build_mismatch_panics(context: &Ctx<'_>) {
    let vertices = input(context, &quad_vertices(-1.0, 1.0));
    let indices = input(context, &quad_indices());
    let declared = [TrianglesGeometry::new(
        whole(vertices, VERTEX_BYTES),
        4,
        whole(indices, INDEX_BYTES),
    )];
    let decl = AccelerationStructureDecl::triangles(&declared);
    let structure = context
        .device
        .create_acceleration_structure(decl)
        .expect("the bottom-level Acceleration Structure is created");
    let one_triangle = BufferSlice {
        buffer: indices,
        offset: 0,
        size: 12,
    };
    let shorter = [TrianglesGeometry::new(
        whole(vertices, VERTEX_BYTES),
        4,
        one_triangle,
    )];
    let fewer = AccelerationStructureDecl::triangles(&shorter);
    let other_flags =
        AccelerationStructureDecl::triangles(&declared).build_flags(BuildFlags::fast_build());
    for (what, differs, asked) in [
        ("fewer primitives", "differs in the primitive counts", fewer),
        (
            "other Build Flags",
            "differs in the Build Flags",
            other_flags,
        ),
    ] {
        let size = context
            .device
            .acceleration_structure_scratch_size(&asked, BuildMode::Build)
            .expect("the scratch size is reported");
        let (buffer, scratch_slice) = scratch(context, size);
        expect_panic(
            &format!("a Build that names {what} than the structure was created from"),
            differs,
            || {
                context.run(|command_buffer| {
                    let build = AccelerationStructureBuild::new(structure, scratch_slice, asked);
                    let _ = command_buffer.build_acceleration_structures(&[build]);
                });
            },
        );
        context.device.destroy_buffer(buffer);
    }
    context.device.destroy_acceleration_structure(structure);
    context.device.destroy_buffer(vertices);
    context.device.destroy_buffer(indices);
}

pub fn ray_tracing_pipeline_refuses_a_broken_promise(context: &Ctx<'_>) {
    let ray_gen = plain_ray_gen();
    let miss = plain_miss();
    let closest_hit = plain_closest_hit();
    let groups = [
        RayTracingGroup::RayGen(RayGenShader::new(&ray_gen)),
        RayTracingGroup::Miss(RayMissShader::new(&miss)),
        RayTracingGroup::Hit {
            closest_hit: RayClosestHitShader::new(&closest_hit),
            any_hit: None,
            intersection: None,
        },
    ];
    let cases = [
        (
            "group 2 breaks the promise that every hit group holds an any-hit Shader",
            RayTracingPipelineFlags::default().no_null_any_hit(),
        ),
        (
            "group 2 breaks the promise that no built-in triangle or box is tested, so every hit group holds an intersection Shader",
            RayTracingPipelineFlags::default().skip_built_in_primitives(),
        ),
    ];
    for (broken, flags) in cases {
        expect_panic(
            &format!("a pipeline whose hit group holds none of the Shaders it promises: {broken}"),
            broken,
            || {
                let _ = context
                    .device
                    .create_ray_tracing_pipeline(RayTracingPipelineDecl::new(&groups).flags(flags));
            },
        );
    }
}

pub fn ray_tracing_pipeline_decl_panics(context: &Ctx<'_>) {
    let ray_gen = plain_ray_gen();
    let miss = plain_miss();
    let closest_hit = plain_closest_hit();
    let groups = [
        RayTracingGroup::RayGen(RayGenShader::new(&ray_gen)),
        RayTracingGroup::Miss(RayMissShader::new(&miss)),
        RayTracingGroup::Hit {
            closest_hit: RayClosestHitShader::new(&closest_hit),
            any_hit: None,
            intersection: None,
        },
    ];
    let depth = context.limits.max_ray_recursion_depth;
    let miss_only = [RayTracingGroup::Miss(RayMissShader::new(&miss))];
    let cases: [(&str, RayTracingPipelineDecl<'_>); 4] = [
        ("no shader group", RayTracingPipelineDecl::new(&[])),
        (
            "a recursion depth of zero",
            RayTracingPipelineDecl::new(&groups).max_recursion_depth(0),
        ),
        (
            "a recursion depth over the Gpu's",
            RayTracingPipelineDecl::new(&groups).max_recursion_depth(depth + 1),
        ),
        (
            "no ray generation shader group",
            RayTracingPipelineDecl::new(&miss_only),
        ),
    ];
    for (what, decl) in cases {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            context.device.create_ray_tracing_pipeline(decl)
        }));
        assert!(
            outcome.is_err(),
            "a ray tracing Pipeline declaration with {what} is a programming error, so \
             create_ray_tracing_pipeline must panic"
        );
    }
}

fn plain_ray_gen() -> Vec<u8> {
    shaders::compile(
        shaders::raytracing::TRACE_RAYGEN,
        Stage::RayGeneration,
        "trace_raygen",
    )
}

fn plain_miss() -> Vec<u8> {
    shaders::compile(shaders::raytracing::TRACE_MISS, Stage::Miss, "trace_miss")
}

fn plain_closest_hit() -> Vec<u8> {
    shaders::compile(
        shaders::raytracing::TRACE_CLOSEST_HIT,
        Stage::ClosestHit,
        "trace_closest_hit",
    )
}

fn plain_pipeline(context: &Ctx<'_>, name: &str) -> RayTracingPipelineHandle {
    trace_pipeline(
        context,
        name,
        &plain_ray_gen(),
        &plain_miss(),
        &plain_closest_hit(),
        None,
    )
}

fn trace_pipeline(
    context: &Ctx<'_>,
    name: &str,
    ray_gen: &[u8],
    miss: &[u8],
    closest_hit: &[u8],
    intersection: Option<&[u8]>,
) -> RayTracingPipelineHandle {
    let groups = [
        RayTracingGroup::RayGen(RayGenShader::new(ray_gen)),
        RayTracingGroup::Miss(RayMissShader::new(miss)),
        RayTracingGroup::Hit {
            closest_hit: RayClosestHitShader::new(closest_hit),
            any_hit: None,
            intersection: intersection.map(RayIntersectionShader::new),
        },
    ];
    context
        .device
        .create_ray_tracing_pipeline(RayTracingPipelineDecl::new(&groups).name(name))
        .expect("the ray tracing Pipeline is created")
}

fn trace_through(
    context: &Ctx<'_>,
    pipeline: RayTracingPipelineHandle,
    structure: AccelerationStructureHandle,
    rays: [u32; 3],
) -> Vec<u8> {
    let image = storage_target(context);
    trace(
        context,
        image,
        pipeline,
        &[
            Descriptor::StorageImage(image),
            Descriptor::AccelerationStructure(structure),
        ],
        ImageAccess::None,
        |traces| traces.trace(0, rays),
    );
    let pixels = context.read_back(image, ImageAccess::RayTracingShaderWrite, WIDTH, HEIGHT);
    context.device.destroy_image(image);
    pixels
}

fn trace(
    context: &Ctx<'_>,
    image: ImageHandle,
    pipeline: RayTracingPipelineHandle,
    descriptors: &[Descriptor],
    from: ImageAccess,
    record: impl FnOnce(&Traces<'_, '_>),
) {
    context.run(|command_buffer| {
        command_buffer
            .barrier(&[Barrier::image(
                image,
                ImageAspect::Color,
                from,
                ImageAccess::RayTracingShaderWrite,
            )])
            .expect("the trace target reaches general layout");
        {
            let traces = command_buffer
                .bind_ray_tracing(pipeline, descriptors)
                .expect("the ray tracing Pipeline binds");
            record(&traces);
        }
    });
}

fn storage_target(context: &Ctx<'_>) -> ImageHandle {
    context
        .device
        .create_image(
            ImageDecl::new(Format::R8G8B8A8Unorm, ImageSize::image2d(WIDTH, HEIGHT))
                .storage()
                .color_attachment()
                .transfer_src(),
        )
        .expect("the trace target is created")
}

fn clear_color() -> [f32; 4] {
    CLEAR.map(|channel| f32::from(channel) / 255.0)
}

fn assert_pattern(pixels: &[u8], expected: impl Fn(u32, u32) -> [u8; 4]) {
    assert_eq!(
        pixels.len(),
        (WIDTH * HEIGHT * 4) as usize,
        "a {WIDTH}x{HEIGHT} RGBA8 Image holds {} bytes",
        WIDTH * HEIGHT * 4
    );
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let offset = ((y * WIDTH + x) * 4) as usize;
            let rendered = &pixels[offset..offset + 4];
            let want = expected(x, y);
            assert_eq!(
                rendered, want,
                "the traced pixel at ({x}, {y}) must be {want:?}, not {rendered:?}"
            );
        }
    }
}

fn triangles(context: &Ctx<'_>, left: f32, right: f32, flags: BuildFlags) -> Triangles {
    let vertices = input(context, &quad_vertices(left, right));
    let indices = input(context, &quad_indices());
    let geometry = [TrianglesGeometry::new(
        whole(vertices, VERTEX_BYTES),
        4,
        whole(indices, INDEX_BYTES),
    )];
    let decl = AccelerationStructureDecl::triangles(&geometry).build_flags(flags);
    let structure = context
        .device
        .create_acceleration_structure(decl)
        .expect("the bottom-level Acceleration Structure is created");
    build(context, structure, decl, BuildMode::Build);
    Triangles {
        vertices,
        indices,
        structure,
    }
}

fn top_level(
    context: &Ctx<'_>,
    instances: BufferHandle,
    count: usize,
) -> AccelerationStructureHandle {
    let decl = AccelerationStructureDecl::instances(whole(instances, count * RECORD));
    let structure = context
        .device
        .create_acceleration_structure(decl)
        .expect("the top-level Acceleration Structure is created");
    build(context, structure, decl, BuildMode::Build);
    structure
}

fn scene(context: &Ctx<'_>, structure: AccelerationStructureHandle) -> AccelerationStructureHandle {
    let address = context
        .device
        .acceleration_structure_address(structure)
        .expect("the bottom-level Acceleration Structure has a Device Address");
    let instances = input(context, &instance_record([0.0, 0.0, 0.0], address));
    top_level(context, instances, 1)
}

fn build(
    context: &Ctx<'_>,
    structure: AccelerationStructureHandle,
    decl: AccelerationStructureDecl<'_>,
    mode: BuildMode,
) {
    let size = context
        .device
        .acceleration_structure_scratch_size(&decl, mode)
        .expect("the scratch size is reported");
    let (buffer, scratch) = scratch(context, size);
    context.run(|command_buffer| {
        let build = match mode {
            BuildMode::Build => AccelerationStructureBuild::new(structure, scratch, decl),
            BuildMode::Update => AccelerationStructureBuild::update(structure, scratch, decl),
        };
        command_buffer
            .build_acceleration_structures(&[build])
            .expect("the Acceleration Structure builds");
    });
    context.device.destroy_buffer(buffer);
}

fn scratch(context: &Ctx<'_>, size: u32) -> (BufferHandle, BufferSlice) {
    let alignment = context.limits.scratch_alignment;
    let buffer = context
        .device
        .create_buffer(BufferDecl::device(size + alignment).storage().address())
        .expect("the scratch Buffer is created");
    let base = context
        .device
        .buffer_address(buffer)
        .expect("the scratch Buffer has a Device Address")
        .as_u64();
    let offset = base.next_multiple_of(u64::from(alignment)) - base;
    (
        buffer,
        BufferSlice {
            buffer,
            offset: u32::try_from(offset).expect("the scratch offset fits a Buffer slice"),
            size,
        },
    )
}

fn input(context: &Ctx<'_>, bytes: &[u8]) -> BufferHandle {
    let buffer = context
        .device
        .create_buffer(
            BufferDecl::shared(u32::try_from(bytes.len()).expect("the input fits a Buffer"))
                .acceleration_structure_input()
                .address(),
        )
        .expect("the acceleration structure input Buffer is created");
    context.write_bytes(buffer, bytes);
    buffer
}

fn whole(buffer: BufferHandle, size: usize) -> BufferSlice {
    BufferSlice {
        buffer,
        offset: 0,
        size: u32::try_from(size).expect("the Buffer region fits a slice"),
    }
}

fn quad_vertices(left: f32, right: f32) -> Vec<u8> {
    [
        [left, -1.0, 0.0],
        [right, -1.0, 0.0],
        [right, 1.0, 0.0],
        [left, 1.0, 0.0],
    ]
    .iter()
    .flat_map(|corner| corner.iter().flat_map(|value| value.to_le_bytes()))
    .collect()
}

fn quad_indices() -> Vec<u8> {
    [0u32, 1, 2, 0, 2, 3]
        .iter()
        .flat_map(|index| index.to_le_bytes())
        .collect()
}

#[allow(
    unsafe_code,
    reason = "the record is bytes of a GPU layout, so it is built from the layout itself"
)]
fn instance_record(translation: [f32; 3], address: DeviceAddress) -> [u8; RECORD] {
    assert_eq!(
        RECORD,
        size_of::<AccelerationStructureInstance>(),
        "an Acceleration Structure Instance is the {RECORD} bytes the Gpu reads"
    );
    let instance = AccelerationStructureInstance::new(
        Matrix4::new_translation(&Vector3::new(
            translation[0],
            translation[1],
            translation[2],
        )),
        address,
    );
    let mut record = [0u8; RECORD];
    // SAFETY: `instance` is a live local that is not mutated while `bytes` is used, and
    // `size_of::<AccelerationStructureInstance>()` bytes from it are the whole value.
    let bytes = unsafe {
        std::slice::from_raw_parts(
            std::ptr::from_ref(&instance).cast::<u8>(),
            size_of::<AccelerationStructureInstance>(),
        )
    };
    record.copy_from_slice(bytes);
    record
}

fn indirect_arguments(context: &Ctx<'_>, rays: [u32; 3]) -> BufferHandle {
    let bytes = rays
        .iter()
        .flat_map(|count| count.to_le_bytes())
        .collect::<Vec<_>>();
    let source = context.upload(&bytes);
    let arguments = context
        .device
        .create_buffer(BufferDecl::device(12).indirect().address().transfer_dst())
        .expect("the trace arguments Buffer is created");
    let copy = BufferCopy {
        src_offset: 0,
        dst_offset: 0,
        size: 12,
    };
    context.run(|command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(source, arguments, &[copy])
            .expect("the trace arguments are copied");
    });
    context.device.destroy_buffer(source);
    arguments
}
