use backend::vulkan::BufferCopy;

use crate::context::Ctx;

const SIZE: usize = 4096;
const REGION: u64 = 1024;

pub fn copy_buffer_to_buffer_regions(context: &Ctx<'_>) {
    let source = (0..SIZE)
        .map(|index| (index * 37 + 11) as u8)
        .collect::<Vec<_>>();
    let src = context.upload(&source);
    let dst = context.download(SIZE);
    let regions = [
        BufferCopy {
            src_offset: 0,
            dst_offset: 0,
            size: REGION,
        },
        BufferCopy {
            src_offset: REGION,
            dst_offset: REGION,
            size: REGION,
        },
        BufferCopy {
            src_offset: REGION * 2,
            dst_offset: REGION * 2,
            size: SIZE as u64 - REGION * 2,
        },
    ];
    context.run(|command_buffer| {
        command_buffer
            .copy_buffer_to_buffer(src, dst, &regions)
            .expect("copy_buffer_to_buffer records three regions");
    });
    let arrived = context.read_bytes(dst);
    for (index, (arrived, expected)) in arrived.iter().zip(&source).enumerate() {
        assert_eq!(
            arrived, expected,
            "copy_buffer_to_buffer must copy every byte, and byte {index} differs"
        );
    }
    assert_eq!(
        arrived.len(),
        source.len(),
        "copy_buffer_to_buffer must fill the whole destination Buffer"
    );
    context.device.destroy_buffer(src);
    context.device.destroy_buffer(dst);
}

pub fn copy_buffer_to_image_roundtrip(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn copy_image_to_image_region(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn copy_image_mips(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn copy_image_array_layers(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn copy_image_cube_faces(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn copy_image_1d_and_3d(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn copy_depth_image_to_buffer(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn copy_invalid_handles_error(_context: &Ctx<'_>) {
    unimplemented!()
}
