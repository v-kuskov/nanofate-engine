// SPDX-License-Identifier: GPL-3.0-or-later

//! Tests of ray tracing: the Build of an Acceleration Structure, the Shader Binding Table of a Ray
//! Tracing Pipeline, the Trace it runs, and the Compaction that shrinks a structure.

use backend::{
    AccelerationStructureBuild, AccelerationStructureDecl, AccelerationStructureHandle, BufferDecl,
    BufferHandle, BufferSlice, ImageDecl, ImageHandle, ImageSize, RayClosestHitShader,
    RayGenShader, RayMissShader, RayTracingGroup, RayTracingPipelineDecl, RayTracingPipelineHandle,
    TrianglesGeometry, vk,
};

use crate::{
    commands::{self, Commands},
    context::{Ctx, color_view, image_barrier},
    gold,
    shaders::{self, Stage},
    tests::expect_panic,
};

const WIDTH: u32 = 32;
const HEIGHT: u32 = 32;
const HIT: [u8; 4] = [255, 255, 0, 255];
const MISS: [u8; 4] = [0, 0, 255, 255];
const RECORD: usize = 64;
const VERTEX_BYTES: u32 = 4 * 12;
const INDEX_BYTES: u32 = 6 * 4;

/// The geometry an Acceleration Structure is built from.
#[derive(Clone, Copy)]
enum Geometry {
    /// The quad that covers the left half of the traced image.
    Quad {
        vertices: BufferHandle,
        indices: BufferHandle,
    },
    /// The Instance records of a top-level structure.
    Instances { buffer: BufferHandle, count: u32 },
}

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
    let triangles = triangles(
        context,
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE,
    );
    let address = context
        .device
        .acceleration_structure_address(triangles.structure)
        .expect("the bottom-level Acceleration Structure has a Device Address");
    let instances = input(context, &instance_record([0.0, 0.0, 0.0], address));
    let bottom = scratch_size(context, quad(triangles.vertices, triangles.indices));
    let top = scratch_size(
        context,
        Geometry::Instances {
            buffer: instances,
            count: 1,
        },
    );
    assert!(
        bottom > 0 && top > 0,
        "a Build needs Scratch, but the Gpu reports {bottom} bytes for a bottom-level structure and {top} bytes for a top-level one"
    );
    let updatable = vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE
        | vk::BuildAccelerationStructureFlagsKHR::ALLOW_UPDATE;
    let refit = with_declaration(
        quad(triangles.vertices, triangles.indices),
        updatable,
        |decl| {
            context
                .device
                .acceleration_structure_scratch_size(
                    decl,
                    vk::BuildAccelerationStructureModeKHR::UPDATE,
                )
                .expect("the update Scratch size is reported")
        },
    );
    assert!(
        refit > 0,
        "refitting a structure in place needs Scratch, but the Gpu reports none"
    );
    context.device.destroy_buffer(instances);
    context
        .device
        .destroy_acceleration_structure(triangles.structure);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
}

