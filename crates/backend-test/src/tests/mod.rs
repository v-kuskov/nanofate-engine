// SPDX-License-Identifier: GPL-3.0-or-later

//! The suite: every test the runner can select, grouped by the area that owns it.

use std::panic::{AssertUnwindSafe, catch_unwind};

pub mod buffer;
pub mod command_buffer;
pub mod compute;
pub mod copy;
pub mod frame;
pub mod image;
pub mod instance;
pub mod mesh;
pub mod profiler;
pub mod raytracing;
pub mod render;
pub mod swapchain;
pub mod sync;
pub mod texture;

use crate::framework::Test;

static REGISTRY: [Test; 70] = [
    Test::new(
        "physical_devices_found",
        "instance",
        instance::physical_devices_found,
    ),
    Test::new(
        "physical_device_reports_info",
        "instance",
        instance::physical_device_reports_info,
    ),
    Test::new(
        "physical_devices_prefer_discrete",
        "instance",
        instance::physical_devices_prefer_discrete,
    ),
    Test::new(
        "device_limits_match_physical",
        "instance",
        instance::device_limits_match_physical,
    ),
    Test::new(
        "frame_rotates_and_presents",
        "frame",
        frame::frame_rotates_and_presents,
    ),
    Test::new(
        "frame_end_frees_deferred_resources",
        "frame",
        frame::frame_end_frees_deferred_resources,
    ),
    Test::new(
        "buffer_placements_accept_usage_matrix",
        "buffer",
        buffer::buffer_placements_accept_usage_matrix,
    ),
    Test::new(
        "buffer_size_reports_declared_size",
        "buffer",
        buffer::buffer_size_reports_declared_size,
    ),
    Test::new(
        "buffer_device_address_matches_resolver",
        "buffer",
        buffer::buffer_device_address_matches_resolver,
    ),
    Test::new(
        "buffer_address_without_usage_panics",
        "buffer",
        buffer::buffer_address_without_usage_panics,
    ),
    Test::new(
        "buffer_map_type_size_mismatch",
        "buffer",
        buffer::buffer_map_type_size_mismatch,
    ),
    Test::new(
        "buffer_map_roundtrip",
        "buffer",
        buffer::buffer_map_roundtrip,
    ),
    Test::new(
        "buffer_zero_size_panics",
        "buffer",
        buffer::buffer_zero_size_panics,
    ),
    Test::new(
        "buffer_without_usage_panics",
        "buffer",
        buffer::buffer_without_usage_panics,
    ),
    Test::new(
        "image_shapes_and_extents",
        "image",
        image::image_shapes_and_extents,
    ),
    Test::new(
        "image_format_roundtrip",
        "image",
        image::image_format_roundtrip,
    ),
    Test::new(
        "image_mip_chain_bounds",
        "image",
        image::image_mip_chain_bounds,
    ),
    Test::new(
        "image_requires_usage_panics",
        "image",
        image::image_requires_usage_panics,
    ),
    Test::new(
        "image_zero_dimension_panics",
        "image",
        image::image_zero_dimension_panics,
    ),
    Test::new("image_view_is_cached", "image", image::image_view_is_cached),
    Test::new(
        "sync_first_point_is_reached",
        "sync",
        sync::sync_first_point_is_reached,
    ),
    Test::new(
        "sync_frame_waits_on_reached_point",
        "sync",
        sync::sync_frame_waits_on_reached_point,
    ),
    Test::new(
        "sync_point_values_advance",
        "sync",
        sync::sync_point_values_advance,
    ),
    Test::new(
        "texture_resource_table_returns_the_image_it_names",
        "texture",
        texture::texture_resource_table_returns_the_image_it_names,
    ),
    Test::new(
        "texture_slot_refuses_a_wrong_kind_image",
        "texture",
        texture::texture_slot_refuses_a_wrong_kind_image,
    ),
    Test::new(
        "command_buffer_records_copy_and_dispatch",
        "command_buffer",
        command_buffer::command_buffer_records_copy_and_dispatch,
    ),
    Test::new(
        "command_buffer_submit_signals_points",
        "command_buffer",
        command_buffer::command_buffer_submit_signals_points,
    ),
    Test::new(
        "command_buffer_cross_queue_ordering",
        "command_buffer",
        command_buffer::command_buffer_cross_queue_ordering,
    ),
    Test::new(
        "copy_buffer_to_image_roundtrip",
        "copy",
        copy::copy_buffer_to_image_roundtrip,
    ),
    Test::new(
        "copy_image_to_image_region",
        "copy",
        copy::copy_image_to_image_region,
    ),
    Test::new(
        "compute_pipeline_create_and_destroy",
        "compute",
        compute::compute_pipeline_create_and_destroy,
    ),
    Test::new(
        "compute_dispatch_writes_storage_buffer",
        "compute",
        compute::compute_dispatch_writes_storage_buffer,
    ),
    Test::new(
        "compute_storage_image_write",
        "compute",
        compute::compute_storage_image_write,
    ),
    Test::new("render_clear_color", "render", render::render_clear_color),
    Test::new(
        "render_fullscreen_triangle",
        "render",
        render::render_fullscreen_triangle,
    ),
    Test::new(
        "render_viewport_and_scissor",
        "render",
        render::render_viewport_and_scissor,
    ),
    Test::new(
        "render_load_keeps_previous_contents",
        "render",
        render::render_load_keeps_previous_contents,
    ),
    Test::new(
        "render_depth_test_keeps_nearer",
        "render",
        render::render_depth_test_keeps_nearer,
    ),
    Test::new(
        "render_blend_additive",
        "render",
        render::render_blend_additive,
    ),
    Test::new(
        "render_draw_indirect",
        "render",
        render::render_draw_indirect,
    ),
    Test::new(
        "render_draw_indirect_count",
        "render",
        render::render_draw_indirect_count,
    ),
    Test::new(
        "render_vertex_fetch_by_index",
        "render",
        render::render_vertex_fetch_by_index,
    ),
    Test::new(
        "raster_pipeline_decl_panics",
        "render",
        render::raster_pipeline_decl_panics,
    ),
    Test::new(
        "mesh_pipeline_create_and_destroy",
        "mesh",
        mesh::mesh_pipeline_create_and_destroy,
    ),
    Test::new("mesh_draw_tasks", "mesh", mesh::mesh_draw_tasks),
    Test::new(
        "mesh_draw_tasks_indirect",
        "mesh",
        mesh::mesh_draw_tasks_indirect,
    ),
    Test::new(
        "mesh_task_shader_culls",
        "mesh",
        mesh::mesh_task_shader_culls,
    ),
    Test::new(
        "ray_tracing_scratch_size_reports_alignment",
        "raytracing",
        raytracing::ray_tracing_scratch_size_reports_alignment,
    ),
    Test::new(
        "ray_tracing_blas_triangles_build",
        "raytracing",
        raytracing::ray_tracing_blas_triangles_build,
    ),
    Test::new(
        "ray_tracing_tlas_build_from_instances",
        "raytracing",
        raytracing::ray_tracing_tlas_build_from_instances,
    ),
    Test::new(
        "ray_tracing_trace_hit_and_miss",
        "raytracing",
        raytracing::ray_tracing_trace_hit_and_miss,
    ),
    Test::new(
        "ray_tracing_shader_binding_table_regions",
        "raytracing",
        raytracing::ray_tracing_shader_binding_table_regions,
    ),
    Test::new(
        "ray_tracing_compaction_shrinks_storage",
        "raytracing",
        raytracing::ray_tracing_compaction_shrinks_storage,
    ),
    Test::new(
        "profiler_measures_zone",
        "profiler",
        profiler::profiler_measures_zone,
    ),
    Test::new(
        "profiler_window_bounds_samples",
        "profiler",
        profiler::profiler_window_bounds_samples,
    ),
    Test::new(
        "profiler_reports_nothing_before_work",
        "profiler",
        profiler::profiler_reports_nothing_before_work,
    ),
    Test::new(
        "profiler_zone_names_are_interned",
        "profiler",
        profiler::profiler_zone_names_are_interned,
    ),
    Test::new(
        "profiler_repeated_zone_sums_one_sample",
        "profiler",
        profiler::profiler_repeated_zone_sums_one_sample,
    ),
    Test::new(
        "profiler_zone_from_another_profiler_panics",
        "profiler",
        profiler::profiler_zone_from_another_profiler_panics,
    ),
    Test::new(
        "profiler_multiple_profilers_in_one_recording",
        "profiler",
        profiler::profiler_multiple_profilers_in_one_recording,
    ),
    Test::new(
        "profiler_measures_recorded_copy",
        "profiler",
        profiler::profiler_measures_recorded_copy,
    ),
    Test::new(
        "profiler_measures_submitted_copy",
        "profiler",
        profiler::profiler_measures_submitted_copy,
    ),
    Test::new(
        "profiler_measures_more_zones_than_a_session",
        "profiler",
        profiler::profiler_measures_more_zones_than_a_session,
    ),
    Test::new(
        "profiler_reuses_sessions_across_recordings",
        "profiler",
        profiler::profiler_reuses_sessions_across_recordings,
    ),
    Test::new(
        "profiler_statistics_are_consistent",
        "profiler",
        profiler::profiler_statistics_are_consistent,
    ),
    Test::new(
        "profiler_records_without_allocating",
        "profiler",
        profiler::profiler_records_without_allocating,
    ),
    Test::new(
        "profiler_decl_panics",
        "profiler",
        profiler::profiler_decl_panics,
    ),
    Test::new(
        "profiler_label_marks_without_a_profiler",
        "profiler",
        profiler::profiler_label_marks_without_a_profiler,
    ),
    Test::new(
        "swapchain_requires_surface",
        "swapchain",
        swapchain::swapchain_requires_surface,
    ),
    Test::new(
        "swapchain_window_survives_resize",
        "swapchain",
        swapchain::swapchain_window_survives_resize,
    ),
];

/// Every test in the suite.
pub fn registry() -> &'static [Test] {
    &REGISTRY
}

/// The message `payload` carries, or an empty string when it carries none.
fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        String::new()
    }
}

/// Asserts that `run` panics with a message that contains `expected`.
pub(crate) fn expect_panic(what: &str, expected: &str, run: impl FnOnce()) {
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(()) => panic!("{what} must panic, because {expected}"),
        Err(payload) => {
            let message = panic_message(payload);
            assert!(
                message.contains(expected),
                "{what} must panic with '{expected}', not '{message}'"
            );
        }
    }
}
