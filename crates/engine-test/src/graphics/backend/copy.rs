use std::{slice, sync::Arc};

use backend::vk;

use ::backend::vulkan::{
    Api, Buffer, BufferDecl, Device, Image, ImageDecl, ImageSize, SemaphoreDecl, VulkanHandle,
};

const TEXEL: usize = 4;
const ROW: usize = 8;
const IMAGE_BYTES: usize = ROW * ROW * TEXEL;
const BUFFER_BYTES: usize = 256;

fn pattern(size: usize) -> Vec<u8> {
    (0..size)
        .map(|index| (index as u8).wrapping_mul(37).wrapping_add(11))
        .collect()
}

fn create_buffer(
    context: &str,
    device: &Arc<Device>,
    kind: fn(usize) -> BufferDecl<'static>,
    usage: vk::BufferUsageFlags,
    size: usize,
) -> Buffer {
    let mut decl = kind(size);
    decl.usage |= usage;
    device
        .create_buffer(decl)
        .unwrap_or_else(|error| panic!("{context}: create buffer: {error}"))
}

fn create_image(context: &str, device: &Arc<Device>, decl: ImageDecl<'static>) -> Image {
    device
        .create_image(decl)
        .unwrap_or_else(|error| panic!("{context}: create image: {error}"))
}

fn fill(context: &str, buffer: &mut Buffer, data: &[u8]) {
    let mapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map: {error}"));
    unsafe { slice::from_raw_parts_mut(mapped.as_ptr(), data.len()) }.copy_from_slice(data);
    buffer.unmap();
}

fn dump(context: &str, buffer: &mut Buffer, size: usize) -> Vec<u8> {
    let mapped = buffer
        .map::<u8>()
        .unwrap_or_else(|error| panic!("{context}: map: {error}"));
    let data = unsafe { slice::from_raw_parts(mapped.as_ptr(), size) }.to_vec();
    buffer.unmap();
    data
}

fn drain(context: &str, device: &Arc<Device>) {
    let frame = device
        .frame()
        .unwrap_or_else(|error| panic!("{context}: frame: {error}"));
    let finished = frame.frame_finished();
    device
        .api()
        .unwrap_or_else(|error| panic!("{context}: api: {error}"))
        .submit(
            &[],
            &[SemaphoreDecl::timeline(
                &finished,
                vk::PipelineStageFlags2::ALL_COMMANDS,
            )],
        )
        .unwrap_or_else(|error| panic!("{context}: submit: {error}"));
    frame.end();
}

/// Records transfer commands into one [`Api`] and submits them in one frame.
/// Returns once the recorded work is complete.
fn submit_and_wait(context: &str, device: &Arc<Device>, record: impl FnOnce(&Api<'_>)) {
    let frame = device
        .frame()
        .unwrap_or_else(|error| panic!("{context}: frame: {error}"));
    let finished = frame.frame_finished();
    let api = device
        .api()
        .unwrap_or_else(|error| panic!("{context}: api: {error}"));
    record(&api);
    api.submit(
        &[],
        &[SemaphoreDecl::timeline(
            &finished,
            vk::PipelineStageFlags2::ALL_COMMANDS,
        )],
    )
    .unwrap_or_else(|error| panic!("{context}: submit: {error}"));
    frame.end();
    drain(&format!("{context}: rotate 1"), device);
    drain(&format!("{context}: rotate 2"), device);
}

fn buffer_barrier(
    buffer: &Buffer,
    dst_stage: vk::PipelineStageFlags2,
    dst_access: vk::AccessFlags2,
) -> vk::BufferMemoryBarrier2<'static> {
    vk::BufferMemoryBarrier2::default()
        .buffer(buffer.handle())
        .offset(0)
        .size(vk::WHOLE_SIZE)
        .src_stage_mask(vk::PipelineStageFlags2::TRANSFER)
        .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
        .dst_stage_mask(dst_stage)
        .dst_access_mask(dst_access)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
}

fn image_barrier(
    image: &Image,
    aspect: vk::ImageAspectFlags,
    levels: u32,
    layers: u32,
    old_layout: vk::ImageLayout,
    new_layout: vk::ImageLayout,
) -> vk::ImageMemoryBarrier2<'static> {
    vk::ImageMemoryBarrier2::default()
        .image(image.handle())
        .subresource_range(vk::ImageSubresourceRange {
            aspect_mask: aspect,
            base_mip_level: 0,
            level_count: levels,
            base_array_layer: 0,
            layer_count: layers,
        })
        .old_layout(old_layout)
        .new_layout(new_layout)
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
}

