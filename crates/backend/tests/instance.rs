mod setup;

use ash::vk;

#[test]
fn vulkan_instance_created() {
    setup::setup();
}

#[test]
fn vulkan_instance_finds_at_least_one_device() {
    let instance = setup::setup();
    let devices = instance.devices().unwrap();
    assert!(!devices.is_empty());
}

#[test]
fn vulkan_instance_all_devices_support_necessary_queue_types() {
    let instance = setup::setup();
    let devices = instance.devices().unwrap();
    assert!(devices.iter().all(|x| {
        x.is_supported(
            vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER,
        )
    }));
}
