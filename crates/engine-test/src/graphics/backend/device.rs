use std::sync::Arc;

use ::backend::vulkan::Device;

pub fn device_all_devices_report_info(device: &Arc<Device>) {
    let devices = device.instance().devices().unwrap();
    assert!(devices.iter().all(|x| !x.info().to_string().is_empty()));
}