fn subresource_layers(
    aspect: vk::ImageAspectFlags,
    mip_level: u32,
    base_array_layer: u32,
    layer_count: u32,
) -> vk::ImageSubresourceLayers {
    vk::ImageSubresourceLayers {
        aspect_mask: aspect,
        mip_level,
        base_array_layer,
        layer_count,
    }
}

pub fn copy_buffer_to_buffer(device: &Arc<Device>) {
    let cases = [
        (
            "full",
            vec![vk::BufferCopy {
                src_offset: 0,
                dst_offset: 0,
                size: BUFFER_BYTES as u64,
            }],
        ),
        (
            "partial",
            vec![vk::BufferCopy {
                src_offset: 32,
                dst_offset: 64,
                size: 128,
            }],
        ),
        (
            "multiple",
            vec![
                vk::BufferCopy {
                    src_offset: 0,
                    dst_offset: 192,
                    size: 48,
                },
                vk::BufferCopy {
                    src_offset: 128,
                    dst_offset: 0,
                    size: 96,
                },
            ],
        ),
    ];
    for (case, regions) in cases {
        let context = format!("copy_buffer_to_buffer/{case}");
        let mut upload = create_buffer(
            &context,
            device,
            BufferDecl::upload,
            vk::BufferUsageFlags::TRANSFER_SRC,
            BUFFER_BYTES,
        );
        let shared = create_buffer(
            &context,
            device,
            BufferDecl::shared,
            vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST,
            BUFFER_BYTES,
        );
        let gpu = create_buffer(
            &context,
            device,
            BufferDecl::gpu,
            vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST,
            BUFFER_BYTES,
        );
        let gpu_next = create_buffer(
            &context,
            device,
            BufferDecl::gpu,
            vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST,
            BUFFER_BYTES,
        );
        let mut download = create_buffer(
            &context,
            device,
            BufferDecl::download,
            vk::BufferUsageFlags::TRANSFER_DST,
            BUFFER_BYTES,
        );
        let expected = pattern(BUFFER_BYTES);
        fill(&context, &mut upload, &expected);
        // The first hop maps the regions; the later hops copy at preserved
        // positions so chained partial copies stay aligned.
        let identity = regions
            .iter()
            .map(|region| vk::BufferCopy {
                src_offset: region.dst_offset,
                dst_offset: region.dst_offset,
                size: region.size,
            })
            .collect::<Vec<_>>();
        submit_and_wait(&context, device, |api| {
            api.copy_buffer_to_buffer(&upload, &shared, &regions);
            api.barrier(
                &[],
                &[buffer_barrier(
                    &shared,
                    vk::PipelineStageFlags2::TRANSFER,
                    vk::AccessFlags2::TRANSFER_READ,
                )],
            );
            api.copy_buffer_to_buffer(&shared, &gpu, &identity);
            api.barrier(
                &[],
                &[buffer_barrier(
                    &gpu,
                    vk::PipelineStageFlags2::TRANSFER,
                    vk::AccessFlags2::TRANSFER_READ,
                )],
            );
            api.copy_buffer_to_buffer(&gpu, &gpu_next, &identity);
            api.barrier(
                &[],
                &[buffer_barrier(
                    &gpu_next,
                    vk::PipelineStageFlags2::TRANSFER,
                    vk::AccessFlags2::TRANSFER_READ,
                )],
            );
            api.copy_buffer_to_buffer(&gpu_next, &download, &identity);
        });
        let read = dump(&context, &mut download, BUFFER_BYTES);
        for region in &regions {
            let src = region.src_offset as usize;
            let dst = region.dst_offset as usize;
            let size = region.size as usize;
            assert_eq!(
                read[dst..dst + size],
                expected[src..src + size],
                "{context}: region {region:?}"
            );
        }
    }
}

