use std::sync::Arc;

use ::backend::vulkan::Device;
use backend::vk;

pub fn vulkan_instance_created(device: &Arc<Device>) {
    assert!(device.instance().devices().is_ok());
}

pub fn vulkan_instance_finds_at_least_one_device(device: &Arc<Device>) {
    let devices = device.instance().devices().unwrap();
    assert!(!devices.is_empty());
}

pub fn vulkan_instance_all_devices_support_necessary_queue_types(device: &Arc<Device>) {
    let devices = device.instance().devices().unwrap();
    assert!(devices.iter().all(|x| {
        x.is_supported(
            vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER,
        )
    }));
}