pub fn ray_tracing_blas_triangles_build(context: &Ctx<'_>) {
    let triangles = triangles(
        context,
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE,
    );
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

pub fn ray_tracing_tlas_build_from_instances(context: &Ctx<'_>) {
    let triangles = triangles(
        context,
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE,
    );
    let address = context
        .device
        .acceleration_structure_address(triangles.structure)
        .expect("the bottom-level Acceleration Structure has a Device Address");
    let mut records = instance_record([0.0, 0.0, 0.0], address);
    records.extend(instance_record([1.0, 0.0, 0.0], address));
    let instances = input(context, &records);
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
    let triangles = triangles(
        context,
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE,
    );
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

pub fn ray_tracing_shader_binding_table_regions(context: &Ctx<'_>) {
    let pipeline = plain_pipeline(context, "ray_tracing_shader_binding_table_regions");
    context.resolve(move |resolver| {
        let table = resolver
            .shader_binding_table(pipeline)
            .expect("the Ray Tracing Pipeline has a Shader Binding Table");
        let raygen = table.raygen(0);
        assert!(
            raygen.device_address > 0 && raygen.stride > 0 && raygen.size == raygen.stride,
            "the region of one ray generation Shader Group holds exactly one record"
        );
        let miss = table.miss();
        assert!(
            miss.device_address > 0 && miss.size > 0,
            "the miss region must hold the miss Shader Group the Pipeline declared"
        );
        let hit = table.hit();
        assert!(
            hit.device_address > 0 && hit.size > 0,
            "the hit region must hold the hit Shader Group the Pipeline declared"
        );
        assert!(
            table.callable().size == 0,
            "a Pipeline with no callable Shader Group must leave the callable region empty"
        );
        assert_ne!(
            raygen.device_address, miss.device_address,
            "two regions of the Shader Binding Table must not share a record"
        );
        assert_ne!(
            miss.device_address, hit.device_address,
            "two regions of the Shader Binding Table must not share a record"
        );
        expect_panic(
            "a ray generation index the Pipeline does not hold",
            "ray generation shader groups",
            || {
                let _ = table.raygen(1);
            },
        );
    });
    context.device.destroy_ray_tracing_pipeline(pipeline);
}

pub fn ray_tracing_compaction_shrinks_storage(context: &Ctx<'_>) {
    let triangles = triangles(
        context,
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE
            | vk::BuildAccelerationStructureFlagsKHR::ALLOW_COMPACTION,
    );
    let source = triangles.structure;
    let query = context
        .device
        .create_compaction_query(1)
        .expect("a compaction query is created");
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        let structure = resolver
            .acceleration_structure(source)
            .expect("the Acceleration Structure is live");
        commands::write_compaction_sizes(
            &commands,
            resolver,
            command_buffer,
            resolver
                .compaction_query(query)
                .expect("the compaction query is live"),
            &[structure],
        );
    });
    let sizes = context
        .device
        .compaction_sizes(query)
        .expect("the compacted size is readable once the query finished");
    let compacted = context
        .device
        .create_compacted_acceleration_structure(source, sizes[0])
        .expect("a compacted structure is created");
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        commands::copy_acceleration_structure(
            &commands,
            command_buffer,
            resolver
                .acceleration_structure(source)
                .expect("the source structure is live"),
            resolver
                .acceleration_structure(compacted)
                .expect("the compacted structure is live"),
        );
    });
    let before = context
        .device
        .acceleration_structure_storage(source)
        .expect("the source structure reports its storage")
        .size;
    let after = context
        .device
        .acceleration_structure_storage(compacted)
        .expect("the compacted structure reports its storage")
        .size;
    assert!(
        after < before,
        "a compacted structure holds only the bytes a Trace reads, so its {after} bytes must be fewer than the {before} bytes of the structure it was compacted from"
    );
    context.device.destroy_compaction_query(query);
    context.device.destroy_acceleration_structure(compacted);
    context.device.destroy_acceleration_structure(source);
    context.device.destroy_buffer(triangles.vertices);
    context.device.destroy_buffer(triangles.indices);
}

/// The geometry of the quad that covers the left half of the traced image.
fn quad(vertices: BufferHandle, indices: BufferHandle) -> Geometry {
    Geometry::Quad { vertices, indices }
}

/// Creates the bottom-level Acceleration Structure of a quad from `left` to `right` in x, and
/// builds it.
fn triangles(context: &Ctx<'_>, flags: vk::BuildAccelerationStructureFlagsKHR) -> Triangles {
    let vertices = input(context, &quad_vertices(-1.0, 0.0));
    let indices = input(context, &quad_indices());
    let geometry = quad(vertices, indices);
    let structure = create(context, geometry, flags);
    build(
        context,
        structure,
        geometry,
        flags,
        vk::BuildAccelerationStructureModeKHR::BUILD,
    );
    Triangles {
        vertices,
        indices,
        structure,
    }
}

/// Creates the top-level Acceleration Structure over `instances`.
fn top_level(
    context: &Ctx<'_>,
    instances: BufferHandle,
    count: u32,
) -> AccelerationStructureHandle {
    let geometry = Geometry::Instances {
        buffer: instances,
        count,
    };
    let flags = vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE;
    let structure = create(context, geometry, flags);
    build(
        context,
        structure,
        geometry,
        flags,
        vk::BuildAccelerationStructureModeKHR::BUILD,
    );
    structure
}

/// The top-level Acceleration Structure that holds `structure` as its only Instance.
fn scene(context: &Ctx<'_>, structure: AccelerationStructureHandle) -> AccelerationStructureHandle {
    let address = context
        .device
        .acceleration_structure_address(structure)
        .expect("the bottom-level Acceleration Structure has a Device Address");
    let instances = input(context, &instance_record([0.0, 0.0, 0.0], address));
    top_level(context, instances, 1)
}