pub fn copy_image_roundtrip(device: &Arc<Device>) {
    let context = "copy_image_roundtrip";
    let mut upload = create_buffer(
        context,
        device,
        BufferDecl::upload,
        vk::BufferUsageFlags::TRANSFER_SRC,
        IMAGE_BYTES,
    );
    let mut download = create_buffer(
        context,
        device,
        BufferDecl::download,
        vk::BufferUsageFlags::TRANSFER_DST,
        IMAGE_BYTES,
    );
    let image = create_image(
        context,
        device,
        ImageDecl::new(vk::Format::R8G8B8A8_UNORM, ImageSize::image2d(ROW, ROW))
            .transfer_src()
            .transfer_dst(),
    );
    let expected = pattern(IMAGE_BYTES);
    fill(context, &mut upload, &expected);
    let region = vk::BufferImageCopy {
        image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 0, 0, 1),
        image_extent: vk::Extent3D {
            width: ROW as u32,
            height: ROW as u32,
            depth: 1,
        },
        ..Default::default()
    };
    submit_and_wait(context, device, |api| {
        api.barrier(
            &[image_barrier(
                &image,
                vk::ImageAspectFlags::COLOR,
                1,
                1,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            )],
            &[],
        );
        api.copy_buffer_to_image(&upload, &image, slice::from_ref(&region));
        api.barrier(
            &[image_barrier(
                &image,
                vk::ImageAspectFlags::COLOR,
                1,
                1,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            )],
            &[],
        );
        api.copy_image_to_buffer(&image, &download, slice::from_ref(&region));
    });
    assert_eq!(
        dump(context, &mut download, IMAGE_BYTES),
        expected,
        "{context}: texels"
    );
}

pub fn copy_image_partial_regions(device: &Arc<Device>) {
    {
        let context = "copy_image_partial_regions/offsets";
        const REGION_BYTES: usize = 96;
        let mut upload = create_buffer(
            context,
            device,
            BufferDecl::upload,
            vk::BufferUsageFlags::TRANSFER_SRC,
            REGION_BYTES,
        );
        let mut download = create_buffer(
            context,
            device,
            BufferDecl::download,
            vk::BufferUsageFlags::TRANSFER_DST,
            REGION_BYTES,
        );
        let image = create_image(
            context,
            device,
            ImageDecl::new(vk::Format::R8G8B8A8_UNORM, ImageSize::image2d(ROW, ROW))
                .transfer_src()
                .transfer_dst(),
        );
        let regions = [
            vk::BufferImageCopy {
                buffer_offset: 0,
                image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 0, 0, 1),
                image_offset: vk::Offset3D { x: 0, y: 2, z: 0 },
                image_extent: vk::Extent3D {
                    width: ROW as u32,
                    height: 2,
                    depth: 1,
                },
                ..Default::default()
            },
            vk::BufferImageCopy {
                buffer_offset: 64,
                image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 0, 0, 1),
                image_offset: vk::Offset3D { x: 2, y: 4, z: 0 },
                image_extent: vk::Extent3D {
                    width: 4,
                    height: 2,
                    depth: 1,
                },
                ..Default::default()
            },
        ];
        let expected = pattern(REGION_BYTES);
        fill(context, &mut upload, &expected);
        submit_and_wait(context, device, |api| {
            api.barrier(
                &[image_barrier(
                    &image,
                    vk::ImageAspectFlags::COLOR,
                    1,
                    1,
                    vk::ImageLayout::UNDEFINED,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                )],
                &[],
            );
            api.copy_buffer_to_image(&upload, &image, &regions);
            api.barrier(
                &[image_barrier(
                    &image,
                    vk::ImageAspectFlags::COLOR,
                    1,
                    1,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                )],
                &[],
            );
            api.copy_image_to_buffer(&image, &download, &regions);
        });
        assert_eq!(
            dump(context, &mut download, REGION_BYTES),
            expected,
            "{context}: texels"
        );
    }
    {
        let context = "copy_image_partial_regions/row_padding";
        const ROWS: usize = 4;
        const PADDED_BYTES: usize = ROWS * ROW * TEXEL;
        const TIGHT_BYTES: usize = ROWS * 4 * TEXEL;
        let mut upload = create_buffer(
            context,
            device,
            BufferDecl::upload,
            vk::BufferUsageFlags::TRANSFER_SRC,
            PADDED_BYTES,
        );
        let mut download = create_buffer(
            context,
            device,
            BufferDecl::download,
            vk::BufferUsageFlags::TRANSFER_DST,
            TIGHT_BYTES,
        );
        let image = create_image(
            context,
            device,
            ImageDecl::new(vk::Format::R8G8B8A8_UNORM, ImageSize::image2d(ROW, ROW))
                .transfer_src()
                .transfer_dst(),
        );
        let extent = vk::Extent3D {
            width: 4,
            height: ROWS as u32,
            depth: 1,
        };
        let padded = vk::BufferImageCopy {
            buffer_row_length: ROW as u32,
            image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 0, 0, 1),
            image_extent: extent,
            ..Default::default()
        };
        let tight = vk::BufferImageCopy {
            image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 0, 0, 1),
            image_extent: extent,
            ..Default::default()
        };
        let data = pattern(PADDED_BYTES);
        fill(context, &mut upload, &data);
        submit_and_wait(context, device, |api| {
            api.barrier(
                &[image_barrier(
                    &image,
                    vk::ImageAspectFlags::COLOR,
                    1,
                    1,
                    vk::ImageLayout::UNDEFINED,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                )],
                &[],
            );
            api.copy_buffer_to_image(&upload, &image, slice::from_ref(&padded));
            api.barrier(
                &[image_barrier(
                    &image,
                    vk::ImageAspectFlags::COLOR,
                    1,
                    1,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                )],
                &[],
            );
            api.copy_image_to_buffer(&image, &download, slice::from_ref(&tight));
        });
        // Only the first four texels of every padded row are copied.
        let mut expected = Vec::with_capacity(TIGHT_BYTES);
        for row in 0..ROWS {
            let start = row * ROW * TEXEL;
            expected.extend_from_slice(&data[start..start + 4 * TEXEL]);
        }
        assert_eq!(
            dump(context, &mut download, TIGHT_BYTES),
            expected,
            "{context}: texels"
        );
    }
}

