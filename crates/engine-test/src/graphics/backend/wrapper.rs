use std::sync::Arc;

use ash::vk;

use ::backend::vulkan::{BufferWrapper, Device};

fn vertex_buffer_info() -> vk::BufferCreateInfo<'static> {
    vk::BufferCreateInfo::default()
        .size(4)
        .usage(vk::BufferUsageFlags::VERTEX_BUFFER)
}

pub fn buffer_wrapper_drop_destroys(device: &Arc<Device>) {
    let wrapper = BufferWrapper::new(device.device(), &vertex_buffer_info()).unwrap();
    drop(wrapper);
}

pub fn buffer_wrapper_take_keeps(device: &Arc<Device>) {
    let wrapper = BufferWrapper::new(device.device(), &vertex_buffer_info()).unwrap();
    let buffer = wrapper.take();
    unsafe { device.device().destroy_buffer(buffer, None) };
}