/// Creates the Acceleration Structure `geometry` describes, with `flags`.
fn create(
    context: &Ctx<'_>,
    geometry: Geometry,
    flags: vk::BuildAccelerationStructureFlagsKHR,
) -> AccelerationStructureHandle {
    with_declaration(geometry, flags, |decl| {
        context
            .device
            .create_acceleration_structure(*decl)
            .expect("the Acceleration Structure is created")
    })
}

/// The Scratch size a Build of `geometry` needs.
fn scratch_size(context: &Ctx<'_>, geometry: Geometry) -> u32 {
    let flags = vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE;
    with_declaration(geometry, flags, |decl| {
        context
            .device
            .acceleration_structure_scratch_size(decl, vk::BuildAccelerationStructureModeKHR::BUILD)
            .expect("the Scratch size is reported")
    })
}

/// Hands `body` the declaration `geometry` describes, with `flags`.
fn with_declaration<R>(
    geometry: Geometry,
    flags: vk::BuildAccelerationStructureFlagsKHR,
    body: impl FnOnce(&AccelerationStructureDecl<'_>) -> R,
) -> R {
    match geometry {
        Geometry::Quad { vertices, indices } => {
            let triangles = [TrianglesGeometry::new(
                BufferSlice::whole(vertices, VERTEX_BYTES),
                4,
                BufferSlice::whole(indices, INDEX_BYTES),
            )];
            body(&AccelerationStructureDecl::triangles(&triangles).build_flags(flags))
        }
        Geometry::Instances { buffer, count } => {
            let instances = BufferSlice::whole(
                buffer,
                count * u32::try_from(RECORD).expect("a record fits"),
            );
            body(&AccelerationStructureDecl::instances(instances).build_flags(flags))
        }
    }
}

/// Records the Build of `structure` from `geometry`.
fn build(
    context: &Ctx<'_>,
    structure: AccelerationStructureHandle,
    geometry: Geometry,
    flags: vk::BuildAccelerationStructureFlagsKHR,
    mode: vk::BuildAccelerationStructureModeKHR,
) {
    let size = with_declaration(geometry, flags, |decl| {
        context
            .device
            .acceleration_structure_scratch_size(decl, mode)
            .expect("the Scratch size is reported")
    });
    let (buffer, scratch) = scratch(context, size);
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        with_declaration(geometry, flags, |decl| {
            let build = AccelerationStructureBuild {
                structure,
                scratch,
                decl: *decl,
                mode,
            };
            let address = resolver
                .acceleration_structure_scratch_address(&build)
                .expect("the Scratch Slice is aligned");
            let geometries = resolver
                .acceleration_structure_geometries(decl)
                .expect("the Geometry of the declaration is readable");
            let ranges = resolver.acceleration_structure_ranges(decl);
            let info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
                .ty(decl.ty())
                .flags(decl.flags())
                .mode(mode)
                .dst_acceleration_structure(
                    resolver
                        .acceleration_structure(structure)
                        .expect("the Acceleration Structure is live"),
                )
                .geometries(&geometries)
                .scratch_data(vk::DeviceOrHostAddressKHR {
                    device_address: address,
                });
            commands::build_acceleration_structure(&commands, command_buffer, &info, &ranges);
        });
    });
    context.device.destroy_buffer(buffer);
}

/// Creates the Scratch Buffer of `size` bytes, with the Slice the Gpu reads aligned.
fn scratch(context: &Ctx<'_>, size: u32) -> (BufferHandle, BufferSlice) {
    let alignment = context.limits.scratch_alignment;
    let buffer = context
        .device
        .create_buffer(BufferDecl::device(size + alignment).storage().address())
        .expect("the Scratch Buffer is created");
    let base = context
        .device
        .buffer_address(buffer)
        .expect("the Scratch Buffer has a Device Address");
    let offset = base.next_multiple_of(u64::from(alignment)) - base;
    (
        buffer,
        BufferSlice {
            buffer,
            offset: u32::try_from(offset).expect("the Scratch offset fits a Buffer slice"),
            size,
        },
    )
}

/// Creates the Buffer of acceleration structure input that holds `bytes`.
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