pub fn copy_image_mips_and_layers(device: &Arc<Device>) {
    let context = "copy_image_mips_and_layers";
    const TOTAL_BYTES: usize = 2 * IMAGE_BYTES + IMAGE_BYTES / 2;
    let mut upload = create_buffer(
        context,
        device,
        BufferDecl::upload,
        vk::BufferUsageFlags::TRANSFER_SRC,
        TOTAL_BYTES,
    );
    let mut download = create_buffer(
        context,
        device,
        BufferDecl::download,
        vk::BufferUsageFlags::TRANSFER_DST,
        TOTAL_BYTES,
    );
    let image = create_image(
        context,
        device,
        ImageDecl::new(
            vk::Format::R8G8B8A8_UNORM,
            ImageSize::image2d_array(ROW, ROW, 2),
        )
        .mip_levels(2)
        .transfer_src()
        .transfer_dst(),
    );
    let regions = [
        // Layer 0, mip 0.
        vk::BufferImageCopy {
            buffer_offset: 0,
            image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 0, 0, 1),
            image_extent: vk::Extent3D {
                width: ROW as u32,
                height: ROW as u32,
                depth: 1,
            },
            ..Default::default()
        },
        // Layer 1, mip 0.
        vk::BufferImageCopy {
            buffer_offset: IMAGE_BYTES as u64,
            image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 0, 1, 1),
            image_extent: vk::Extent3D {
                width: ROW as u32,
                height: ROW as u32,
                depth: 1,
            },
            ..Default::default()
        },
        // Both layers, mip 1.
        vk::BufferImageCopy {
            buffer_offset: (2 * IMAGE_BYTES) as u64,
            image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 1, 0, 2),
            image_extent: vk::Extent3D {
                width: 4,
                height: 4,
                depth: 1,
            },
            ..Default::default()
        },
    ];
    let expected = pattern(TOTAL_BYTES);
    fill(context, &mut upload, &expected);
    submit_and_wait(context, device, |api| {
        api.barrier(
            &[image_barrier(
                &image,
                vk::ImageAspectFlags::COLOR,
                2,
                2,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            )],
            &[],
        );
        api.copy_buffer_to_image(&upload, &image, &regions);
        api.barrier(
            &[image_barrier(
                &image,
                vk::ImageAspectFlags::COLOR,
                2,
                2,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            )],
            &[],
        );
        api.copy_image_to_buffer(&image, &download, &regions);
    });
    assert_eq!(
        dump(context, &mut download, TOTAL_BYTES),
        expected,
        "{context}: texels"
    );
}

