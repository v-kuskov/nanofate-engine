use std::mem::size_of;

use backend::vulkan::{BufferDecl, BufferSlice, ComputeShader, Descriptor};
use shaderc::ShaderKind;

use crate::{context::Ctx, shaders};

const COUNT: usize = 256;

pub fn compute_pipeline_create_and_destroy(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn compute_dispatch_writes_storage_buffer(context: &Ctx<'_>) {
    let code = shaders::compile(
        shaders::compute::WRITE_PATTERN,
        ShaderKind::Compute,
        "compute_dispatch_writes_storage_buffer",
    );
    let pipeline = context
        .device
        .create_compute_pipeline(ComputeShader::new(&code))
        .expect("the compute Pipeline is created");
    let bytes = COUNT * size_of::<u32>();
    let target = context
        .device
        .create_buffer(
            BufferDecl::shared(bytes as u32)
                .storage()
                .transfer_src()
                .transfer_dst(),
        )
        .expect("the storage Buffer is created");
    let slice = BufferSlice {
        buffer: target,
        offset: 0,
        size: bytes as u32,
    };
    context.run(|command_buffer| {
        let dispatches = command_buffer
            .bind_compute(pipeline, &[Descriptor::StorageBuffer(slice)])
            .expect("the compute Pipeline binds its storage Buffer");
        dispatches.dispatch([COUNT as u32, 1, 1]);
    });
    let written = context.read_bytes(target);
    let values = written
        .as_chunks::<4>()
        .0
        .iter()
        .map(|value| u32::from_ne_bytes(*value))
        .collect::<Vec<_>>();
    assert_eq!(
        values.len(),
        COUNT,
        "the dispatch runs one invocation per storage Buffer element"
    );
    for (index, value) in values.iter().enumerate() {
        assert_eq!(
            *value,
            index as u32 * 7 + 3,
            "the dispatch writes index * 7 + 3 at every invocation, and value {index} differs"
        );
    }
    context.device.destroy_compute_pipeline(pipeline);
    context.device.destroy_buffer(target);
}

pub fn compute_dispatch_rounds_up_workgroups(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn compute_dispatch_indirect(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn compute_dispatch_grid_limit_panics(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn compute_uniform_buffer_read(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn compute_sampled_image_read(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn compute_storage_image_write(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn compute_descriptor_gap_preserves_binding(_context: &Ctx<'_>) {
    unimplemented!()
}

pub fn compute_bind_invalid_pipeline_errors(_context: &Ctx<'_>) {
    unimplemented!()
}
