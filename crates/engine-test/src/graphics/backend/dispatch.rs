use std::sync::Arc;

use backend::vk;

use ::backend::vulkan::{
    BufferDecl, ComputeShader, Descriptor, Device, SemaphoreDecl, TimelineSemaphore,
};

const DISPATCH_GLSL: &str = r#"
#version 450
layout(set = 1, binding = 1) buffer Data { uint v; } data;
layout(local_size_x = 8, local_size_y = 4, local_size_z = 2) in;
void main() {
    if (gl_GlobalInvocationID == uvec3(0)) {
        data.v = 1;
    }
}
"#;

const DISPATCH_SIZE: [usize; 3] = [13, 6, 3];
const BUFFER_SIZE: usize = 256;

struct ResourceTable {
    set: vk::DescriptorSet,
    pool: vk::DescriptorPool,
    layout: vk::DescriptorSetLayout,
}

fn allocate_resource_table(context: &str, device: &Arc<Device>) -> ResourceTable {
    let ash_device = device.device();
    let layout_info = vk::DescriptorSetLayoutCreateInfo::default()
        .flags(vk::DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL);
    let layout = unsafe { ash_device.create_descriptor_set_layout(&layout_info, None) }
        .unwrap_or_else(|error| panic!("{context}: set layout: {error:?}"));
    let pool_info = vk::DescriptorPoolCreateInfo::default()
        .flags(vk::DescriptorPoolCreateFlags::UPDATE_AFTER_BIND)
        .max_sets(1);
    let pool = unsafe { ash_device.create_descriptor_pool(&pool_info, None) }
        .unwrap_or_else(|error| panic!("{context}: pool: {error:?}"));
    let allocate_info = vk::DescriptorSetAllocateInfo::default()
        .descriptor_pool(pool)
        .set_layouts(std::slice::from_ref(&layout));
    let sets = unsafe { ash_device.allocate_descriptor_sets(&allocate_info) }
        .unwrap_or_else(|error| panic!("{context}: allocate: {error:?}"));
    ResourceTable {
        set: sets[0],
        pool,
        layout,
    }
}

fn destroy_resource_table(device: &Arc<Device>, table: ResourceTable) {
    unsafe {
        device.device().destroy_descriptor_pool(table.pool, None);
        device
            .device()
            .destroy_descriptor_set_layout(table.layout, None);
    }
}

fn drain_frame(
    context: &str,
    device: &Arc<Device>,
    wait: Option<TimelineSemaphore>,
) -> TimelineSemaphore {
    let frame = device
        .frame()
        .unwrap_or_else(|error| panic!("{context}: frame: {error}"));
    let finished = frame.frame_finished();
    let signal = [SemaphoreDecl::timeline(
        &finished,
        vk::PipelineStageFlags2::ALL_COMMANDS,
    )];
    let wait = wait
        .map(|wait| SemaphoreDecl::timeline(&wait, vk::PipelineStageFlags2::ALL_COMMANDS))
        .into_iter()
        .collect::<Vec<_>>();
    device
        .api()
        .unwrap_or_else(|error| panic!("{context}: api: {error}"))
        .submit(&wait, &signal)
        .unwrap_or_else(|error| panic!("{context}: submit: {error}"));
    frame.end();
    finished
}

pub fn dispatch_smoke(device: &Arc<Device>) {
    let compute = super::pipeline::compile(DISPATCH_GLSL, shaderc::ShaderKind::Compute);
    let pipeline = device
        .create_compute_pipeline(ComputeShader::new(&compute))
        .unwrap_or_else(|error| panic!("dispatch_smoke: pipeline: {error}"));
    let buffer = device
        .create_buffer(BufferDecl::gpu(BUFFER_SIZE).storage())
        .unwrap_or_else(|error| panic!("dispatch_smoke: buffer: {error}"));
    let table = allocate_resource_table("dispatch_smoke", device);
    let frame = device
        .frame()
        .unwrap_or_else(|error| panic!("dispatch_smoke: frame: {error}"));
    let finished = frame.frame_finished();
    let api = device
        .api()
        .unwrap_or_else(|error| panic!("dispatch_smoke: api: {error}"));
    api.dispatch(
        &pipeline,
        table.set,
        &[
            Descriptor::None,
            Descriptor::StorageBuffer(&buffer, 0, BUFFER_SIZE),
        ],
        DISPATCH_SIZE,
    );
    api.submit(
        &[],
        &[SemaphoreDecl::timeline(
            &finished,
            vk::PipelineStageFlags2::COMPUTE_SHADER,
        )],
    )
    .unwrap_or_else(|error| panic!("dispatch_smoke: submit: {error}"));
    frame.end();
    let second = drain_frame("dispatch_smoke: rotate 1", device, Some(finished));
    drain_frame("dispatch_smoke: rotate 2", device, Some(second));
    destroy_resource_table(device, table);
}