pub fn copy_image_sizes(device: &Arc<Device>) {
    {
        let context = "copy_image_sizes/1d";
        const WIDTH: usize = 16;
        const BYTES: usize = WIDTH * TEXEL;
        let mut upload = create_buffer(
            context,
            device,
            BufferDecl::upload,
            vk::BufferUsageFlags::TRANSFER_SRC,
            BYTES,
        );
        let mut download = create_buffer(
            context,
            device,
            BufferDecl::download,
            vk::BufferUsageFlags::TRANSFER_DST,
            BYTES,
        );
        let image = create_image(
            context,
            device,
            ImageDecl::new(vk::Format::R8G8B8A8_UNORM, ImageSize::image1d(WIDTH))
                .transfer_src()
                .transfer_dst(),
        );
        let region = vk::BufferImageCopy {
            image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 0, 0, 1),
            image_extent: vk::Extent3D {
                width: WIDTH as u32,
                height: 1,
                depth: 1,
            },
            ..Default::default()
        };
        let expected = pattern(BYTES);
        fill(context, &mut upload, &expected);
        submit_and_wait(context, device, |api| {
            api.barrier(
                &[image_barrier(
                    &image,
                    vk::ImageAspectFlags::COLOR,
                    1,
                    1,
                    vk::ImageLayout::UNDEFINED,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                )],
                &[],
            );
            api.copy_buffer_to_image(&upload, &image, slice::from_ref(&region));
            api.barrier(
                &[image_barrier(
                    &image,
                    vk::ImageAspectFlags::COLOR,
                    1,
                    1,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                )],
                &[],
            );
            api.copy_image_to_buffer(&image, &download, slice::from_ref(&region));
        });
        assert_eq!(
            dump(context, &mut download, BYTES),
            expected,
            "{context}: texels"
        );
    }
    {
        let context = "copy_image_sizes/3d";
        const BYTES: usize = 2 * 2 * 2 * TEXEL;
        let mut upload = create_buffer(
            context,
            device,
            BufferDecl::upload,
            vk::BufferUsageFlags::TRANSFER_SRC,
            BYTES,
        );
        let mut download = create_buffer(
            context,
            device,
            BufferDecl::download,
            vk::BufferUsageFlags::TRANSFER_DST,
            BYTES,
        );
        let image = create_image(
            context,
            device,
            ImageDecl::new(vk::Format::R8G8B8A8_UNORM, ImageSize::image3d(4, 4, 2))
                .transfer_src()
                .transfer_dst(),
        );
        let region = vk::BufferImageCopy {
            image_subresource: subresource_layers(vk::ImageAspectFlags::COLOR, 0, 0, 1),
            image_offset: vk::Offset3D { x: 1, y: 1, z: 0 },
            image_extent: vk::Extent3D {
                width: 2,
                height: 2,
                depth: 2,
            },
            ..Default::default()
        };
        let expected = pattern(BYTES);
        fill(context, &mut upload, &expected);
        submit_and_wait(context, device, |api| {
            api.barrier(
                &[image_barrier(
                    &image,
                    vk::ImageAspectFlags::COLOR,
                    1,
                    1,
                    vk::ImageLayout::UNDEFINED,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                )],
                &[],
            );
            api.copy_buffer_to_image(&upload, &image, slice::from_ref(&region));
            api.barrier(
                &[image_barrier(
                    &image,
                    vk::ImageAspectFlags::COLOR,
                    1,
                    1,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                )],
                &[],
            );
            api.copy_image_to_buffer(&image, &download, slice::from_ref(&region));
        });
        assert_eq!(
            dump(context, &mut download, BYTES),
            expected,
            "{context}: texels"
        );
    }
}

pub fn copy_depth_image(device: &Arc<Device>) {
    let context = "copy_depth_image";
    const WIDTH: usize = 4;
    const BYTES: usize = WIDTH * WIDTH * TEXEL;
    let mut upload = create_buffer(
        context,
        device,
        BufferDecl::upload,
        vk::BufferUsageFlags::TRANSFER_SRC,
        BYTES,
    );
    let mut download = create_buffer(
        context,
        device,
        BufferDecl::download,
        vk::BufferUsageFlags::TRANSFER_DST,
        BYTES,
    );
    let image = create_image(
        context,
        device,
        ImageDecl::new(vk::Format::D32_SFLOAT, ImageSize::image2d(WIDTH, WIDTH))
            .transfer_src()
            .transfer_dst(),
    );
    let region = vk::BufferImageCopy {
        image_subresource: subresource_layers(vk::ImageAspectFlags::DEPTH, 0, 0, 1),
        image_extent: vk::Extent3D {
            width: WIDTH as u32,
            height: WIDTH as u32,
            depth: 1,
        },
        ..Default::default()
    };
    let expected = pattern(BYTES);
    fill(context, &mut upload, &expected);
    submit_and_wait(context, device, |api| {
        api.barrier(
            &[image_barrier(
                &image,
                vk::ImageAspectFlags::DEPTH,
                1,
                1,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            )],
            &[],
        );
        api.copy_buffer_to_image(&upload, &image, slice::from_ref(&region));
        api.barrier(
            &[image_barrier(
                &image,
                vk::ImageAspectFlags::DEPTH,
                1,
                1,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            )],
            &[],
        );
        api.copy_image_to_buffer(&image, &download, slice::from_ref(&region));
    });
    assert_eq!(
        dump(context, &mut download, BYTES),
        expected,
        "{context}: depth texels"
    );
}
