mod buffer;
mod device;
mod instance;
mod wrapper;

use super::TestFn;

pub fn tests() -> &'static [(&'static str, TestFn)] {
    &[
        ("vulkan_instance_created", instance::vulkan_instance_created),
        (
            "vulkan_instance_finds_at_least_one_device",
            instance::vulkan_instance_finds_at_least_one_device,
        ),
        (
            "vulkan_instance_all_devices_support_necessary_queue_types",
            instance::vulkan_instance_all_devices_support_necessary_queue_types,
        ),
        ("device_name", device::device_name),
        (
            "buffer_create_memory_usage_matrix",
            buffer::buffer_create_memory_usage_matrix,
        ),
        (
            "buffer_map_unmap_host_memory",
            buffer::buffer_map_unmap_host_memory,
        ),
        ("buffer_device_address", buffer::buffer_device_address),
        (
            "buffer_wrapper_drop_destroys",
            wrapper::buffer_wrapper_drop_destroys,
        ),
        (
            "buffer_wrapper_take_keeps",
            wrapper::buffer_wrapper_take_keeps,
        ),
    ]
}
