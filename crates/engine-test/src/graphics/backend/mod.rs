mod device;
mod instance;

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
    ]
}