/// Records the Trace of `rays` rays through `structure`, and reads the Image back.
fn trace_through(
    context: &Ctx<'_>,
    pipeline: RayTracingPipelineHandle,
    structure: AccelerationStructureHandle,
    rays: [u32; 3],
) -> Vec<u8> {
    let image = storage_target(context);
    context.run(move |command_buffer, resolver| {
        let commands = Commands::new(resolver);
        let raw = resolver.image(image).expect("the trace target is live");
        image_barrier(
            resolver,
            command_buffer,
            raw,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::GENERAL,
        );
        let (bound, layout) = resolver
            .raytracing_pipeline(pipeline)
            .expect("the Ray Tracing Pipeline is live");
        // SAFETY: `command_buffer` is recording on the device that owns `bound`.
        unsafe {
            resolver.device().cmd_bind_pipeline(
                command_buffer,
                vk::PipelineBindPoint::RAY_TRACING_KHR,
                bound,
            );
        }
        let target = resolver
            .acceleration_structure(structure)
            .expect("the Acceleration Structure is live");
        let image_info = [vk::DescriptorImageInfo::default()
            .image_view(color_view(resolver, image))
            .image_layout(vk::ImageLayout::GENERAL)];
        let image_write = vk::WriteDescriptorSet::default()
            .dst_binding(0)
            .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
            .image_info(&image_info);
        let mut structure_info = vk::WriteDescriptorSetAccelerationStructureKHR::default()
            .acceleration_structures(std::slice::from_ref(&target));
        let structure_write = vk::WriteDescriptorSet::default()
            .dst_binding(1)
            .descriptor_count(1)
            .descriptor_type(vk::DescriptorType::ACCELERATION_STRUCTURE_KHR)
            .push_next(&mut structure_info);
        commands::bind_descriptors(
            &commands,
            resolver,
            command_buffer,
            vk::PipelineBindPoint::RAY_TRACING_KHR,
            layout,
            &[image_write, structure_write],
        );
        commands::trace_rays(
            &commands,
            command_buffer,
            resolver
                .shader_binding_table(pipeline)
                .expect("the Ray Tracing Pipeline has a Shader Binding Table"),
            vk::Extent3D {
                width: rays[0],
                height: rays[1],
                depth: rays[2],
            },
        );
    });
    let pixels = context.read_rgba8(image, WIDTH, HEIGHT, vk::ImageLayout::GENERAL);
    context.device.destroy_image(image);
    pixels
}

/// Creates the Image the ray generation shader writes.
fn storage_target(context: &Ctx<'_>) -> ImageHandle {
    context
        .device
        .create_image(
            ImageDecl::new(
                vk::Format::R8G8B8A8_UNORM,
                ImageSize::image2d(WIDTH, HEIGHT),
            )
            .storage()
            .transfer_src(),
        )
        .expect("the trace target is created")
}

/// Compiles the Pipeline that writes yellow where a ray hit and blue where it missed.
fn plain_pipeline(context: &Ctx<'_>, name: &str) -> RayTracingPipelineHandle {
    let ray_gen = shaders::compile(
        shaders::raytracing::TRACE_RAYGEN,
        Stage::RayGeneration,
        "trace_raygen",
    );
    let miss = shaders::compile(shaders::raytracing::TRACE_MISS, Stage::Miss, "trace_miss");
    let closest_hit = shaders::compile(
        shaders::raytracing::TRACE_CLOSEST_HIT,
        Stage::ClosestHit,
        "trace_closest_hit",
    );
    let groups = [
        RayTracingGroup::RayGen(RayGenShader::new(&ray_gen)),
        RayTracingGroup::Miss(RayMissShader::new(&miss)),
        RayTracingGroup::Hit {
            closest_hit: RayClosestHitShader::new(&closest_hit),
            any_hit: None,
            intersection: None,
        },
    ];
    context
        .device
        .create_ray_tracing_pipeline(RayTracingPipelineDecl::new(&groups).name(name))
        .expect("the ray tracing Pipeline is created")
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

/// The Instance record of the structure at `address`, moved by `translation`.
fn instance_record(translation: [f32; 3], address: vk::DeviceAddress) -> Vec<u8> {
    let matrix = [
        1.0f32,
        0.0,
        0.0,
        translation[0],
        0.0,
        1.0,
        0.0,
        translation[1],
        0.0,
        0.0,
        1.0,
        translation[2],
    ];
    let mut record = Vec::with_capacity(RECORD);
    for value in matrix {
        record.extend_from_slice(&value.to_le_bytes());
    }
    record.extend_from_slice(&0xff00_0000u32.to_le_bytes());
    record.extend_from_slice(&0u32.to_le_bytes());
    record.extend_from_slice(&address.to_le_bytes());
    assert_eq!(
        record.len(),
        RECORD,
        "an Acceleration Structure Instance is the {RECORD} bytes the Gpu reads"
    );
    record
}
