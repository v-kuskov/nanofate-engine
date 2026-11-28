mod buffer;
mod device;
mod image;
mod instance;
mod pipeline;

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
        (
            "device_all_devices_report_info",
            device::device_all_devices_report_info,
        ),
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
            "image_create_size_usage_matrix",
            image::image_create_size_usage_matrix,
        ),
        ("image_view_create", image::image_view_create),
        ("compute_pipeline_create", pipeline::compute_pipeline_create),
        (
            "compute_pipeline_bindless",
            pipeline::compute_pipeline_bindless,
        ),
        (
            "raster_pipeline_config_matrix",
            pipeline::raster_pipeline_config_matrix,
        ),
    ]
}
