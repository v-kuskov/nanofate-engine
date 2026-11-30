mod buffer;
mod copy;
mod device;
mod dispatch;
mod frame;
mod image;
mod instance;
mod pipeline;
mod sampler;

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
            "frame_acquire_grants_frame_resources",
            frame::frame_acquire_grants_frame_resources,
        ),
        ("frame_end_releases_frame", frame::frame_end_releases_frame),
        ("frame_pump_many_frames", frame::frame_pump_many_frames),
        (
            "frame_pump_drains_deferred_destruction",
            frame::frame_pump_drains_deferred_destruction,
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
        (
            "sampler_precreated_are_created",
            sampler::sampler_precreated_are_created,
        ),
        ("compute_pipeline_create", pipeline::compute_pipeline_create),
        (
            "compute_pipeline_bindless",
            pipeline::compute_pipeline_bindless,
        ),
        (
            "raster_pipeline_config_matrix",
            pipeline::raster_pipeline_config_matrix,
        ),
        ("dispatch_smoke", dispatch::dispatch_smoke),
        ("copy_buffer_to_buffer", copy::copy_buffer_to_buffer),
        ("copy_image_roundtrip", copy::copy_image_roundtrip),
        (
            "copy_image_partial_regions",
            copy::copy_image_partial_regions,
        ),
        (
            "copy_image_mips_and_layers",
            copy::copy_image_mips_and_layers,
        ),
        ("copy_image_sizes", copy::copy_image_sizes),
        ("copy_depth_image", copy::copy_depth_image),
    ]
}
